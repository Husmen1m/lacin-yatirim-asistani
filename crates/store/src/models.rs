#![forbid(unsafe_code)]

use chrono::{DateTime, NaiveDate, Utc};
use domain::{
    AssetClass, CashBucket, CashEntryType, Currency, ProposalKind, ProposalStatus, PsychologyCheck,
    RuleEvidenceRef, Side,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CashLedgerRow {
    pub id: i64,
    pub entry_uuid: String,
    pub occurred_at: DateTime<Utc>,
    pub account_bucket: CashBucket,
    pub entry_type: CashEntryType,
    pub currency: Currency,
    pub amount: Decimal,
    pub usd_try_rate: Decimal,
    pub amount_usd: Decimal,
    pub related_fill_id: Option<i64>,
    pub note: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewCashEntry {
    pub occurred_at: Option<DateTime<Utc>>,
    pub account_bucket: CashBucket,
    pub entry_type: CashEntryType,
    pub currency: Currency,
    pub amount: Decimal,
    pub usd_try_rate: Decimal,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FillRow {
    pub id: i64,
    pub fill_uuid: String,
    pub trade_date: NaiveDate,
    pub executed_at: DateTime<Utc>,
    pub symbol: String,
    pub asset_class: AssetClass,
    pub side: Side,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub currency: Currency,
    pub usd_try_rate: Decimal,
    pub unit_cost_usd: Decimal,
    pub fee_usd: Decimal,
    pub tax_usd: Decimal,
    pub target_exit_mult: Option<Decimal>,
    pub proposal_uuid: Option<String>,
    pub note: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewFillInput {
    pub trade_date: NaiveDate,
    pub executed_at: Option<DateTime<Utc>>,
    pub symbol: String,
    pub asset_class: AssetClass,
    pub side: Side,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub currency: Currency,
    pub usd_try_rate: Decimal,
    pub fee_usd: Decimal,
    pub tax_usd: Decimal,
    pub target_exit_mult: Option<Decimal>,
    pub proposal_uuid: Option<String>,
    pub settlement_bucket: Option<CashBucket>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketSnapshotRow {
    pub as_of_date: NaiveDate,
    pub symbol: String,
    pub asset_class: AssetClass,
    pub price_usd: Decimal,
    pub price_try: Decimal,
    pub usd_try_rate: Decimal,
    pub monthly_return: Option<Decimal>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketBarRow {
    pub bar_date: NaiveDate,
    pub symbol: String,
    pub asset_class: AssetClass,
    pub open_usd: Decimal,
    pub high_usd: Decimal,
    pub low_usd: Decimal,
    pub close_usd: Decimal,
    pub usd_try_rate: Decimal,
    pub source: String,
    pub fetched_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchlistRow {
    pub symbol: String,
    pub asset_class: AssetClass,
    pub category: String,
    pub target_buy_usd: Option<Decimal>,
    pub base_monthly_qty: Option<Decimal>,
    pub target_exit_mult: Option<Decimal>,
    pub note: String,
    pub enabled: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BesRebalanceRow {
    pub id: i64,
    pub account_name: String,
    pub calendar_year: i32,
    pub occurred_at: DateTime<Utc>,
    pub from_allocation: String,
    pub to_allocation: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewBesRebalance {
    pub account_name: String,
    pub calendar_year: i32,
    pub from_allocation: String,
    pub to_allocation: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalRecord {
    pub proposal_uuid: String,
    pub created_at: DateTime<Utc>,
    pub status: ProposalStatus,
    pub proposal_kind: ProposalKind,
    pub symbol: String,
    pub asset_class: AssetClass,
    pub suggested_qty: Option<Decimal>,
    pub suggested_amount_usd: Option<Decimal>,
    pub triggered_rule_ids: Vec<String>,
    pub evidence: Vec<RuleEvidenceRef>,
    pub psychology_checks: Vec<PsychologyCheck>,
    pub rationale: String,
    pub decided_at: Option<DateTime<Utc>>,
    pub decision_note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditChainStatus {
    pub chain_valid: bool,
    pub total_events: usize,
    pub latest_hash: String,
    pub error_message: Option<String>,
}
