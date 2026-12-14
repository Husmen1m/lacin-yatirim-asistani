#![forbid(unsafe_code)]

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use store::MarketBarRow;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum QualitySeverity {
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualityIssue {
    pub severity: QualitySeverity,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataQualityReport {
    pub symbol: String,
    pub is_healthy: bool,
    pub safe_halt: bool,
    pub bar_count: usize,
    pub latest_date: Option<NaiveDate>,
    pub stale_days: Option<i64>,
    pub issues: Vec<QualityIssue>,
}

/// Runs automated data quality checks (missing, stale, non-positive, inverted OHLC, extreme spike).
/// Any `Critical` violation flips `safe_halt = true` so the decision engine halts safely.
pub fn check_series_quality(
    symbol: &str,
    bars: &[MarketBarRow],
    as_of: NaiveDate,
    max_stale_days: i64,
    outlier_jump_ratio: Decimal,
) -> DataQualityReport {
    let mut issues = Vec::new();

    if bars.is_empty() {
        issues.push(QualityIssue {
            severity: QualitySeverity::Critical,
            code: "MISSING_SERIES".to_owned(),
            message: format!("{symbol} için piyasa bar verisi bulunamadı."),
        });
        return DataQualityReport {
            symbol: symbol.to_owned(),
            is_healthy: false,
            safe_halt: true,
            bar_count: 0,
            latest_date: None,
            stale_days: None,
            issues,
        };
    }

    let mut prev_close: Option<Decimal> = None;
    for bar in bars {
        if bar.close_usd <= Decimal::ZERO
            || bar.open_usd <= Decimal::ZERO
            || bar.high_usd <= Decimal::ZERO
            || bar.low_usd <= Decimal::ZERO
            || bar.usd_try_rate <= Decimal::ZERO
        {
            issues.push(QualityIssue {
                severity: QualitySeverity::Critical,
                code: "NON_POSITIVE_PRICE".to_owned(),
                message: format!(
                    "{symbol} ({}) pozitif olmayan fiyat veya kur tespit edildi.",
                    bar.bar_date
                ),
            });
            break;
        }
        if bar.high_usd < bar.low_usd {
            issues.push(QualityIssue {
                severity: QualitySeverity::Critical,
                code: "INVERTED_OHLC".to_owned(),
                message: format!(
                    "{symbol} ({}) yüksek fiyat ({}) düşük fiyattan ({}) küçük.",
                    bar.bar_date, bar.high_usd, bar.low_usd
                ),
            });
            break;
        }
        if let Some(prev) = prev_close {
            if let Some(jump) = (bar.close_usd - prev).abs().checked_div(prev) {
                if jump > outlier_jump_ratio {
                    issues.push(QualityIssue {
                        severity: QualitySeverity::Critical,
                        code: "OUTLIER_SPIKE".to_owned(),
                        message: format!(
                            "{symbol} ({}) tek barda %{} sıçrama tespit edildi (eşik: %{}).",
                            bar.bar_date,
                            (jump * Decimal::from(100)).round_dp(1),
                            (outlier_jump_ratio * Decimal::from(100)).round_dp(0)
                        ),
                    });
                    break;
                }
            }
        }
        prev_close = Some(bar.close_usd);
    }

    let latest_date = bars.last().map(|b| b.bar_date);
    let stale_days = latest_date.map(|d| (as_of - d).num_days().max(0));
    if let Some(days) = stale_days {
        if days > max_stale_days {
            issues.push(QualityIssue {
                severity: QualitySeverity::Critical,
                code: "STALE_DATA".to_owned(),
                message: format!(
                    "{symbol} en son veri {days} gün eski (maks. izin verilen: {max_stale_days} gün)."
                ),
            });
        }
    }

    if bars.len() < 25 {
        issues.push(QualityIssue {
            severity: QualitySeverity::Warning,
            code: "SHORT_HISTORY".to_owned(),
            message: format!(
                "{symbol} yalnızca {} bar içeriyor; uzun dönem EMA/KAMA için >=200 bar önerilir.",
                bars.len()
            ),
        });
    }

    let safe_halt = issues
        .iter()
        .any(|i| i.severity == QualitySeverity::Critical);
    let is_healthy = issues.is_empty();

    DataQualityReport {
        symbol: symbol.to_owned(),
        is_healthy,
        safe_halt,
        bar_count: bars.len(),
        latest_date,
        stale_days,
        issues,
    }
}
