#![forbid(unsafe_code)]

use chrono::{Duration, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use store::MarketBarRow;

use crate::quality::{check_series_quality, DataQualityReport};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowPeakTrough {
    pub label: String,
    pub peak_usd: Decimal,
    pub trough_usd: Decimal,
    pub distance_from_peak_pct: Decimal,
    pub distance_from_trough_pct: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RadarItem {
    pub symbol: String,
    pub asset_class: domain::AssetClass,
    pub as_of_date: NaiveDate,
    pub close_usd: Decimal,
    pub close_try: Decimal,
    pub usd_try_rate: Decimal,
    pub target_buy_usd: Option<Decimal>,
    pub discount_to_target_pct: Option<Decimal>,
    pub range_1y: Option<WindowPeakTrough>,
    pub range_5y: Option<WindowPeakTrough>,
    pub range_all: Option<WindowPeakTrough>,
    pub ema_25: Option<Decimal>,
    pub ema_50: Option<Decimal>,
    pub ema_100: Option<Decimal>,
    pub ema_200: Option<Decimal>,
    pub kama: Option<Decimal>,
    pub in_accumulation_zone: bool,
    pub accumulation_reasons: Vec<String>,
    pub quality: DataQualityReport,
    pub sparkline_usd: Vec<Decimal>,
}

/// Computes pure-Decimal Exponential Moving Average for a given period.
pub fn compute_ema(closes: &[Decimal], period: usize) -> Option<Decimal> {
    if period == 0 || closes.len() < period {
        return None;
    }
    let period_dec = Decimal::from(period as u64);
    let mut sum = Decimal::ZERO;
    for px in closes.iter().take(period) {
        sum = sum.checked_add(*px)?;
    }
    let mut ema = sum.checked_div(period_dec)?;
    let alpha = Decimal::from(2).checked_div(Decimal::from((period + 1) as u64))?;
    let one_minus_alpha = Decimal::ONE - alpha;

    for px in closes.iter().skip(period) {
        let weighted_px = px.checked_mul(alpha)?;
        let weighted_prev = ema.checked_mul(one_minus_alpha)?;
        ema = weighted_px.checked_add(weighted_prev)?;
    }
    Some(ema.round_dp(4))
}

/// Computes pure-Decimal Kaufman Adaptive Moving Average (KAMA).
/// Standard parameters: `er_period = 10`, `fast_period = 2`, `slow_period = 30`.
pub fn compute_kama(
    closes: &[Decimal],
    er_period: usize,
    fast_period: usize,
    slow_period: usize,
) -> Option<Decimal> {
    if er_period == 0 || closes.len() <= er_period {
        return None;
    }
    let fast_sc = Decimal::from(2).checked_div(Decimal::from((fast_period + 1) as u64))?;
    let slow_sc = Decimal::from(2).checked_div(Decimal::from((slow_period + 1) as u64))?;
    let sc_diff = fast_sc - slow_sc;

    let mut kama = closes[er_period - 1];
    for idx in er_period..closes.len() {
        let change = (closes[idx] - closes[idx - er_period]).abs();
        let mut volatility = Decimal::ZERO;
        for j in (idx - er_period + 1)..=idx {
            volatility = volatility.checked_add((closes[j] - closes[j - 1]).abs())?;
        }
        let er = if volatility.is_zero() {
            Decimal::ZERO
        } else {
            change.checked_div(volatility)?
        };
        let sc_base = er.checked_mul(sc_diff)?.checked_add(slow_sc)?;
        let sc = sc_base.checked_mul(sc_base)?;
        let delta = (closes[idx] - kama).checked_mul(sc)?;
        kama = kama.checked_add(delta)?;
    }
    Some(kama.round_dp(4))
}

/// Computes USD peak/trough and percentage distances over a lookback window (`1Y`, `5Y`, or `All`).
pub fn compute_window_peak_trough(
    bars: &[MarketBarRow],
    label: &str,
    as_of: NaiveDate,
    lookback_days: Option<i64>,
) -> Option<WindowPeakTrough> {
    let last = bars.last()?;
    let cutoff = lookback_days.map(|d| as_of - Duration::days(d));

    let mut peak: Option<Decimal> = None;
    let mut trough: Option<Decimal> = None;

    for bar in bars {
        if let Some(c) = cutoff {
            if bar.bar_date < c {
                continue;
            }
        }
        peak = Some(match peak {
            Some(p) => p.max(bar.high_usd),
            None => bar.high_usd,
        });
        trough = Some(match trough {
            Some(t) => t.min(bar.low_usd),
            None => bar.low_usd,
        });
    }

    let peak_usd = peak?;
    let trough_usd = trough?;
    if peak_usd <= Decimal::ZERO || trough_usd <= Decimal::ZERO {
        return None;
    }

    let dist_peak = ((last.close_usd - peak_usd)
        .checked_div(peak_usd)?
        .checked_mul(Decimal::from(100))?)
    .round_dp(2);
    let dist_trough = ((last.close_usd - trough_usd)
        .checked_div(trough_usd)?
        .checked_mul(Decimal::from(100))?)
    .round_dp(2);

    Some(WindowPeakTrough {
        label: label.to_owned(),
        peak_usd: peak_usd.round_dp(4),
        trough_usd: trough_usd.round_dp(4),
        distance_from_peak_pct: dist_peak,
        distance_from_trough_pct: dist_trough,
    })
}

/// Builds a complete USD-based opportunity radar analysis item for one symbol.
pub fn build_radar_item(
    symbol: &str,
    bars: &[MarketBarRow],
    target_buy_usd: Option<Decimal>,
    as_of: NaiveDate,
) -> Option<RadarItem> {
    let quality = check_series_quality(symbol, bars, as_of, 14, Decimal::new(65, 2));
    let last = bars.last()?;
    let closes: Vec<Decimal> = bars.iter().map(|b| b.close_usd).collect();

    let ema_25 = compute_ema(&closes, 25);
    let ema_50 = compute_ema(&closes, 50);
    let ema_100 = compute_ema(&closes, 100);
    let ema_200 = compute_ema(&closes, 200);
    let kama = compute_kama(&closes, 10, 2, 30);

    let range_1y = compute_window_peak_trough(bars, "1Y", as_of, Some(365));
    let range_5y = compute_window_peak_trough(bars, "5Y", as_of, Some(1825));
    let range_all = compute_window_peak_trough(bars, "All", as_of, None);

    let discount_to_target_pct = target_buy_usd.and_then(|t| {
        if t <= Decimal::ZERO {
            return None;
        }
        ((last.close_usd - t)
            .checked_div(t)?
            .checked_mul(Decimal::from(100)))
        .map(|d| d.round_dp(2))
    });

    let mut reasons = Vec::new();
    if let Some(ref r5) = range_5y {
        if r5.distance_from_peak_pct <= Decimal::from(-35) {
            reasons.push(format!(
                "5Y zirveden %{} iskontolu (<= -%35 toplama eşiği)",
                r5.distance_from_peak_pct.abs()
            ));
        }
    }
    if let Some(e200) = ema_200 {
        if last.close_usd <= e200 {
            reasons.push(format!(
                "USD fiyat (${}) <= EMA200 (${})",
                last.close_usd, e200
            ));
        }
    }
    if let Some(k) = kama {
        if last.close_usd <= k {
            reasons.push(format!("USD fiyat (${}) <= KAMA (${})", last.close_usd, k));
        }
    }
    if let Some(t) = target_buy_usd {
        if last.close_usd <= t {
            reasons.push(format!("Hedef USD alım bandının (${}) altında/içinde", t));
        }
    }

    let in_accumulation_zone = !quality.safe_halt && reasons.len() >= 2;
    let spark_start = closes.len().saturating_sub(52);
    let sparkline_usd = closes[spark_start..].to_vec();

    Some(RadarItem {
        symbol: symbol.to_owned(),
        asset_class: last.asset_class,
        as_of_date: last.bar_date,
        close_usd: last.close_usd.round_dp(4),
        close_try: (last.close_usd * last.usd_try_rate).round_dp(2),
        usd_try_rate: last.usd_try_rate.round_dp(4),
        target_buy_usd,
        discount_to_target_pct,
        range_1y,
        range_5y,
        range_all,
        ema_25,
        ema_50,
        ema_100,
        ema_200,
        kama,
        in_accumulation_zone,
        accumulation_reasons: reasons,
        quality,
        sparkline_usd,
    })
}
