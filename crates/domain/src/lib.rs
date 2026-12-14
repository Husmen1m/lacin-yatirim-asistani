#![forbid(unsafe_code)]

use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Domain-level validation and arithmetic errors.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DomainError {
    #[error("currency mismatch: expected {expected:?}, got {actual:?}")]
    CurrencyMismatch {
        expected: Currency,
        actual: Currency,
    },
    #[error("invalid exchange rate: {0} (must be strictly positive)")]
    InvalidExchangeRate(Decimal),
    #[error("invalid quantity: {0} (must be non-negative)")]
    InvalidQuantity(Decimal),
    #[error("quantity must be strictly positive, got {0}")]
    NonPositiveQuantity(Decimal),
    #[error("invalid symbol: must be non-empty alphanumeric/dot/underscore")]
    InvalidSymbol,
    #[error("decimal arithmetic overflow")]
    ArithmeticOverflow,
    #[error("invalid annual inflation rate: {0} (must be > -1)")]
    InvalidInflationRate(Decimal),
    #[error("negative elapsed days not allowed for inflation compounding: {0}")]
    NegativeElapsedDays(i64),
}

/// Supported monetary currencies (ADR 0004 & R-04-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Currency {
    Try,
    Usd,
}

/// Exact monetary value using `rust_decimal::Decimal` (zero `f64`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Money {
    pub amount: Decimal,
    pub currency: Currency,
}

impl Money {
    pub fn new(amount: Decimal, currency: Currency) -> Self {
        Self { amount, currency }
    }

    pub fn usd(amount: Decimal) -> Self {
        Self {
            amount,
            currency: Currency::Usd,
        }
    }

    pub fn try_tl(amount: Decimal) -> Self {
        Self {
            amount,
            currency: Currency::Try,
        }
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, DomainError> {
        if self.currency != rhs.currency {
            return Err(DomainError::CurrencyMismatch {
                expected: self.currency,
                actual: rhs.currency,
            });
        }
        let sum = self
            .amount
            .checked_add(rhs.amount)
            .ok_or(DomainError::ArithmeticOverflow)?;
        Ok(Self::new(sum, self.currency))
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, DomainError> {
        if self.currency != rhs.currency {
            return Err(DomainError::CurrencyMismatch {
                expected: self.currency,
                actual: rhs.currency,
            });
        }
        let diff = self
            .amount
            .checked_sub(rhs.amount)
            .ok_or(DomainError::ArithmeticOverflow)?;
        Ok(Self::new(diff, self.currency))
    }

    pub fn to_usd(self, usd_try_rate: Decimal) -> Result<Money, DomainError> {
        if usd_try_rate <= Decimal::ZERO {
            return Err(DomainError::InvalidExchangeRate(usd_try_rate));
        }
        match self.currency {
            Currency::Usd => Ok(self),
            Currency::Try => {
                let usd = self
                    .amount
                    .checked_div(usd_try_rate)
                    .ok_or(DomainError::ArithmeticOverflow)?;
                Ok(Money::usd(usd))
            }
        }
    }
}

/// Non-negative asset quantity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Quantity(Decimal);

impl Quantity {
    pub fn new(value: Decimal) -> Result<Self, DomainError> {
        if value < Decimal::ZERO {
            return Err(DomainError::InvalidQuantity(value));
        }
        Ok(Self(value))
    }

    pub fn new_positive(value: Decimal) -> Result<Self, DomainError> {
        if value <= Decimal::ZERO {
            return Err(DomainError::NonPositiveQuantity(value));
        }
        Ok(Self(value))
    }

    pub fn zero() -> Self {
        Self(Decimal::ZERO)
    }

    pub fn value(self) -> Decimal {
        self.0
    }

    pub fn is_zero(self) -> bool {
        self.0.is_zero()
    }
}

/// Supported multi-asset classes under Yol A.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AssetClass {
    BistEquity,
    Fund,
    Bes,
    Gold,
    Silver,
    Platinum,
    Eurobond,
    Cash,
}

/// Validated uppercase asset symbol (e.g. "EREGL", "ALTIN.S1", "XAUUSD").
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Symbol(String);

impl Symbol {
    pub fn new(raw: &str) -> Result<Self, DomainError> {
        let trimmed = raw.trim().to_uppercase();
        if trimmed.is_empty()
            || !trimmed
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
        {
            return Err(DomainError::InvalidSymbol);
        }
        Ok(Self(trimmed))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Symbol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Daily or periodic market bar in USD terms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bar {
    pub date: NaiveDate,
    pub symbol: Symbol,
    pub asset_class: AssetClass,
    pub open_usd: Decimal,
    pub high_usd: Decimal,
    pub low_usd: Decimal,
    pub close_usd: Decimal,
    pub usd_try_rate: Decimal,
}

/// Trade side for fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Side {
    Buy,
    Sell,
}

/// Single executed lot/fill (append-only source of truth; enforces R-04-02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fill {
    pub fill_id: String,
    pub trade_date: NaiveDate,
    pub executed_at: DateTime<Utc>,
    pub symbol: Symbol,
    pub asset_class: AssetClass,
    pub side: Side,
    pub quantity: Quantity,
    pub unit_price: Money,
    pub usd_try_rate: Decimal,
    pub unit_cost_usd: Decimal,
    pub fee_usd: Decimal,
    pub tax_usd: Decimal,
    pub target_exit_mult: Option<Decimal>,
    pub proposal_id: Option<String>,
    pub note: String,
}

/// Logical cash buckets (R-03-01 & R-03-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CashBucket {
    DailyCash,
    EmergencyShort,
    EmergencyLong,
    OpportunityFund,
    BrokerCash,
    BesCash,
    EurobondCoupon,
}

/// Type of cash ledger entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CashEntryType {
    Deposit,
    Withdrawal,
    BuySettlement,
    SellSettlement,
    CouponIncome,
    DividendIncome,
    Fee,
    Tax,
    TransferIn,
    TransferOut,
}

/// Single cash ledger entry (append-only source of truth).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CashLedgerEntry {
    pub entry_id: String,
    pub occurred_at: DateTime<Utc>,
    pub bucket: CashBucket,
    pub entry_type: CashEntryType,
    pub amount: Money,
    pub usd_try_rate: Decimal,
    pub amount_usd: Decimal,
    pub related_fill_id: Option<String>,
    pub note: String,
}

/// Derived position view computed deterministically from `fills`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub symbol: Symbol,
    pub asset_class: AssetClass,
    pub quantity: Quantity,
    pub nominal_cost_usd: Decimal,
    pub real_cost_usd: Decimal,
    pub avg_nominal_unit_cost_usd: Decimal,
    pub avg_real_unit_cost_usd: Decimal,
    pub total_invested_real_usd: Decimal,
    pub cumulative_sell_proceeds_usd: Decimal,
    pub is_zero_cost: bool,
    pub remaining_capital_at_risk_usd: Decimal,
    pub market_price_usd: Option<Decimal>,
    pub market_value_usd: Option<Decimal>,
    pub unrealized_real_pnl_usd: Option<Decimal>,
    pub real_multiple: Option<Decimal>,
}

/// Proposal kind generated by the deterministic engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProposalKind {
    HunterBuy,
    StagedSell,
    BasketTransfer,
    FundMonthlyAlloc,
    BesRebalance,
    MetalParity,
    EurobondCouponSplit,
    ReserveAlert,
}

/// Lifecycle state of a manual-approval proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProposalStatus {
    Pending,
    Approved,
    Rejected,
    Executed,
    Expired,
}

/// Verbatim playbook evidence attached to a proposal card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleEvidenceRef {
    pub rule_id: String,
    pub video_id: String,
    pub published_at: String,
    pub timestamp: String,
    pub verbatim_quote: String,
}

/// Mandatory psychology reflection question on every proposal card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PsychologyCheck {
    pub question: String,
    pub acknowledged: bool,
}

/// Deterministic order/action proposal requiring explicit manual user approval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderProposal {
    pub proposal_id: String,
    pub created_at: DateTime<Utc>,
    pub status: ProposalStatus,
    pub kind: ProposalKind,
    pub symbol: Symbol,
    pub asset_class: AssetClass,
    pub suggested_qty: Option<Quantity>,
    pub suggested_amount_usd: Option<Decimal>,
    pub triggered_rule_ids: Vec<String>,
    pub evidence: Vec<RuleEvidenceRef>,
    pub psychology_checks: Vec<PsychologyCheck>,
    pub rationale: String,
}

/// Append-only SHA-256 hash-chained audit event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEvent {
    pub seq: u64,
    pub event_id: String,
    pub occurred_at: DateTime<Utc>,
    pub event_type: String,
    pub actor: String,
    pub entity_ref: String,
    pub payload_json: String,
    pub prev_hash: String,
    pub entry_hash: String,
}

/// Deterministic clock abstraction (no hidden wall-clock I/O in core crates).
pub trait MarketClock {
    fn now_utc(&self) -> DateTime<Utc>;

    fn today(&self) -> NaiveDate {
        self.now_utc().date_naive()
    }
}

/// Fixed deterministic clock for replay, simulation, and unit tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedClock {
    now: DateTime<Utc>,
}

impl FixedClock {
    pub fn new(now: DateTime<Utc>) -> Self {
        Self { now }
    }
}

impl MarketClock for FixedClock {
    fn now_utc(&self) -> DateTime<Utc> {
        self.now
    }
}

/// Computes `(1 + annual_rate)^(elapsed_days / 365)` purely in `Decimal`
/// via exact Taylor series for `ln(1 + r)` and `exp(x)` — zero `f64`.
///
/// For `elapsed_days == 0` or `annual_rate == 0`, returns `Decimal::ONE`.
/// Accurate to >15 decimal digits for standard inflation rates (`|r| <= 0.25`)
/// and multi-decade horizons (`0..=100` years).
pub fn compound_inflation_factor(
    annual_rate: Decimal,
    elapsed_days: i64,
) -> Result<Decimal, DomainError> {
    if annual_rate <= Decimal::NEGATIVE_ONE {
        return Err(DomainError::InvalidInflationRate(annual_rate));
    }
    if elapsed_days < 0 {
        return Err(DomainError::NegativeElapsedDays(elapsed_days));
    }
    if elapsed_days == 0 || annual_rate.is_zero() {
        return Ok(Decimal::ONE);
    }

    let full_years = elapsed_days / 365;
    let rem_days = elapsed_days % 365;

    let one_plus_r = Decimal::ONE
        .checked_add(annual_rate)
        .ok_or(DomainError::ArithmeticOverflow)?;

    // Exact integer-year power via exponentiation by squaring.
    let mut int_factor = Decimal::ONE;
    let mut base = one_plus_r;
    let mut exp_u = full_years as u64;
    while exp_u > 0 {
        if exp_u % 2 == 1 {
            int_factor = int_factor
                .checked_mul(base)
                .ok_or(DomainError::ArithmeticOverflow)?;
        }
        exp_u /= 2;
        if exp_u > 0 {
            base = base
                .checked_mul(base)
                .ok_or(DomainError::ArithmeticOverflow)?;
        }
    }

    if rem_days == 0 {
        return Ok(int_factor);
    }

    // Fractional year part: exp((rem_days / 365) * ln(1 + r)).
    // Use atanh transform: ln(1 + r) = 2 * sum_{k=0..} u^(2k+1) / (2k+1) where u = r / (2 + r).
    // Since |u| < 1 for all r > -1, this converges rapidly for every valid rate.
    let two = Decimal::from(2);
    let denom = two
        .checked_add(annual_rate)
        .ok_or(DomainError::ArithmeticOverflow)?;
    let u = annual_rate
        .checked_div(denom)
        .ok_or(DomainError::ArithmeticOverflow)?;
    let u_sq = u.checked_mul(u).ok_or(DomainError::ArithmeticOverflow)?;

    let mut ln_sum = Decimal::ZERO;
    let mut u_pow = u;
    for k in 0_u32..24 {
        let odd = Decimal::from(2 * k + 1);
        let term = u_pow
            .checked_div(odd)
            .ok_or(DomainError::ArithmeticOverflow)?;
        ln_sum = ln_sum
            .checked_add(term)
            .ok_or(DomainError::ArithmeticOverflow)?;
        if term.abs() < Decimal::new(1, 24) {
            break;
        }
        u_pow = match u_pow.checked_mul(u_sq) {
            Some(v) => v,
            None => break,
        };
    }
    let ln_one_plus_r = ln_sum
        .checked_mul(two)
        .ok_or(DomainError::ArithmeticOverflow)?;

    let frac_years = Decimal::from(rem_days)
        .checked_div(Decimal::from(365))
        .ok_or(DomainError::ArithmeticOverflow)?;
    let x = frac_years
        .checked_mul(ln_one_plus_r)
        .ok_or(DomainError::ArithmeticOverflow)?;

    // exp(x) = sum_{k=0..} x^k / k!
    let mut exp_sum = Decimal::ONE;
    let mut term = Decimal::ONE;
    for k in 1_u32..32 {
        term = match term
            .checked_mul(x)
            .and_then(|v| v.checked_div(Decimal::from(k)))
        {
            Some(v) => v,
            None => break,
        };
        exp_sum = exp_sum
            .checked_add(term)
            .ok_or(DomainError::ArithmeticOverflow)?;
        if term.abs() < Decimal::new(1, 24) {
            break;
        }
    }

    int_factor
        .checked_mul(exp_sum)
        .ok_or(DomainError::ArithmeticOverflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn dec(s: &str) -> Decimal {
        match Decimal::from_str(s) {
            Ok(d) => d,
            Err(_) => Decimal::ZERO,
        }
    }

    #[test]
    fn money_currency_conversion_and_mismatch() {
        let tl = Money::try_tl(dec("4450"));
        let usd = tl.to_usd(dec("44.50"));
        assert_eq!(usd, Ok(Money::usd(dec("100"))));

        let mismatch = tl.checked_add(Money::usd(dec("10")));
        assert!(matches!(
            mismatch,
            Err(DomainError::CurrencyMismatch { .. })
        ));
    }

    #[test]
    fn inflation_factor_exact_integer_and_fractional_years() {
        // Exact 1 year at 3% -> 1.03
        let f1 = compound_inflation_factor(dec("0.03"), 365);
        assert_eq!(f1, Ok(dec("1.03")));

        // Exact 24 years at 3% -> ~2.03279410646 (Rule of 72 check!)
        let f24 = compound_inflation_factor(dec("0.03"), 365 * 24);
        assert!(f24.is_ok());
        if let Ok(val) = f24 {
            assert_eq!(val.round_dp(4), dec("2.0328"));
        }

        // Half year (182.5 -> 183 days) at 3% -> ~1.01493
        let f_half = compound_inflation_factor(dec("0.03"), 183);
        assert!(f_half.is_ok());
        if let Ok(val) = f_half {
            assert_eq!(val.round_dp(5), dec("1.01493"));
        }
    }
}
