#![forbid(unsafe_code)]

pub mod indicators;
pub mod quality;
pub mod stock_analysis;

use std::str::FromStr;
use std::time::Duration;

use chrono::{DateTime, NaiveDate, Utc};
use domain::AssetClass;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use store::{MarketBarRow, MarketSnapshotRow, Store, StoreError};
use thiserror::Error;

pub use indicators::{
    build_radar_item, compute_ema, compute_kama, compute_window_peak_trough, RadarItem,
    WindowPeakTrough,
};
pub use quality::{check_series_quality, DataQualityReport, QualityIssue, QualitySeverity};
pub use stock_analysis::{
    FundamentalSnapshot, MarketKind, MarketPulse, MarketPulseItem, NewsHeadline, StockDossier,
};

#[derive(Debug, Error)]
pub enum DataError {
    #[error("store error: {0}")]
    Store(#[from] StoreError),
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("decimal parse error: {0}")]
    Decimal(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshSummary {
    pub attempted_online: bool,
    pub updated_symbols: Vec<String>,
    pub fallback_cache_symbols: Vec<String>,
    pub safe_halt_symbols: Vec<String>,
    pub usd_try_rate: Decimal,
}

/// Multi-source market data service for BIST equities, USD/TRY, Precious Metals (XAU/XAG/XPT),
/// and TEFAS funds with local SQLite caching, offline fallback, and automated data quality gates.
#[derive(Debug, Clone)]
pub struct MarketDataService {
    client: reqwest::Client,
    offline_mode: bool,
}

impl MarketDataService {
    pub fn new(offline_mode: bool) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .user_agent("LacinYolA/1.0")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            client,
            offline_mode,
        }
    }

    /// Maps internal symbol to Yahoo Finance ticker for optional online refresh.
    pub fn yahoo_ticker(symbol: &str, asset_class: AssetClass) -> Option<String> {
        match asset_class {
            AssetClass::BistEquity => Some(format!("{}.IS", symbol.trim().to_uppercase())),
            AssetClass::Gold if symbol == "XAUUSD" => Some("GC=F".to_owned()),
            AssetClass::Silver if symbol == "XAGUSD" => Some("SI=F".to_owned()),
            AssetClass::Platinum if symbol == "XPTUSD" => Some("PL=F".to_owned()),
            AssetClass::Cash if symbol == "USDTRY" => Some("TRY=X".to_owned()),
            _ => None,
        }
    }

    /// Attempts to fetch the latest close from Yahoo Finance chart API without using any `f64`
    /// (parses JSON numeric token directly into `Decimal`). Falls back gracefully if offline.
    async fn fetch_yahoo_latest_price(&self, ticker: &str) -> Option<Decimal> {
        if self.offline_mode {
            return None;
        }
        let url = format!(
            "https://query1.finance.yahoo.com/v8/finance/chart/{ticker}?range=5d&interval=1d"
        );
        let resp = self.client.get(&url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body: serde_json::Value = resp.json().await.ok()?;
        let meta = body.get("chart")?.get("result")?.get(0)?.get("meta")?;
        let px_val = meta.get("regularMarketPrice")?;
        let raw_str = px_val.to_string();
        let px = Decimal::from_str(raw_str.trim_matches('"')).ok()?;
        if px > Decimal::ZERO {
            Some(px.round_dp(4))
        } else {
            None
        }
    }

    /// Refreshes market snapshots from live adapters if online, falling back to local SQLite cache,
    /// then validates all cached series for quality / safe-halt conditions.
    pub async fn refresh_or_use_cache(
        &self,
        store: &Store,
        as_of: NaiveDate,
    ) -> Result<RefreshSummary, DataError> {
        let mut usd_try = store.latest_usd_try_rate().await?;
        let mut updated_symbols = Vec::new();
        let mut fallback_cache_symbols = Vec::new();

        if let Some(live_fx) = self.fetch_yahoo_latest_price("TRY=X").await {
            usd_try = live_fx;
            updated_symbols.push("USDTRY".to_owned());
        } else {
            fallback_cache_symbols.push("USDTRY".to_owned());
        }

        let snapshots = store.list_latest_market_snapshots().await?;
        let now: DateTime<Utc> = Utc::now();

        for snap in &snapshots {
            if snap.symbol == "USDTRY" {
                continue;
            }
            let live = match Self::yahoo_ticker(&snap.symbol, snap.asset_class) {
                Some(t) => self.fetch_yahoo_latest_price(&t).await,
                None => None,
            };

            if let Some(raw_px) = live {
                let (px_usd, px_try) = match snap.asset_class {
                    AssetClass::BistEquity => {
                        let usd = raw_px
                            .checked_div(usd_try)
                            .unwrap_or(snap.price_usd)
                            .round_dp(4);
                        (usd, raw_px.round_dp(4))
                    }
                    _ => (raw_px.round_dp(4), (raw_px * usd_try).round_dp(4)),
                };
                store
                    .upsert_market_snapshot(&MarketSnapshotRow {
                        as_of_date: as_of,
                        symbol: snap.symbol.clone(),
                        asset_class: snap.asset_class,
                        price_usd: px_usd,
                        price_try: px_try,
                        usd_try_rate: usd_try,
                        monthly_return: snap.monthly_return,
                        source: "yahoo-live".to_owned(),
                    })
                    .await?;
                store
                    .upsert_market_bar(&MarketBarRow {
                        bar_date: as_of,
                        symbol: snap.symbol.clone(),
                        asset_class: snap.asset_class,
                        open_usd: px_usd,
                        high_usd: px_usd,
                        low_usd: px_usd,
                        close_usd: px_usd,
                        usd_try_rate: usd_try,
                        source: "yahoo-live".to_owned(),
                        fetched_at: now,
                    })
                    .await?;
                updated_symbols.push(snap.symbol.clone());
            } else {
                fallback_cache_symbols.push(snap.symbol.clone());
            }
        }

        // Run quality checks across all bar series
        let symbols = store.list_all_bar_symbols().await?;
        let mut safe_halt_symbols = Vec::new();
        for sym in symbols {
            let bars = store.list_market_bars(&sym).await?;
            let q = check_series_quality(&sym, &bars, as_of, 14, Decimal::new(65, 2));
            if q.safe_halt {
                safe_halt_symbols.push(sym);
            }
        }

        Ok(RefreshSummary {
            attempted_online: !self.offline_mode,
            updated_symbols,
            fallback_cache_symbols,
            safe_halt_symbols,
            usd_try_rate: usd_try,
        })
    }

    /// Computes full BIST/USDTRY radar analytics from user's watchlist + cached bars.
    pub async fn compute_radar(
        &self,
        store: &Store,
        as_of: NaiveDate,
        only_accumulation: bool,
    ) -> Result<Vec<RadarItem>, DataError> {
        let watchlists = store.list_watchlists().await?;
        let mut items = Vec::new();
        for w in watchlists {
            if w.asset_class != AssetClass::BistEquity {
                continue;
            }
            let bars = store.list_market_bars(&w.symbol).await?;
            if let Some(item) = build_radar_item(&w.symbol, &bars, w.target_buy_usd, as_of) {
                if !only_accumulation || item.in_accumulation_zone {
                    items.push(item);
                }
            }
        }
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use std::str::FromStr;

    fn dec(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap_or(Decimal::ZERO)
    }

    fn make_bar(date: NaiveDate, close: Decimal) -> MarketBarRow {
        MarketBarRow {
            bar_date: date,
            symbol: "EREGL".to_owned(),
            asset_class: AssetClass::BistEquity,
            open_usd: close,
            high_usd: close * dec("1.02"),
            low_usd: close * dec("0.98"),
            close_usd: close,
            usd_try_rate: dec("44.50"),
            source: "test".to_owned(),
            fetched_at: Utc::now(),
        }
    }

    #[test]
    fn ema_and_kama_are_exact_decimal_and_monotonic() -> Result<(), Box<dyn std::error::Error>> {
        let flat = vec![dec("10.00"); 220];
        assert_eq!(compute_ema(&flat, 25), Some(dec("10.0000")));
        assert_eq!(compute_ema(&flat, 200), Some(dec("10.0000")));
        assert_eq!(compute_kama(&flat, 10, 2, 30), Some(dec("10.0000")));

        // Rising trend: EMA25 > EMA50 > EMA100 > EMA200
        let rising: Vec<Decimal> = (1_u64..=220).map(Decimal::from).collect();
        let e25 = compute_ema(&rising, 25).ok_or("missing ema25")?;
        let e50 = compute_ema(&rising, 50).ok_or("missing ema50")?;
        let e100 = compute_ema(&rising, 100).ok_or("missing ema100")?;
        let e200 = compute_ema(&rising, 200).ok_or("missing ema200")?;
        let kama = compute_kama(&rising, 10, 2, 30).ok_or("missing kama")?;
        assert!(e25 > e50 && e50 > e100 && e100 > e200);
        assert!(kama > e50);
        Ok(())
    }

    #[test]
    fn quality_gate_triggers_safe_halt_on_stale_and_outlier() {
        let as_of = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap_or(NaiveDate::MIN);

        // Empty -> safe_halt
        let empty_q = check_series_quality("EREGL", &[], as_of, 14, dec("0.65"));
        assert!(empty_q.safe_halt);

        // Stale (45 days old) -> safe_halt
        let stale_bar = make_bar(as_of - Duration::days(45), dec("1.00"));
        let stale_q = check_series_quality("EREGL", &[stale_bar], as_of, 14, dec("0.65"));
        assert!(stale_q.safe_halt);

        // Outlier (+150% jump in 1 bar) -> safe_halt
        let b1 = make_bar(as_of - Duration::days(7), dec("1.00"));
        let b2 = make_bar(as_of, dec("2.50"));
        let out_q = check_series_quality("EREGL", &[b1, b2], as_of, 14, dec("0.65"));
        assert!(out_q.safe_halt);
    }

    #[test]
    fn peak_trough_and_accumulation_zone_detection() -> Result<(), Box<dyn std::error::Error>> {
        let as_of = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap_or(NaiveDate::MIN);
        let mut bars = Vec::new();
        for w in 0_i64..260 {
            let d = as_of - Duration::days((259 - w) * 7);
            // Peak $2.50 around week 60, then steady decline to $0.80
            let px = if w < 60 {
                dec("1.50") + Decimal::from(w) * dec("0.016")
            } else {
                (dec("2.46") - Decimal::from(w - 60) * dec("0.0083")).max(dec("0.80"))
            };
            bars.push(make_bar(d, px.round_dp(4)));
        }

        let item = build_radar_item("EREGL", &bars, Some(dec("1.00")), as_of)
            .ok_or("expected radar item")?;
        assert!(!item.quality.safe_halt);
        assert!(item.in_accumulation_zone);
        assert!(item.ema_200.is_some());
        assert!(item.kama.is_some());
        let r5 = item.range_5y.ok_or("missing 5y range")?;
        assert!(r5.distance_from_peak_pct < dec("-50"));
        Ok(())
    }
}
