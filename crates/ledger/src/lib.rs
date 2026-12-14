#![forbid(unsafe_code)]

use std::collections::{BTreeMap, VecDeque};

use chrono::NaiveDate;
use domain::{
    compound_inflation_factor, AssetClass, CashBucket, CashEntryType, CashLedgerEntry, Currency,
    DomainError, Fill, Money, Position, Quantity, Side, Symbol,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Ledger accounting and reconciliation errors.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LedgerError {
    #[error("domain error: {0}")]
    Domain(#[from] DomainError),
    #[error("duplicate fill_id: {0}")]
    DuplicateFillId(String),
    #[error("duplicate cash entry_id: {0}")]
    DuplicateCashEntryId(String),
    #[error(
        "fill `{fill_id}` attempts to sell {requested} of {symbol}, but only {available} held"
    )]
    OversoldPosition {
        fill_id: String,
        symbol: String,
        requested: Decimal,
        available: Decimal,
    },
    #[error("fill `{fill_id}` trade_date {trade_date} is after valuation date {as_of}")]
    FutureFillDate {
        fill_id: String,
        trade_date: NaiveDate,
        as_of: NaiveDate,
    },
    #[error("missing market USD price for open position `{0}`")]
    MissingMarketPrice(String),
    #[error("invalid monthly expense USD: {0} (must be > 0)")]
    InvalidMonthlyExpense(Decimal),
    #[error("invalid freedom multiplier: {0} (must be > 0)")]
    InvalidFreedomMultiplier(u32),
    #[error("cash ledger reconciliation mismatch for fill `{fill_id}`: expected {expected_usd} USD, recorded {recorded_usd} USD")]
    SettlementMismatch {
        fill_id: String,
        expected_usd: Decimal,
        recorded_usd: Decimal,
    },
    #[error("cash ledger total mismatch: bucket sum {bucket_sum} != raw sum {raw_sum}")]
    CashTotalMismatch {
        bucket_sum: Decimal,
        raw_sum: Decimal,
    },
    #[error("decimal arithmetic overflow")]
    ArithmeticOverflow,
}

#[derive(Debug, Clone)]
struct OpenLot {
    trade_date: NaiveDate,
    qty: Decimal,
    unit_cost_usd: Decimal,
    unit_overhead_usd: Decimal, // (fee_usd + tax_usd) / original_qty
}

/// Financial freedom (300x / 4% rule) snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinancialFreedomStatus {
    pub monthly_expense_usd: Decimal,
    pub multiplier: u32,
    pub target_net_worth_usd: Decimal,
    pub progress_ratio: Decimal,
    pub implied_annual_withdrawal_usd: Decimal,
}

/// Two-tier emergency fund snapshot (R-03-01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmergencyFundStatus {
    pub short_term_actual_usd: Decimal,
    pub short_term_target_usd: Decimal,
    pub long_term_actual_usd: Decimal,
    pub long_term_target_min_usd: Decimal,
    pub long_term_target_max_usd: Decimal,
    pub is_healthy: bool,
}

/// 1/3 investable portfolio allocation breakdown (R-02-02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OneThirdBuckets {
    pub investable_total_usd: Decimal,
    pub equity_and_funds_usd: Decimal,
    pub real_assets_usd: Decimal,
    pub opportunity_fund_usd: Decimal,
    pub equity_and_funds_ratio: Decimal,
    pub real_assets_ratio: Decimal,
    pub opportunity_fund_ratio: Decimal,
}

/// Complete portfolio valuation summary derived deterministically from `Ledger`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortfolioSummary {
    pub as_of: NaiveDate,
    pub usd_try_rate: Decimal,
    pub total_net_worth_usd: Decimal,
    pub total_net_worth_try: Decimal,
    pub total_cash_usd: Decimal,
    pub total_positions_value_usd: Decimal,
    pub cash_by_bucket_usd: BTreeMap<CashBucket, Decimal>,
    pub financial_freedom: FinancialFreedomStatus,
    pub emergency_fund: EmergencyFundStatus,
    pub one_third_buckets: OneThirdBuckets,
}

/// Parameters required to compute a `PortfolioSummary`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SummaryParams {
    pub as_of: NaiveDate,
    pub usd_try_rate: Decimal,
    pub annual_usd_inflation_rate: Decimal,
    pub monthly_expense_usd: Decimal,
    pub freedom_multiplier: u32,
    pub short_term_emergency_target_usd: Decimal,
    pub long_term_emergency_months_min: u32,
    pub long_term_emergency_months_max: u32,
}

/// Single-source-of-truth ledger holding append-only `cash_entries` and `fills`.
/// Positions are NEVER stored mutably; they are always derived via `derive_positions`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    cash_entries: Vec<CashLedgerEntry>,
    fills: Vec<Fill>,
}

impl Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cash_entries(&self) -> &[CashLedgerEntry] {
        &self.cash_entries
    }

    pub fn fills(&self) -> &[Fill] {
        &self.fills
    }

    pub fn append_cash(&mut self, entry: CashLedgerEntry) -> Result<(), LedgerError> {
        if self
            .cash_entries
            .iter()
            .any(|e| e.entry_id == entry.entry_id)
        {
            return Err(LedgerError::DuplicateCashEntryId(entry.entry_id));
        }
        if entry.usd_try_rate <= Decimal::ZERO {
            return Err(DomainError::InvalidExchangeRate(entry.usd_try_rate).into());
        }
        self.cash_entries.push(entry);
        Ok(())
    }

    pub fn append_fill(&mut self, fill: Fill) -> Result<(), LedgerError> {
        if self.fills.iter().any(|f| f.fill_id == fill.fill_id) {
            return Err(LedgerError::DuplicateFillId(fill.fill_id));
        }
        if fill.quantity.is_zero() {
            return Err(DomainError::NonPositiveQuantity(fill.quantity.value()).into());
        }
        if fill.usd_try_rate <= Decimal::ZERO {
            return Err(DomainError::InvalidExchangeRate(fill.usd_try_rate).into());
        }
        self.fills.push(fill);
        Ok(())
    }

    /// Atomically appends a `Fill` and its exact matching `CashLedgerEntry` settlement.
    pub fn record_fill_with_settlement(
        &mut self,
        fill: Fill,
        bucket: CashBucket,
        cash_entry_id: String,
    ) -> Result<(), LedgerError> {
        let gross_usd = fill
            .quantity
            .value()
            .checked_mul(fill.unit_cost_usd)
            .ok_or(LedgerError::ArithmeticOverflow)?;
        let overhead_usd = fill
            .fee_usd
            .checked_add(fill.tax_usd)
            .ok_or(LedgerError::ArithmeticOverflow)?;

        let (entry_type, signed_usd) = match fill.side {
            Side::Buy => {
                let total_out = gross_usd
                    .checked_add(overhead_usd)
                    .ok_or(LedgerError::ArithmeticOverflow)?;
                (CashEntryType::BuySettlement, -total_out)
            }
            Side::Sell => {
                let total_in = gross_usd
                    .checked_sub(overhead_usd)
                    .ok_or(LedgerError::ArithmeticOverflow)?;
                (CashEntryType::SellSettlement, total_in)
            }
        };

        let cash_entry = CashLedgerEntry {
            entry_id: cash_entry_id,
            occurred_at: fill.executed_at,
            bucket,
            entry_type,
            amount: Money::usd(signed_usd),
            usd_try_rate: fill.usd_try_rate,
            amount_usd: signed_usd,
            related_fill_id: Some(fill.fill_id.clone()),
            note: format!("Settlement for fill {}", fill.fill_id),
        };

        // Validate duplicates before mutating either vector.
        if self.fills.iter().any(|f| f.fill_id == fill.fill_id) {
            return Err(LedgerError::DuplicateFillId(fill.fill_id));
        }
        if self
            .cash_entries
            .iter()
            .any(|e| e.entry_id == cash_entry.entry_id)
        {
            return Err(LedgerError::DuplicateCashEntryId(cash_entry.entry_id));
        }

        self.append_fill(fill)?;
        self.append_cash(cash_entry)?;
        Ok(())
    }

    /// Reconciles all cash buckets and verifies `0` difference against raw entries
    /// and against every linked fill settlement.
    pub fn reconcile_cash(&self) -> Result<BTreeMap<CashBucket, Decimal>, LedgerError> {
        let mut by_bucket: BTreeMap<CashBucket, Decimal> = BTreeMap::new();
        let mut raw_sum = Decimal::ZERO;

        for entry in &self.cash_entries {
            let bucket_val = by_bucket.entry(entry.bucket).or_insert(Decimal::ZERO);
            *bucket_val = bucket_val
                .checked_add(entry.amount_usd)
                .ok_or(LedgerError::ArithmeticOverflow)?;
            raw_sum = raw_sum
                .checked_add(entry.amount_usd)
                .ok_or(LedgerError::ArithmeticOverflow)?;
        }

        let mut bucket_sum = Decimal::ZERO;
        for v in by_bucket.values() {
            bucket_sum = bucket_sum
                .checked_add(*v)
                .ok_or(LedgerError::ArithmeticOverflow)?;
        }
        if bucket_sum != raw_sum {
            return Err(LedgerError::CashTotalMismatch {
                bucket_sum,
                raw_sum,
            });
        }

        // Verify every fill-linked settlement equals the exact fill USD impact.
        for fill in &self.fills {
            let linked: Vec<&CashLedgerEntry> = self
                .cash_entries
                .iter()
                .filter(|e| e.related_fill_id.as_deref() == Some(fill.fill_id.as_str()))
                .collect();
            if linked.is_empty() {
                continue;
            }
            let mut recorded_usd = Decimal::ZERO;
            for e in linked {
                recorded_usd = recorded_usd
                    .checked_add(e.amount_usd)
                    .ok_or(LedgerError::ArithmeticOverflow)?;
            }
            let gross = fill
                .quantity
                .value()
                .checked_mul(fill.unit_cost_usd)
                .ok_or(LedgerError::ArithmeticOverflow)?;
            let overhead = fill
                .fee_usd
                .checked_add(fill.tax_usd)
                .ok_or(LedgerError::ArithmeticOverflow)?;
            let expected_usd = match fill.side {
                Side::Buy => {
                    -(gross
                        .checked_add(overhead)
                        .ok_or(LedgerError::ArithmeticOverflow)?)
                }
                Side::Sell => gross
                    .checked_sub(overhead)
                    .ok_or(LedgerError::ArithmeticOverflow)?,
            };
            if (recorded_usd - expected_usd).abs() > Decimal::new(1, 8) {
                return Err(LedgerError::SettlementMismatch {
                    fill_id: fill.fill_id.clone(),
                    expected_usd,
                    recorded_usd,
                });
            }
        }

        Ok(by_bucket)
    }

    /// Derives every symbol's position deterministically from `fills` using FIFO lots
    /// and annual USD inflation adjustment (`R-04-01`, `R-06-02`).
    pub fn derive_positions(
        &self,
        as_of: NaiveDate,
        market_prices_usd: &BTreeMap<Symbol, Decimal>,
        annual_usd_inflation_rate: Decimal,
    ) -> Result<Vec<Position>, LedgerError> {
        let mut sorted_fills: Vec<&Fill> = self.fills.iter().collect();
        sorted_fills.sort_by(|a, b| {
            a.trade_date
                .cmp(&b.trade_date)
                .then_with(|| a.executed_at.cmp(&b.executed_at))
                .then_with(|| a.fill_id.cmp(&b.fill_id))
        });

        struct SymbolState {
            asset_class: AssetClass,
            lots: VecDeque<OpenLot>,
            total_invested_real_usd: Decimal,
            cumulative_sell_proceeds_usd: Decimal,
        }

        let mut states: BTreeMap<Symbol, SymbolState> = BTreeMap::new();

        for fill in sorted_fills {
            if fill.trade_date > as_of {
                return Err(LedgerError::FutureFillDate {
                    fill_id: fill.fill_id.clone(),
                    trade_date: fill.trade_date,
                    as_of,
                });
            }
            let elapsed_days = (as_of - fill.trade_date).num_days();
            let inflation_factor =
                compound_inflation_factor(annual_usd_inflation_rate, elapsed_days)?;

            let state = states
                .entry(fill.symbol.clone())
                .or_insert_with(|| SymbolState {
                    asset_class: fill.asset_class,
                    lots: VecDeque::new(),
                    total_invested_real_usd: Decimal::ZERO,
                    cumulative_sell_proceeds_usd: Decimal::ZERO,
                });

            let qty = fill.quantity.value();
            let overhead = fill
                .fee_usd
                .checked_add(fill.tax_usd)
                .ok_or(LedgerError::ArithmeticOverflow)?;

            match fill.side {
                Side::Buy => {
                    let nominal_total = qty
                        .checked_mul(fill.unit_cost_usd)
                        .and_then(|v| v.checked_add(overhead))
                        .ok_or(LedgerError::ArithmeticOverflow)?;
                    let real_total = nominal_total
                        .checked_mul(inflation_factor)
                        .ok_or(LedgerError::ArithmeticOverflow)?;
                    state.total_invested_real_usd = state
                        .total_invested_real_usd
                        .checked_add(real_total)
                        .ok_or(LedgerError::ArithmeticOverflow)?;

                    let unit_overhead = overhead
                        .checked_div(qty)
                        .ok_or(LedgerError::ArithmeticOverflow)?;
                    state.lots.push_back(OpenLot {
                        trade_date: fill.trade_date,
                        qty,
                        unit_cost_usd: fill.unit_cost_usd,
                        unit_overhead_usd: unit_overhead,
                    });
                }
                Side::Sell => {
                    let available: Decimal = state.lots.iter().map(|l| l.qty).sum();
                    if qty > available {
                        return Err(LedgerError::OversoldPosition {
                            fill_id: fill.fill_id.clone(),
                            symbol: fill.symbol.as_str().to_owned(),
                            requested: qty,
                            available,
                        });
                    }
                    let mut remaining_to_sell = qty;
                    while remaining_to_sell > Decimal::ZERO {
                        let Some(front) = state.lots.front_mut() else {
                            return Err(LedgerError::OversoldPosition {
                                fill_id: fill.fill_id.clone(),
                                symbol: fill.symbol.as_str().to_owned(),
                                requested: qty,
                                available,
                            });
                        };
                        if front.qty <= remaining_to_sell {
                            remaining_to_sell -= front.qty;
                            state.lots.pop_front();
                        } else {
                            front.qty -= remaining_to_sell;
                            remaining_to_sell = Decimal::ZERO;
                        }
                    }

                    let net_proceeds = qty
                        .checked_mul(fill.unit_cost_usd)
                        .and_then(|v| v.checked_sub(overhead))
                        .ok_or(LedgerError::ArithmeticOverflow)?;
                    state.cumulative_sell_proceeds_usd = state
                        .cumulative_sell_proceeds_usd
                        .checked_add(net_proceeds)
                        .ok_or(LedgerError::ArithmeticOverflow)?;
                }
            }
        }

        let mut positions = Vec::with_capacity(states.len());
        for (symbol, state) in states {
            let mut total_qty = Decimal::ZERO;
            let mut nominal_cost = Decimal::ZERO;
            let mut real_cost = Decimal::ZERO;

            for lot in &state.lots {
                total_qty = total_qty
                    .checked_add(lot.qty)
                    .ok_or(LedgerError::ArithmeticOverflow)?;
                let unit_all_in = lot
                    .unit_cost_usd
                    .checked_add(lot.unit_overhead_usd)
                    .ok_or(LedgerError::ArithmeticOverflow)?;
                let lot_nom = lot
                    .qty
                    .checked_mul(unit_all_in)
                    .ok_or(LedgerError::ArithmeticOverflow)?;
                let elapsed = (as_of - lot.trade_date).num_days();
                let factor = compound_inflation_factor(annual_usd_inflation_rate, elapsed)?;
                let lot_real = lot_nom
                    .checked_mul(factor)
                    .ok_or(LedgerError::ArithmeticOverflow)?;

                nominal_cost = nominal_cost
                    .checked_add(lot_nom)
                    .ok_or(LedgerError::ArithmeticOverflow)?;
                real_cost = real_cost
                    .checked_add(lot_real)
                    .ok_or(LedgerError::ArithmeticOverflow)?;
            }

            let avg_nom = if total_qty > Decimal::ZERO {
                nominal_cost
                    .checked_div(total_qty)
                    .ok_or(LedgerError::ArithmeticOverflow)?
            } else {
                Decimal::ZERO
            };
            let avg_real = if total_qty > Decimal::ZERO {
                real_cost
                    .checked_div(total_qty)
                    .ok_or(LedgerError::ArithmeticOverflow)?
            } else {
                Decimal::ZERO
            };

            let is_zero_cost = total_qty > Decimal::ZERO
                && state.cumulative_sell_proceeds_usd >= state.total_invested_real_usd;
            let remaining_capital_at_risk = (state.total_invested_real_usd
                - state.cumulative_sell_proceeds_usd)
                .max(Decimal::ZERO);

            let market_price_usd = market_prices_usd.get(&symbol).copied();
            let market_value_usd = match market_price_usd {
                Some(px) => Some(
                    total_qty
                        .checked_mul(px)
                        .ok_or(LedgerError::ArithmeticOverflow)?,
                ),
                None => None,
            };
            let unrealized_real_pnl_usd = market_value_usd.map(|mv| mv - real_cost);
            let real_multiple = match (market_value_usd, real_cost > Decimal::ZERO) {
                (Some(mv), true) => mv.checked_div(real_cost),
                _ => None,
            };

            positions.push(Position {
                symbol,
                asset_class: state.asset_class,
                quantity: Quantity::new(total_qty)?,
                nominal_cost_usd: nominal_cost.round_dp(4),
                real_cost_usd: real_cost.round_dp(4),
                avg_nominal_unit_cost_usd: avg_nom.round_dp(6),
                avg_real_unit_cost_usd: avg_real.round_dp(6),
                total_invested_real_usd: state.total_invested_real_usd.round_dp(4),
                cumulative_sell_proceeds_usd: state.cumulative_sell_proceeds_usd.round_dp(4),
                is_zero_cost,
                remaining_capital_at_risk_usd: remaining_capital_at_risk.round_dp(4),
                market_price_usd,
                market_value_usd: market_value_usd.map(|v| v.round_dp(4)),
                unrealized_real_pnl_usd: unrealized_real_pnl_usd.map(|v| v.round_dp(4)),
                real_multiple: real_multiple.map(|v| v.round_dp(4)),
            });
        }

        Ok(positions)
    }

    /// Computes Net Worth, 300x Financial Freedom progress, 1/3 buckets, and Emergency Fund health.
    pub fn portfolio_summary(
        &self,
        params: SummaryParams,
        market_prices_usd: &BTreeMap<Symbol, Decimal>,
    ) -> Result<PortfolioSummary, LedgerError> {
        if params.usd_try_rate <= Decimal::ZERO {
            return Err(DomainError::InvalidExchangeRate(params.usd_try_rate).into());
        }
        if params.monthly_expense_usd <= Decimal::ZERO {
            return Err(LedgerError::InvalidMonthlyExpense(
                params.monthly_expense_usd,
            ));
        }
        if params.freedom_multiplier == 0 {
            return Err(LedgerError::InvalidFreedomMultiplier(
                params.freedom_multiplier,
            ));
        }

        let cash_by_bucket = self.reconcile_cash()?;
        let positions = self.derive_positions(
            params.as_of,
            market_prices_usd,
            params.annual_usd_inflation_rate,
        )?;

        let mut total_cash_usd = Decimal::ZERO;
        for val in cash_by_bucket.values() {
            total_cash_usd = total_cash_usd
                .checked_add(*val)
                .ok_or(LedgerError::ArithmeticOverflow)?;
        }

        let mut total_positions_value_usd = Decimal::ZERO;
        let mut equity_and_funds_usd = Decimal::ZERO;
        let mut real_assets_usd = Decimal::ZERO;

        for pos in &positions {
            if pos.quantity.is_zero() {
                continue;
            }
            let mv = pos
                .market_value_usd
                .ok_or_else(|| LedgerError::MissingMarketPrice(pos.symbol.as_str().to_owned()))?;
            total_positions_value_usd = total_positions_value_usd
                .checked_add(mv)
                .ok_or(LedgerError::ArithmeticOverflow)?;

            match pos.asset_class {
                AssetClass::BistEquity | AssetClass::Fund | AssetClass::Bes => {
                    equity_and_funds_usd = equity_and_funds_usd
                        .checked_add(mv)
                        .ok_or(LedgerError::ArithmeticOverflow)?;
                }
                AssetClass::Gold
                | AssetClass::Silver
                | AssetClass::Platinum
                | AssetClass::Eurobond => {
                    real_assets_usd = real_assets_usd
                        .checked_add(mv)
                        .ok_or(LedgerError::ArithmeticOverflow)?;
                }
                AssetClass::Cash => {}
            }
        }

        let broker_cash = cash_by_bucket
            .get(&CashBucket::BrokerCash)
            .copied()
            .unwrap_or(Decimal::ZERO);
        let bes_cash = cash_by_bucket
            .get(&CashBucket::BesCash)
            .copied()
            .unwrap_or(Decimal::ZERO);
        equity_and_funds_usd = equity_and_funds_usd
            .checked_add(broker_cash)
            .and_then(|v| v.checked_add(bes_cash))
            .ok_or(LedgerError::ArithmeticOverflow)?;

        let opportunity_fund_usd = cash_by_bucket
            .get(&CashBucket::OpportunityFund)
            .copied()
            .unwrap_or(Decimal::ZERO);

        let total_net_worth_usd = total_cash_usd
            .checked_add(total_positions_value_usd)
            .ok_or(LedgerError::ArithmeticOverflow)?;
        let total_net_worth_try = total_net_worth_usd
            .checked_mul(params.usd_try_rate)
            .ok_or(LedgerError::ArithmeticOverflow)?;

        let target_net_worth_usd = params
            .monthly_expense_usd
            .checked_mul(Decimal::from(params.freedom_multiplier))
            .ok_or(LedgerError::ArithmeticOverflow)?;
        let progress_ratio = total_net_worth_usd
            .checked_div(target_net_worth_usd)
            .ok_or(LedgerError::ArithmeticOverflow)?;
        let implied_annual_withdrawal_usd = total_net_worth_usd
            .checked_mul(Decimal::new(4, 2))
            .ok_or(LedgerError::ArithmeticOverflow)?;

        let short_actual = cash_by_bucket
            .get(&CashBucket::EmergencyShort)
            .copied()
            .unwrap_or(Decimal::ZERO);
        let long_actual = cash_by_bucket
            .get(&CashBucket::EmergencyLong)
            .copied()
            .unwrap_or(Decimal::ZERO);
        let long_min = params
            .monthly_expense_usd
            .checked_mul(Decimal::from(params.long_term_emergency_months_min))
            .ok_or(LedgerError::ArithmeticOverflow)?;
        let long_max = params
            .monthly_expense_usd
            .checked_mul(Decimal::from(params.long_term_emergency_months_max))
            .ok_or(LedgerError::ArithmeticOverflow)?;
        let emergency_healthy =
            short_actual >= params.short_term_emergency_target_usd && long_actual >= long_min;

        let investable_total = equity_and_funds_usd
            .checked_add(real_assets_usd)
            .and_then(|v| v.checked_add(opportunity_fund_usd))
            .ok_or(LedgerError::ArithmeticOverflow)?;

        let (eq_ratio, real_ratio, opp_ratio) = if investable_total > Decimal::ZERO {
            (
                equity_and_funds_usd
                    .checked_div(investable_total)
                    .ok_or(LedgerError::ArithmeticOverflow)?
                    .round_dp(4),
                real_assets_usd
                    .checked_div(investable_total)
                    .ok_or(LedgerError::ArithmeticOverflow)?
                    .round_dp(4),
                opportunity_fund_usd
                    .checked_div(investable_total)
                    .ok_or(LedgerError::ArithmeticOverflow)?
                    .round_dp(4),
            )
        } else {
            (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO)
        };

        Ok(PortfolioSummary {
            as_of: params.as_of,
            usd_try_rate: params.usd_try_rate,
            total_net_worth_usd: total_net_worth_usd.round_dp(2),
            total_net_worth_try: total_net_worth_try.round_dp(2),
            total_cash_usd: total_cash_usd.round_dp(2),
            total_positions_value_usd: total_positions_value_usd.round_dp(2),
            cash_by_bucket_usd: cash_by_bucket,
            financial_freedom: FinancialFreedomStatus {
                monthly_expense_usd: params.monthly_expense_usd,
                multiplier: params.freedom_multiplier,
                target_net_worth_usd: target_net_worth_usd.round_dp(2),
                progress_ratio: progress_ratio.round_dp(4),
                implied_annual_withdrawal_usd: implied_annual_withdrawal_usd.round_dp(2),
            },
            emergency_fund: EmergencyFundStatus {
                short_term_actual_usd: short_actual.round_dp(2),
                short_term_target_usd: params.short_term_emergency_target_usd.round_dp(2),
                long_term_actual_usd: long_actual.round_dp(2),
                long_term_target_min_usd: long_min.round_dp(2),
                long_term_target_max_usd: long_max.round_dp(2),
                is_healthy: emergency_healthy,
            },
            one_third_buckets: OneThirdBuckets {
                investable_total_usd: investable_total.round_dp(2),
                equity_and_funds_usd: equity_and_funds_usd.round_dp(2),
                real_assets_usd: real_assets_usd.round_dp(2),
                opportunity_fund_usd: opportunity_fund_usd.round_dp(2),
                equity_and_funds_ratio: eq_ratio,
                real_assets_ratio: real_ratio,
                opportunity_fund_ratio: opp_ratio,
            },
        })
    }

    /// Helper to compute USD cash settlement for a TRY fill using `Currency::Try`.
    pub fn convert_try_to_usd(
        amount_try: Decimal,
        usd_try_rate: Decimal,
    ) -> Result<Decimal, LedgerError> {
        let m = Money::new(amount_try, Currency::Try).to_usd(usd_try_rate)?;
        Ok(m.amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use std::str::FromStr;

    fn dec(s: &str) -> Decimal {
        match Decimal::from_str(s) {
            Ok(d) => d,
            Err(_) => Decimal::ZERO,
        }
    }

    fn mk_date(y: i32, m: u32, d: u32) -> NaiveDate {
        match NaiveDate::from_ymd_opt(y, m, d) {
            Some(dt) => dt,
            None => NaiveDate::MIN,
        }
    }

    #[test]
    fn real_usd_inflation_cost_and_zero_cost_threshold() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        let sym = Symbol::new("EREGL")?;
        let t0 = mk_date(2024, 1, 1);
        let t1 = mk_date(2026, 1, 1); // 731 days (~2.00274 yrs)
        let dt0 = Utc
            .with_ymd_and_hms(2024, 1, 1, 10, 0, 0)
            .single()
            .ok_or("bad dt")?;
        let dt1 = Utc
            .with_ymd_and_hms(2026, 1, 1, 10, 0, 0)
            .single()
            .ok_or("bad dt")?;

        ledger.append_cash(CashLedgerEntry {
            entry_id: "c-dep-1".to_owned(),
            occurred_at: dt0,
            bucket: CashBucket::BrokerCash,
            entry_type: CashEntryType::Deposit,
            amount: Money::usd(dec("5000")),
            usd_try_rate: dec("30"),
            amount_usd: dec("5000"),
            related_fill_id: None,
            note: "Initial deposit".to_owned(),
        })?;

        // Buy 1000 shares @ $1.00 = $1000 nominal (no fee for clean check)
        ledger.record_fill_with_settlement(
            Fill {
                fill_id: "f-buy-1".to_owned(),
                trade_date: t0,
                executed_at: dt0,
                symbol: sym.clone(),
                asset_class: AssetClass::BistEquity,
                side: Side::Buy,
                quantity: Quantity::new_positive(dec("1000"))?,
                unit_price: Money::usd(dec("1.00")),
                usd_try_rate: dec("30"),
                unit_cost_usd: dec("1.00"),
                fee_usd: Decimal::ZERO,
                tax_usd: Decimal::ZERO,
                target_exit_mult: Some(dec("3.0")),
                proposal_id: None,
                note: "Buy lot 1".to_owned(),
            },
            CashBucket::BrokerCash,
            "c-fill-1".to_owned(),
        )?;

        // Sell 360 shares @ $3.00 = $1080 net proceeds (> ~$1060.99 real cost!)
        ledger.record_fill_with_settlement(
            Fill {
                fill_id: "f-sell-1".to_owned(),
                trade_date: t1,
                executed_at: dt1,
                symbol: sym.clone(),
                asset_class: AssetClass::BistEquity,
                side: Side::Sell,
                quantity: Quantity::new_positive(dec("360"))?,
                unit_price: Money::usd(dec("3.00")),
                usd_try_rate: dec("44"),
                unit_cost_usd: dec("3.00"),
                fee_usd: Decimal::ZERO,
                tax_usd: Decimal::ZERO,
                target_exit_mult: None,
                proposal_id: None,
                note: "Staged sell".to_owned(),
            },
            CashBucket::BrokerCash,
            "c-fill-2".to_owned(),
        )?;

        // Reconciliation: 5000 - 1000 + 1080 = 5080 (0 diff)
        let buckets = ledger.reconcile_cash()?;
        assert_eq!(
            buckets.get(&CashBucket::BrokerCash).copied(),
            Some(dec("5080"))
        );

        let mut prices = BTreeMap::new();
        prices.insert(sym.clone(), dec("3.00"));
        let positions = ledger.derive_positions(t1, &prices, dec("0.03"))?;
        assert_eq!(positions.len(), 1);
        let p = &positions[0];
        assert_eq!(p.quantity.value(), dec("640"));
        assert!(
            p.is_zero_cost,
            "proceeds $1080 must cover ~$1060.99 real cost"
        );
        assert_eq!(p.remaining_capital_at_risk_usd, Decimal::ZERO);
        Ok(())
    }

    #[test]
    fn ledger_replay_determinism_and_300x_summary() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        let t0 = mk_date(2026, 1, 1);
        let dt0 = Utc
            .with_ymd_and_hms(2026, 1, 1, 9, 0, 0)
            .single()
            .ok_or("bad dt")?;

        for (id, bucket, amt) in [
            ("c1", CashBucket::EmergencyShort, dec("2500")),
            ("c2", CashBucket::EmergencyLong, dec("6000")),
            ("c3", CashBucket::OpportunityFund, dec("30000")),
            ("c4", CashBucket::BrokerCash, dec("30000")),
        ] {
            ledger.append_cash(CashLedgerEntry {
                entry_id: id.to_owned(),
                occurred_at: dt0,
                bucket,
                entry_type: CashEntryType::Deposit,
                amount: Money::usd(amt),
                usd_try_rate: dec("44.50"),
                amount_usd: amt,
                related_fill_id: None,
                note: String::new(),
            })?;
        }

        let gold = Symbol::new("XAU_GRAM")?;
        ledger.append_fill(Fill {
            fill_id: "f-gold".to_owned(),
            trade_date: t0,
            executed_at: dt0,
            symbol: gold.clone(),
            asset_class: AssetClass::Gold,
            side: Side::Buy,
            quantity: Quantity::new_positive(dec("300"))?,
            unit_price: Money::usd(dec("100")),
            usd_try_rate: dec("44.50"),
            unit_cost_usd: dec("100"),
            fee_usd: Decimal::ZERO,
            tax_usd: Decimal::ZERO,
            target_exit_mult: None,
            proposal_id: None,
            note: String::new(),
        })?;

        let mut prices = BTreeMap::new();
        prices.insert(gold, dec("100"));
        let params = SummaryParams {
            as_of: mk_date(2026, 12, 2),
            usd_try_rate: dec("44.50"),
            annual_usd_inflation_rate: dec("0.03"),
            monthly_expense_usd: dec("1500"),
            freedom_multiplier: 300,
            short_term_emergency_target_usd: dec("2500"),
            long_term_emergency_months_min: 3,
            long_term_emergency_months_max: 6,
        };

        let s1 = ledger.portfolio_summary(params, &prices)?;
        let s2 = ledger.portfolio_summary(params, &prices)?;
        assert_eq!(s1, s2);
        assert_eq!(s1.financial_freedom.target_net_worth_usd, dec("450000.00"));
        assert!(s1.emergency_fund.is_healthy);
        assert_eq!(s1.one_third_buckets.opportunity_fund_ratio, dec("0.3333"));
        Ok(())
    }
}
