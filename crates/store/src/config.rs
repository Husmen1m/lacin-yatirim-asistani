#![forbid(unsafe_code)]

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to read config file `{path}`: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse TOML config: {0}")]
    Toml(#[from] toml::de::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub profile: ProfileConfig,
    pub budget_and_freedom: BudgetAndFreedomConfig,
    pub reserves: ReservesConfig,
    pub allocation_one_third: AllocationOneThirdConfig,
    pub valuation: ValuationConfig,
    pub hunter_gatherer: HunterGathererConfig,
    pub staged_sell: StagedSellConfig,
    pub funds_and_bes: FundsAndBesConfig,
    pub metals_and_eurobond: MetalsAndEurobondConfig,
    #[serde(default)]
    pub watchlist: WatchlistConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileConfig {
    pub name: String,
    pub base_currency: String,
    pub horizon_years: u32,
    pub allow_leverage: bool,
    pub allow_auto_stop_loss: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetAndFreedomConfig {
    pub monthly_net_income_usd: Decimal,
    pub min_savings_rate: Decimal,
    pub monthly_expense_usd: Decimal,
    pub freedom_multiplier: u32,
    pub safe_withdrawal_rate: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReservesConfig {
    pub short_term_emergency_usd: Decimal,
    pub long_term_emergency_months_min: u32,
    pub long_term_emergency_months_max: u32,
    pub opportunity_fund_min_ratio: Decimal,
    pub opportunity_fund_target_ratio: Decimal,
    pub opportunity_fund_tranche_ratio: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllocationOneThirdConfig {
    pub equity_and_funds_target: Decimal,
    pub real_assets_target: Decimal,
    pub opportunity_fund_target: Decimal,
    pub tolerance_band: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValuationConfig {
    pub annual_usd_inflation_rate: Decimal,
    pub default_commission_rate: Decimal,
    pub default_bsmv_rate: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HunterGathererConfig {
    pub deadband_pct: Decimal,
    pub upper_step_1_pct: Decimal,
    pub upper_step_1_mult: Decimal,
    pub upper_step_2_pct: Decimal,
    pub upper_step_2_mult: Decimal,
    pub upper_hard_stop_pct: Decimal,
    pub lower_step_1_pct: Decimal,
    pub lower_step_1_mult: Decimal,
    pub lower_step_2_pct: Decimal,
    pub lower_step_2_mult: Decimal,
    pub lower_step_3_pct: Decimal,
    pub lower_step_3_mult: Decimal,
    pub single_equity_max_weight: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StagedSellConfig {
    pub tranches: Vec<Decimal>,
    pub min_real_usd_multiple: Decimal,
    pub classic_target_multiple: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FundsAndBesConfig {
    pub monthly_fund_budget_usd: Decimal,
    pub fund_min_weight: Decimal,
    pub fund_max_weight: Decimal,
    pub bes_account_count: u32,
    pub bes_max_rebalances_per_year: u32,
    pub bes_state_contribution_rate: Decimal,
    pub bes_monthly_contribution_usd: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetalsAndEurobondConfig {
    pub xau_xag_alert_ratio: Decimal,
    pub xau_xag_gold_to_silver_ratio: Decimal,
    pub xau_xag_silver_to_gold_safe: Decimal,
    pub xau_xag_silver_to_gold_agg: Decimal,
    pub xpt_xau_accumulate_ratio: Decimal,
    pub xpt_xau_take_profit_ratio: Decimal,
    pub eurobond_min_reinvest_ratio: Decimal,
    pub crypto_max_portfolio_ratio: Decimal,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WatchlistConfig {
    #[serde(default)]
    pub bist: Vec<BistWatchItem>,
    #[serde(default)]
    pub funds: Vec<FundWatchItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BistWatchItem {
    pub symbol: String,
    pub target_buy_usd: Decimal,
    pub base_monthly_qty: Decimal,
    pub target_exit_multiple: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FundWatchItem {
    pub symbol: String,
    pub category: String,
}

impl AppConfig {
    pub fn from_file(path: &std::path::Path) -> Result<Self, ConfigError> {
        let raw = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Self::from_toml_str(&raw)
    }

    pub fn from_toml_str(raw: &str) -> Result<Self, ConfigError> {
        let cfg: Self = toml::from_str(raw)?;
        Ok(cfg)
    }
}
