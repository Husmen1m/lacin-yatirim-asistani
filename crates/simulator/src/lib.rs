#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use chrono::{NaiveDate, TimeZone, Utc};
use domain::{
    compound_inflation_factor, AssetClass, CashBucket, CashEntryType, CashLedgerEntry, Fill,
    FixedClock, Money, Quantity, Side, Symbol,
};
use engine::{evaluate_hunter_gatherer_buy, evaluate_staged_sell_and_transfer, HunterBuyInput};
use ledger::Ledger;
use rules::RuleCatalog;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors returned by the long-term USD backtest simulator.
#[derive(Debug, Error)]
pub enum SimulatorError {
    #[error("domain error: {0}")]
    Domain(#[from] domain::DomainError),
    #[error("rules error: {0}")]
    Rules(#[from] rules::RulesError),
    #[error("ledger error: {0}")]
    Ledger(#[from] ledger::LedgerError),
    #[error("engine error: {0}")]
    Engine(#[from] engine::EngineError),
    #[error("historical series must contain at least 2 points")]
    SeriesTooShort,
    #[error("initial capital USD must be strictly positive, got {0}")]
    InvalidInitialCapital(Decimal),
    #[error("invalid date/time conversion for {0}")]
    InvalidTimestamp(NaiveDate),
    #[error("decimal arithmetic overflow")]
    ArithmeticOverflow,
}

/// One periodic point in a multi-year USD market series.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketPoint {
    pub date: NaiveDate,
    pub equity_usd: Decimal,
    pub xau_usd: Decimal,
    pub xag_usd: Decimal,
    pub usd_try_rate: Decimal,
}

/// Configuration for long-term USD backtest (including commission, BSMV, parity spread, and 3% USD inflation).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BacktestConfig {
    pub symbol: Symbol,
    pub initial_equity_capital_usd: Decimal,
    pub initial_gold_grams: Decimal,
    pub target_buy_usd: Decimal,
    pub base_monthly_qty: Quantity,
    pub commission_rate: Decimal,         // e.g. 0.002 (0.2%)
    pub bsmv_rate_on_commission: Decimal, // e.g. 0.05 (5% of commission)
    pub parity_spread_rate: Decimal,      // e.g. 0.003 (0.3% direct bank parity spread)
    pub annual_usd_inflation_rate: Decimal,
}

/// Single strategy backtest metrics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyMetrics {
    pub strategy_name: String,
    pub initial_total_usd: Decimal,
    pub inflation_adjusted_initial_usd: Decimal,
    pub final_nominal_usd: Decimal,
    pub nominal_return_ratio: Decimal,
    pub real_return_ratio: Decimal,
    pub max_drawdown_ratio: Decimal,
    pub total_fees_and_bsmv_usd: Decimal,
    pub zero_cost_achieved: bool,
    pub staged_sells_executed: u32,
    pub final_gold_grams: Decimal,
    pub parity_conversions: u32,
}

/// Side-by-side comparison of Lump-Sum vs Laçin Yol A.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BacktestComparison {
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub points_count: usize,
    pub lump_sum: StrategyMetrics,
    pub lacin_yol_a: StrategyMetrics,
    pub real_outperformance_usd: Decimal,
}

fn date_to_utc(d: NaiveDate) -> Result<chrono::DateTime<Utc>, SimulatorError> {
    Utc.with_ymd_and_hms(d.year(), d.month(), d.day(), 12, 0, 0)
        .single()
        .ok_or(SimulatorError::InvalidTimestamp(d))
}

use chrono::Datelike;

fn compute_fee_and_bsmv(
    notional_usd: Decimal,
    commission_rate: Decimal,
    bsmv_rate: Decimal,
) -> Result<(Decimal, Decimal), SimulatorError> {
    let fee = (notional_usd
        .checked_mul(commission_rate)
        .ok_or(SimulatorError::ArithmeticOverflow)?)
    .round_dp(4);
    let bsmv = (fee
        .checked_mul(bsmv_rate)
        .ok_or(SimulatorError::ArithmeticOverflow)?)
    .round_dp(4);
    Ok((fee, bsmv))
}

fn update_drawdown(
    val: Decimal,
    peak: &mut Decimal,
    max_dd: &mut Decimal,
) -> Result<(), SimulatorError> {
    if val > *peak {
        *peak = val;
    }
    if *peak > Decimal::ZERO {
        let dd = (*peak - val)
            .checked_div(*peak)
            .ok_or(SimulatorError::ArithmeticOverflow)?;
        if dd > *max_dd {
            *max_dd = dd;
        }
    }
    Ok(())
}

/// Runs a deterministic multi-year USD backtest comparing:
/// 1) Lump-Sum (Tek Seferde Alım) + Hold Gold
/// 2) Laçin Yol A: Avcı-Toplayıcı graduated buys + 4-tranche staged sell & Zero Cost + XAU/XAG parity conversion
///
/// Includes commission, BSMV, bank parity spread, and annual 3% USD inflation.
pub fn run_backtest(
    series: &[MarketPoint],
    cfg: &BacktestConfig,
    catalog: &RuleCatalog,
) -> Result<BacktestComparison, SimulatorError> {
    if series.len() < 2 {
        return Err(SimulatorError::SeriesTooShort);
    }
    if cfg.initial_equity_capital_usd <= Decimal::ZERO {
        return Err(SimulatorError::InvalidInitialCapital(
            cfg.initial_equity_capital_usd,
        ));
    }
    if cfg.initial_gold_grams < Decimal::ZERO
        || cfg.commission_rate < Decimal::ZERO
        || cfg.bsmv_rate_on_commission < Decimal::ZERO
        || cfg.parity_spread_rate < Decimal::ZERO
        || cfg.parity_spread_rate >= Decimal::ONE
    {
        return Err(SimulatorError::InvalidInitialCapital(
            cfg.initial_equity_capital_usd,
        ));
    }

    let start_date = series[0].date;
    let end_date = series[series.len() - 1].date;
    let total_days = (end_date - start_date).num_days();
    let total_inf_factor = compound_inflation_factor(cfg.annual_usd_inflation_rate, total_days)?;

    let initial_gold_value_usd = cfg
        .initial_gold_grams
        .checked_mul(series[0].xau_usd)
        .ok_or(SimulatorError::ArithmeticOverflow)?;
    let initial_total_usd = cfg
        .initial_equity_capital_usd
        .checked_add(initial_gold_value_usd)
        .ok_or(SimulatorError::ArithmeticOverflow)?;
    let inflation_adjusted_initial_usd = (initial_total_usd
        .checked_mul(total_inf_factor)
        .ok_or(SimulatorError::ArithmeticOverflow)?)
    .round_dp(2);

    // -------------------------------------------------------------------------
    // Strategy A: Lump-Sum (Tek Seferde Alım) + Hold Gold passively
    // -------------------------------------------------------------------------
    let mut ls_ledger = Ledger::new();
    let dt0 = date_to_utc(start_date)?;
    ls_ledger.append_cash(CashLedgerEntry {
        entry_id: "ls-dep-0".to_owned(),
        occurred_at: dt0,
        bucket: CashBucket::BrokerCash,
        entry_type: CashEntryType::Deposit,
        amount: Money::usd(cfg.initial_equity_capital_usd),
        usd_try_rate: series[0].usd_try_rate,
        amount_usd: cfg.initial_equity_capital_usd,
        related_fill_id: None,
        note: "Lump sum initial cash".to_owned(),
    })?;

    let comm_bsmv = cfg
        .commission_rate
        .checked_mul(cfg.bsmv_rate_on_commission)
        .ok_or(SimulatorError::ArithmeticOverflow)?;
    let all_in_rate = Decimal::ONE
        .checked_add(cfg.commission_rate)
        .and_then(|v| v.checked_add(comm_bsmv))
        .ok_or(SimulatorError::ArithmeticOverflow)?;
    let unit_with_fee = series[0]
        .equity_usd
        .checked_mul(all_in_rate)
        .ok_or(SimulatorError::ArithmeticOverflow)?;
    let ls_qty_raw = cfg
        .initial_equity_capital_usd
        .checked_div(unit_with_fee)
        .ok_or(SimulatorError::ArithmeticOverflow)?
        .floor();
    let mut ls_total_fees = Decimal::ZERO;
    if ls_qty_raw > Decimal::ZERO {
        let notional = ls_qty_raw
            .checked_mul(series[0].equity_usd)
            .ok_or(SimulatorError::ArithmeticOverflow)?;
        let (fee, bsmv) =
            compute_fee_and_bsmv(notional, cfg.commission_rate, cfg.bsmv_rate_on_commission)?;
        ls_total_fees = ls_total_fees
            .checked_add(fee)
            .and_then(|v| v.checked_add(bsmv))
            .ok_or(SimulatorError::ArithmeticOverflow)?;
        ls_ledger.record_fill_with_settlement(
            Fill {
                fill_id: "ls-buy-0".to_owned(),
                trade_date: start_date,
                executed_at: dt0,
                symbol: cfg.symbol.clone(),
                asset_class: AssetClass::BistEquity,
                side: Side::Buy,
                quantity: Quantity::new_positive(ls_qty_raw)?,
                unit_price: Money::usd(series[0].equity_usd),
                usd_try_rate: series[0].usd_try_rate,
                unit_cost_usd: series[0].equity_usd,
                fee_usd: fee,
                tax_usd: bsmv,
                target_exit_mult: None,
                proposal_id: None,
                note: "Lump sum buy".to_owned(),
            },
            CashBucket::BrokerCash,
            "ls-cash-buy-0".to_owned(),
        )?;
    }

    let mut ls_peak = Decimal::ZERO;
    let mut ls_max_dd = Decimal::ZERO;
    let mut ls_final_usd = Decimal::ZERO;

    for pt in series {
        let cash_map = ls_ledger.reconcile_cash()?;
        let cash = cash_map
            .get(&CashBucket::BrokerCash)
            .copied()
            .unwrap_or(Decimal::ZERO);
        let equity_val = ls_qty_raw
            .checked_mul(pt.equity_usd)
            .ok_or(SimulatorError::ArithmeticOverflow)?;
        let gold_val = cfg
            .initial_gold_grams
            .checked_mul(pt.xau_usd)
            .ok_or(SimulatorError::ArithmeticOverflow)?;
        let total = cash
            .checked_add(equity_val)
            .and_then(|v| v.checked_add(gold_val))
            .ok_or(SimulatorError::ArithmeticOverflow)?;
        update_drawdown(total, &mut ls_peak, &mut ls_max_dd)?;
        ls_final_usd = total;
    }

    let ls_nom_ret = (ls_final_usd - initial_total_usd)
        .checked_div(initial_total_usd)
        .ok_or(SimulatorError::ArithmeticOverflow)?;
    let ls_real_ret = (ls_final_usd - inflation_adjusted_initial_usd)
        .checked_div(inflation_adjusted_initial_usd)
        .ok_or(SimulatorError::ArithmeticOverflow)?;

    let lump_sum = StrategyMetrics {
        strategy_name: "Tek Seferde Alım (Lump-Sum)".to_owned(),
        initial_total_usd: initial_total_usd.round_dp(2),
        inflation_adjusted_initial_usd,
        final_nominal_usd: ls_final_usd.round_dp(2),
        nominal_return_ratio: ls_nom_ret.round_dp(4),
        real_return_ratio: ls_real_ret.round_dp(4),
        max_drawdown_ratio: ls_max_dd.round_dp(4),
        total_fees_and_bsmv_usd: ls_total_fees.round_dp(2),
        zero_cost_achieved: false,
        staged_sells_executed: 0,
        final_gold_grams: cfg.initial_gold_grams.round_dp(4),
        parity_conversions: 0,
    };

    // -------------------------------------------------------------------------
    // Strategy B: Laçin Yol A (Avcı-Toplayıcı + Kademeli Satış & Sıfır Maliyet + XAU/XAG)
    // -------------------------------------------------------------------------
    let mut la_ledger = Ledger::new();
    la_ledger.append_cash(CashLedgerEntry {
        entry_id: "la-dep-0".to_owned(),
        occurred_at: dt0,
        bucket: CashBucket::OpportunityFund,
        entry_type: CashEntryType::Deposit,
        amount: Money::usd(cfg.initial_equity_capital_usd),
        usd_try_rate: series[0].usd_try_rate,
        amount_usd: cfg.initial_equity_capital_usd,
        related_fill_id: None,
        note: "Laçin Yol A opportunity cash".to_owned(),
    })?;

    let g2s_extreme = catalog.param_decimal("R-08-01", "gold_to_silver_extreme_ratio")?;
    let s2g_safe = catalog.param_decimal("R-08-01", "silver_to_gold_conservative_ratio")?;

    let mut gold_grams = cfg.initial_gold_grams;
    let mut silver_grams = Decimal::ZERO;
    let mut parity_conversions = 0_u32;

    let mut completed_tranches = 0_usize;
    let mut initial_peak_qty = Decimal::ZERO;
    let mut la_total_fees = Decimal::ZERO;
    let mut la_peak = Decimal::ZERO;
    let mut la_max_dd = Decimal::ZERO;
    let mut la_final_usd = Decimal::ZERO;
    let mut zero_cost_achieved = false;
    let mut fill_seq = 0_u64;

    for (idx, pt) in series.iter().enumerate() {
        let dt = date_to_utc(pt.date)?;
        let clock = FixedClock::new(dt);

        // 1) XAU/XAG direct bank parity conversion (R-08-01)
        let ratio = pt
            .xau_usd
            .checked_div(pt.xag_usd)
            .ok_or(SimulatorError::ArithmeticOverflow)?;
        if ratio >= g2s_extreme && gold_grams > Decimal::ZERO {
            let gross_silver = gold_grams * ratio;
            silver_grams += gross_silver * (Decimal::ONE - cfg.parity_spread_rate);
            gold_grams = Decimal::ZERO;
            parity_conversions += 1;
        } else if ratio <= s2g_safe && silver_grams > Decimal::ZERO {
            let gross_gold = silver_grams
                .checked_div(ratio)
                .ok_or(SimulatorError::ArithmeticOverflow)?;
            gold_grams += gross_gold * (Decimal::ONE - cfg.parity_spread_rate);
            silver_grams = Decimal::ZERO;
            parity_conversions += 1;
        }

        // 2) Derive current equity position
        let mut px_map = BTreeMap::new();
        px_map.insert(cfg.symbol.clone(), pt.equity_usd);
        let positions =
            la_ledger.derive_positions(pt.date, &px_map, cfg.annual_usd_inflation_rate)?;
        let maybe_pos = positions.iter().find(|p| p.symbol == cfg.symbol);

        // 3) Check staged sell first (R-06-01 / R-06-02)
        let mut sold_this_step = false;
        if let Some(pos) = maybe_pos {
            if pos.is_zero_cost {
                zero_cost_achieved = true;
            }
            if initial_peak_qty < pos.quantity.value() {
                initial_peak_qty = pos.quantity.value();
            }
            let eff_fee_rate = cfg.commission_rate * (Decimal::ONE + cfg.bsmv_rate_on_commission);
            let plan = evaluate_staged_sell_and_transfer(
                pos,
                Quantity::new(initial_peak_qty)?,
                completed_tranches,
                eff_fee_rate,
                &[],
                catalog,
                &clock,
                format!("sim-sell-{idx}"),
                format!("sim-xfer-{idx}"),
            )?;
            if let Some(p) = plan {
                let qty = p.simulation.sell_qty.value();
                if qty > Decimal::ZERO {
                    let notional = qty * pt.equity_usd;
                    let (fee, bsmv) = compute_fee_and_bsmv(
                        notional,
                        cfg.commission_rate,
                        cfg.bsmv_rate_on_commission,
                    )?;
                    la_total_fees += fee + bsmv;
                    fill_seq += 1;
                    la_ledger.record_fill_with_settlement(
                        Fill {
                            fill_id: format!("la-fill-{fill_seq}"),
                            trade_date: pt.date,
                            executed_at: dt,
                            symbol: cfg.symbol.clone(),
                            asset_class: AssetClass::BistEquity,
                            side: Side::Sell,
                            quantity: Quantity::new_positive(qty)?,
                            unit_price: Money::usd(pt.equity_usd),
                            usd_try_rate: pt.usd_try_rate,
                            unit_cost_usd: pt.equity_usd,
                            fee_usd: fee,
                            tax_usd: bsmv,
                            target_exit_mult: None,
                            proposal_id: Some(p.sell_proposal.proposal_id),
                            note: format!("Staged sell tranche {}", completed_tranches + 1),
                        },
                        CashBucket::OpportunityFund,
                        format!("la-cash-{fill_seq}"),
                    )?;
                    completed_tranches += 1;
                    if p.simulation.achieves_zero_cost {
                        zero_cost_achieved = true;
                    }
                    sold_this_step = true;
                }
            }
        }

        // 4) If not selling, check Avcı-Toplayıcı graduated buy (R-05-01)
        if !sold_this_step && completed_tranches == 0 {
            let cash_map = la_ledger.reconcile_cash()?;
            let avail_cash = cash_map
                .get(&CashBucket::OpportunityFund)
                .copied()
                .unwrap_or(Decimal::ZERO);
            let buy_res = evaluate_hunter_gatherer_buy(
                &HunterBuyInput {
                    symbol: cfg.symbol.clone(),
                    asset_class: AssetClass::BistEquity,
                    current_usd: pt.equity_usd,
                    target_buy_usd: cfg.target_buy_usd,
                    base_monthly_qty: cfg.base_monthly_qty,
                },
                catalog,
                &clock,
                format!("sim-buy-{idx}"),
            )?;
            if !buy_res.blocked_overpriced && !buy_res.suggested_qty.is_zero() {
                let max_affordable = avail_cash
                    .checked_div(pt.equity_usd * all_in_rate)
                    .ok_or(SimulatorError::ArithmeticOverflow)?
                    .floor();
                let exec_qty = buy_res.suggested_qty.value().min(max_affordable);
                if exec_qty > Decimal::ZERO {
                    let notional = exec_qty * pt.equity_usd;
                    let (fee, bsmv) = compute_fee_and_bsmv(
                        notional,
                        cfg.commission_rate,
                        cfg.bsmv_rate_on_commission,
                    )?;
                    la_total_fees += fee + bsmv;
                    fill_seq += 1;
                    la_ledger.record_fill_with_settlement(
                        Fill {
                            fill_id: format!("la-fill-{fill_seq}"),
                            trade_date: pt.date,
                            executed_at: dt,
                            symbol: cfg.symbol.clone(),
                            asset_class: AssetClass::BistEquity,
                            side: Side::Buy,
                            quantity: Quantity::new_positive(exec_qty)?,
                            unit_price: Money::usd(pt.equity_usd),
                            usd_try_rate: pt.usd_try_rate,
                            unit_cost_usd: pt.equity_usd,
                            fee_usd: fee,
                            tax_usd: bsmv,
                            target_exit_mult: Some(Decimal::from(3)),
                            proposal_id: buy_res.proposal.map(|p| p.proposal_id),
                            note: "Hunter-gatherer buy".to_owned(),
                        },
                        CashBucket::OpportunityFund,
                        format!("la-cash-{fill_seq}"),
                    )?;
                }
            }
        }

        // 5) Mark-to-market total value
        let cash_map = la_ledger.reconcile_cash()?;
        let cash = cash_map
            .get(&CashBucket::OpportunityFund)
            .copied()
            .unwrap_or(Decimal::ZERO);
        let post_positions =
            la_ledger.derive_positions(pt.date, &px_map, cfg.annual_usd_inflation_rate)?;
        let eq_val: Decimal = post_positions
            .iter()
            .filter_map(|p| p.market_value_usd)
            .sum();
        if post_positions.iter().any(|p| p.is_zero_cost) {
            zero_cost_achieved = true;
        }
        let metals_val = gold_grams
            .checked_mul(pt.xau_usd)
            .and_then(|g| {
                silver_grams
                    .checked_mul(pt.xag_usd)
                    .and_then(|s| g.checked_add(s))
            })
            .ok_or(SimulatorError::ArithmeticOverflow)?;
        let total = cash
            .checked_add(eq_val)
            .and_then(|v| v.checked_add(metals_val))
            .ok_or(SimulatorError::ArithmeticOverflow)?;
        update_drawdown(total, &mut la_peak, &mut la_max_dd)?;
        la_final_usd = total;
    }

    let la_nom_ret = (la_final_usd - initial_total_usd)
        .checked_div(initial_total_usd)
        .ok_or(SimulatorError::ArithmeticOverflow)?;
    let la_real_ret = (la_final_usd - inflation_adjusted_initial_usd)
        .checked_div(inflation_adjusted_initial_usd)
        .ok_or(SimulatorError::ArithmeticOverflow)?;

    let lacin_yol_a = StrategyMetrics {
        strategy_name: "Laçin Yatırım Asistanı (Avcı-Toplayıcı + Sıfır Maliyet + XAU/XAG)".to_owned(),
        initial_total_usd: initial_total_usd.round_dp(2),
        inflation_adjusted_initial_usd,
        final_nominal_usd: la_final_usd.round_dp(2),
        nominal_return_ratio: la_nom_ret.round_dp(4),
        real_return_ratio: la_real_ret.round_dp(4),
        max_drawdown_ratio: la_max_dd.round_dp(4),
        total_fees_and_bsmv_usd: la_total_fees.round_dp(2),
        zero_cost_achieved,
        staged_sells_executed: completed_tranches as u32,
        final_gold_grams: gold_grams.round_dp(4),
        parity_conversions,
    };

    let outperf = (la_final_usd - ls_final_usd).round_dp(2);

    Ok(BacktestComparison {
        start_date,
        end_date,
        points_count: series.len(),
        lump_sum,
        lacin_yol_a,
        real_outperformance_usd: outperf,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    const CANONICAL_YAML: &str = include_str!("../../../rules/lacin-rules-v1.yaml");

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
    fn simulator_is_deterministic_and_demonstrates_lacin_edge_on_cycle(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let cat = RuleCatalog::from_yaml_str(CANONICAL_YAML)?;
        // Realistic 4-year cycle: starts high ($1.20), drops to $0.60-$0.80 accumulation band,
        // rallies to $2.40-$3.60; XAU/XAG hits 102 then mean-reverts to 55.
        let raw = [
            (mk_date(2022, 1, 15), "1.20", "60.0", "0.75", "13.5"),
            (mk_date(2022, 6, 15), "0.95", "60.0", "0.68", "17.2"),
            (mk_date(2022, 12, 15), "0.75", "62.0", "0.60", "18.6"), // XAU/XAG = 103.33 -> Gold to Silver!
            (mk_date(2023, 6, 15), "0.65", "65.0", "0.72", "23.6"),
            (mk_date(2023, 12, 15), "0.80", "68.0", "0.80", "29.0"),
            (mk_date(2024, 6, 15), "1.05", "76.0", "0.95", "32.5"),
            (mk_date(2024, 12, 15), "1.80", "85.0", "1.15", "35.0"),
            (mk_date(2025, 6, 15), "2.50", "105.0", "1.80", "39.0"), // XAU/XAG = 58.33 -> Silver to Gold!
            (mk_date(2025, 10, 15), "3.10", "115.0", "2.10", "42.0"),
            (mk_date(2026, 2, 15), "3.60", "130.0", "2.35", "44.0"),
            (mk_date(2026, 6, 15), "2.10", "135.0", "2.40", "44.5"), // Post-rally pullback
        ];
        let series: Vec<MarketPoint> = raw
            .iter()
            .map(|(d, eq, au, ag, fx)| MarketPoint {
                date: *d,
                equity_usd: dec(eq),
                xau_usd: dec(au),
                xag_usd: dec(ag),
                usd_try_rate: dec(fx),
            })
            .collect();

        let cfg = BacktestConfig {
            symbol: Symbol::new("EREGL")?,
            initial_equity_capital_usd: dec("10000"),
            initial_gold_grams: dec("100"),
            target_buy_usd: dec("1.00"),
            base_monthly_qty: Quantity::new_positive(dec("1500"))?,
            commission_rate: dec("0.002"),
            bsmv_rate_on_commission: dec("0.05"),
            parity_spread_rate: dec("0.003"),
            annual_usd_inflation_rate: dec("0.03"),
        };

        let r1 = run_backtest(&series, &cfg, &cat)?;
        let r2 = run_backtest(&series, &cfg, &cat)?;
        assert_eq!(r1, r2, "simulator must be 100% deterministic");

        assert!(r1.lacin_yol_a.parity_conversions >= 2);
        assert!(
            r1.lacin_yol_a.final_gold_grams > cfg.initial_gold_grams,
            "XAU/XAG parity must grow gold grams from 100g to ~176g"
        );
        assert!(r1.lacin_yol_a.staged_sells_executed >= 2);
        assert!(r1.lacin_yol_a.zero_cost_achieved);
        assert!(
            r1.real_outperformance_usd > Decimal::ZERO,
            "Laçin Yol A should outperform lump-sum across full cycle"
        );
        assert!(
            r1.lacin_yol_a.max_drawdown_ratio < r1.lump_sum.max_drawdown_ratio,
            "Graduated accumulation + staged sell should reduce max drawdown"
        );
        Ok(())
    }
}
