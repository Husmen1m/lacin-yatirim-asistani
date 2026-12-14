#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::str::FromStr;

use chrono::{NaiveDate, TimeZone, Utc};
use domain::{AssetClass, CashBucket, Fill, Money, Quantity, Side, Symbol};
use ledger::Ledger;
use rust_decimal::Decimal;
use serde::Serialize;

#[derive(Serialize)]
struct CaseResult {
    name: String,
    as_of: String,
    annual_inflation: String,
    remaining_qty: String,
    nominal_cost_usd: String,
    real_cost_usd: String,
    total_invested_real_usd: String,
    cumulative_sell_proceeds_usd: String,
    is_zero_cost: bool,
    remaining_capital_at_risk_usd: String,
    real_multiple: Option<String>,
}

fn d(s: &str) -> Result<Decimal, Box<dyn std::error::Error>> {
    Ok(Decimal::from_str(s)?)
}

fn dt(
    y: i32,
    m: u32,
    day: u32,
) -> Result<(NaiveDate, chrono::DateTime<Utc>), Box<dyn std::error::Error>> {
    let nd = NaiveDate::from_ymd_opt(y, m, day).ok_or("invalid date")?;
    let utc = Utc
        .with_ymd_and_hms(y, m, day, 12, 0, 0)
        .single()
        .ok_or("invalid utc")?;
    Ok((nd, utc))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut results = Vec::new();

    // Case 1: Single lot held 3 years (1095 days exact), 3% USD inflation, partial sell reaching Zero Cost
    {
        let mut ledger = Ledger::new();
        let sym = Symbol::new("EREGL")?;
        let (t0, utc0) = dt(2023, 1, 1)?;
        let (t1, utc1) = dt(2026, 1, 1)?; // 1096 days (2024 leap year)
        ledger.append_fill(Fill {
            fill_id: "c1-b1".to_owned(),
            trade_date: t0,
            executed_at: utc0,
            symbol: sym.clone(),
            asset_class: AssetClass::BistEquity,
            side: Side::Buy,
            quantity: Quantity::new_positive(d("1000")?)?,
            unit_price: Money::usd(d("1.00")?),
            usd_try_rate: d("18.70")?,
            unit_cost_usd: d("1.00")?,
            fee_usd: d("2.00")?,
            tax_usd: d("0.10")?,
            target_exit_mult: Some(d("3.0")?),
            proposal_id: None,
            note: String::new(),
        })?;
        ledger.append_fill(Fill {
            fill_id: "c1-s1".to_owned(),
            trade_date: t1,
            executed_at: utc1,
            symbol: sym.clone(),
            asset_class: AssetClass::BistEquity,
            side: Side::Sell,
            quantity: Quantity::new_positive(d("370")?)?,
            unit_price: Money::usd(d("3.00")?),
            usd_try_rate: d("44.00")?,
            unit_cost_usd: d("3.00")?,
            fee_usd: d("2.22")?,
            tax_usd: d("0.11")?,
            target_exit_mult: None,
            proposal_id: None,
            note: String::new(),
        })?;
        let mut prices = BTreeMap::new();
        prices.insert(sym, d("3.00")?);
        let pos = &ledger.derive_positions(t1, &prices, d("0.03")?)?[0];
        results.push(CaseResult {
            name: "single_lot_3yr_zero_cost_achieved".to_owned(),
            as_of: t1.to_string(),
            annual_inflation: "0.03".to_owned(),
            remaining_qty: pos.quantity.value().to_string(),
            nominal_cost_usd: pos.nominal_cost_usd.to_string(),
            real_cost_usd: pos.real_cost_usd.to_string(),
            total_invested_real_usd: pos.total_invested_real_usd.to_string(),
            cumulative_sell_proceeds_usd: pos.cumulative_sell_proceeds_usd.to_string(),
            is_zero_cost: pos.is_zero_cost,
            remaining_capital_at_risk_usd: pos.remaining_capital_at_risk_usd.to_string(),
            real_multiple: pos.real_multiple.map(|v| v.to_string()),
        });
    }

    // Case 2: Multi-lot FIFO (2 buy dates, partial sell NOT yet Zero Cost)
    {
        let mut ledger = Ledger::new();
        let sym = Symbol::new("AKSEN")?;
        let (t0, utc0) = dt(2022, 6, 15)?;
        let (t1, utc1) = dt(2024, 3, 10)?;
        let (t2, utc2) = dt(2026, 12, 2)?;
        ledger.record_fill_with_settlement(
            Fill {
                fill_id: "c2-b1".to_owned(),
                trade_date: t0,
                executed_at: utc0,
                symbol: sym.clone(),
                asset_class: AssetClass::BistEquity,
                side: Side::Buy,
                quantity: Quantity::new_positive(d("500")?)?,
                unit_price: Money::usd(d("1.50")?),
                usd_try_rate: d("17.20")?,
                unit_cost_usd: d("1.50")?,
                fee_usd: d("1.50")?,
                tax_usd: d("0.08")?,
                target_exit_mult: Some(d("3.0")?),
                proposal_id: None,
                note: String::new(),
            },
            CashBucket::BrokerCash,
            "c2-cb1".to_owned(),
        )?;
        ledger.record_fill_with_settlement(
            Fill {
                fill_id: "c2-b2".to_owned(),
                trade_date: t1,
                executed_at: utc1,
                symbol: sym.clone(),
                asset_class: AssetClass::BistEquity,
                side: Side::Buy,
                quantity: Quantity::new_positive(d("600")?)?,
                unit_price: Money::usd(d("1.20")?),
                usd_try_rate: d("32.00")?,
                unit_cost_usd: d("1.20")?,
                fee_usd: d("1.44")?,
                tax_usd: d("0.07")?,
                target_exit_mult: Some(d("3.0")?),
                proposal_id: None,
                note: String::new(),
            },
            CashBucket::BrokerCash,
            "c2-cb2".to_owned(),
        )?;
        // Sell 300 shares @ $3.20 (FIFO consumes 300 of first lot, leaves 200 of lot 1 + 600 of lot 2)
        ledger.record_fill_with_settlement(
            Fill {
                fill_id: "c2-s1".to_owned(),
                trade_date: t2,
                executed_at: utc2,
                symbol: sym.clone(),
                asset_class: AssetClass::BistEquity,
                side: Side::Sell,
                quantity: Quantity::new_positive(d("300")?)?,
                unit_price: Money::usd(d("3.20")?),
                usd_try_rate: d("44.50")?,
                unit_cost_usd: d("3.20")?,
                fee_usd: d("1.92")?,
                tax_usd: d("0.10")?,
                target_exit_mult: None,
                proposal_id: None,
                note: String::new(),
            },
            CashBucket::BrokerCash,
            "c2-cs1".to_owned(),
        )?;
        let _ = ledger.reconcile_cash()?;
        let mut prices = BTreeMap::new();
        prices.insert(sym, d("3.20")?);
        let pos = &ledger.derive_positions(t2, &prices, d("0.03")?)?[0];
        results.push(CaseResult {
            name: "multi_lot_fifo_partial_sell_not_yet_zero_cost".to_owned(),
            as_of: t2.to_string(),
            annual_inflation: "0.03".to_owned(),
            remaining_qty: pos.quantity.value().to_string(),
            nominal_cost_usd: pos.nominal_cost_usd.to_string(),
            real_cost_usd: pos.real_cost_usd.to_string(),
            total_invested_real_usd: pos.total_invested_real_usd.to_string(),
            cumulative_sell_proceeds_usd: pos.cumulative_sell_proceeds_usd.to_string(),
            is_zero_cost: pos.is_zero_cost,
            remaining_capital_at_risk_usd: pos.remaining_capital_at_risk_usd.to_string(),
            real_multiple: pos.real_multiple.map(|v| v.to_string()),
        });
    }

    println!("{}", serde_json::to_string_pretty(&results)?);
    Ok(())
}
