#![forbid(unsafe_code)]

use domain::{
    AssetClass, AuditEvent, MarketClock, OrderProposal, Position, ProposalKind, ProposalStatus,
    PsychologyCheck, Quantity, Symbol,
};
use ledger::PortfolioSummary;
use rules::{RuleCatalog, RulesError};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// Deterministic decision engine and audit-chain errors.
#[derive(Debug, Error)]
pub enum EngineError {
    #[error("domain error: {0}")]
    Domain(#[from] domain::DomainError),
    #[error("rules error: {0}")]
    Rules(#[from] RulesError),
    #[error("invalid positive input for `{field}`: {value}")]
    NonPositiveInput { field: &'static str, value: Decimal },
    #[error("fund list cannot be empty")]
    EmptyFundList,
    #[error("audit chain sequence error at seq {actual}, expected {expected}")]
    AuditSequenceMismatch { expected: u64, actual: u64 },
    #[error("audit chain link broken at seq {seq}: expected prev_hash {expected}, got {actual}")]
    AuditPrevHashMismatch {
        seq: u64,
        expected: String,
        actual: String,
    },
    #[error("audit chain hash tamper detected at seq {seq}: expected {expected}, got {actual}")]
    AuditHashMismatch {
        seq: u64,
        expected: String,
        actual: String,
    },
    #[error("decimal arithmetic overflow")]
    ArithmeticOverflow,
}

/// Input for Avcı-Toplayıcı graduated buy sizing (`R-05-01`).
#[derive(Debug, Clone)]
pub struct HunterBuyInput {
    pub symbol: Symbol,
    pub asset_class: AssetClass,
    pub current_usd: Decimal,
    pub target_buy_usd: Decimal,
    pub base_monthly_qty: Quantity,
}

/// Result of Avcı-Toplayıcı graduated buy evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HunterBuyResult {
    pub deviation_ratio: Decimal,
    pub lot_multiplier: Decimal,
    pub suggested_qty: Quantity,
    pub blocked_overpriced: bool,
    pub proposal: Option<OrderProposal>,
}

/// Evaluates Avcı-Toplayıcı graduated buy sizing (`R-05-01`).
/// Below target USD band -> larger lot; above target USD band -> smaller lot;
/// above hard stop (`+30%`) -> blocked (`0` lots, avoids buying hyped peaks).
pub fn evaluate_hunter_gatherer_buy(
    input: &HunterBuyInput,
    catalog: &RuleCatalog,
    clock: &dyn MarketClock,
    proposal_id: String,
) -> Result<HunterBuyResult, EngineError> {
    if input.current_usd <= Decimal::ZERO {
        return Err(EngineError::NonPositiveInput {
            field: "current_usd",
            value: input.current_usd,
        });
    }
    if input.target_buy_usd <= Decimal::ZERO {
        return Err(EngineError::NonPositiveInput {
            field: "target_buy_usd",
            value: input.target_buy_usd,
        });
    }

    let deadband = catalog.param_decimal("R-05-01", "deadband_tolerance_pct")?;
    let up1 = catalog.param_decimal("R-05-01", "upper_band_step_1_pct")?;
    let up1_mult = catalog.param_decimal("R-05-01", "upper_band_step_1_lot_mult")?;
    let up2 = catalog.param_decimal("R-05-01", "upper_band_step_2_pct")?;
    let up2_mult = catalog.param_decimal("R-05-01", "upper_band_step_2_lot_mult")?;
    let hard_stop = catalog.param_decimal("R-05-01", "upper_band_hard_stop_pct")?;
    let low1 = catalog.param_decimal("R-05-01", "lower_band_step_1_pct")?;
    let low1_mult = catalog.param_decimal("R-05-01", "lower_band_step_1_lot_mult")?;
    let low2 = catalog.param_decimal("R-05-01", "lower_band_step_2_pct")?;
    let low2_mult = catalog.param_decimal("R-05-01", "lower_band_step_2_lot_mult")?;
    let low3 = catalog.param_decimal("R-05-01", "lower_band_step_3_pct")?;
    let low3_mult = catalog.param_decimal("R-05-01", "lower_band_step_3_lot_mult")?;

    let deviation = (input.current_usd - input.target_buy_usd)
        .checked_div(input.target_buy_usd)
        .ok_or(EngineError::ArithmeticOverflow)?;

    let (mult, blocked) = if deviation > hard_stop {
        (Decimal::ZERO, true)
    } else if deviation > up2 {
        (Decimal::new(50, 2), false)
    } else if deviation > up1 {
        (up2_mult, false)
    } else if deviation > deadband {
        (up1_mult, false)
    } else if deviation >= -deadband {
        (Decimal::ONE, false)
    } else if deviation > low1 {
        (Decimal::new(110, 2), false)
    } else if deviation > low2 {
        (low1_mult, false)
    } else if deviation > low3 {
        (low2_mult, false)
    } else {
        (low3_mult, false)
    };

    let raw_qty = input
        .base_monthly_qty
        .value()
        .checked_mul(mult)
        .ok_or(EngineError::ArithmeticOverflow)?
        .round_dp(0);
    let suggested_qty = Quantity::new(raw_qty)?;

    if blocked || suggested_qty.is_zero() {
        return Ok(HunterBuyResult {
            deviation_ratio: deviation.round_dp(4),
            lot_multiplier: mult,
            suggested_qty: Quantity::zero(),
            blocked_overpriced: blocked,
            proposal: None,
        });
    }

    let est_usd = suggested_qty
        .value()
        .checked_mul(input.current_usd)
        .ok_or(EngineError::ArithmeticOverflow)?
        .round_dp(2);

    let mut evidence = catalog.evidence_refs("R-05-01")?;
    evidence.extend(catalog.evidence_refs("R-05-03")?);

    let proposal = OrderProposal {
        proposal_id,
        created_at: clock.now_utc(),
        status: ProposalStatus::Pending,
        kind: ProposalKind::HunterBuy,
        symbol: input.symbol.clone(),
        asset_class: input.asset_class,
        suggested_qty: Some(suggested_qty),
        suggested_amount_usd: Some(est_usd),
        triggered_rule_ids: vec!["R-05-01".to_owned(), "R-05-03".to_owned()],
        evidence,
        psychology_checks: vec![
            PsychologyCheck {
                question: "Bu varlık 5 yıllık dolar bazlı grafikte yükseliş–düşüş–yatay döngüsünü tamamladı mı?"
                    .to_owned(),
                acknowledged: false,
            },
            PsychologyCheck {
                question: "Fiyat %30–%50 daha düşerse panik yapmadan kademeli toplamaya devam edebilir miyim?"
                    .to_owned(),
                acknowledged: false,
            },
            PsychologyCheck {
                question: "Bu alım FOMO veya tüyo ile değil, önceden belirlenmiş hedef USD bandıma göre mi?"
                    .to_owned(),
                acknowledged: false,
            },
        ],
        rationale: format!(
            "Avcı-Toplayıcı kademeli alış: {} güncel ${} (hedef ${}, sapma {}%), çarpan {}x -> {} adet (~${}).",
            input.symbol,
            input.current_usd.round_dp(4),
            input.target_buy_usd.round_dp(4),
            (deviation * Decimal::from(100)).round_dp(2),
            mult,
            suggested_qty.value(),
            est_usd
        ),
    };

    Ok(HunterBuyResult {
        deviation_ratio: deviation.round_dp(4),
        lot_multiplier: mult,
        suggested_qty,
        blocked_overpriced: false,
        proposal: Some(proposal),
    })
}

/// Candidate target asset for "Sepetten Sepete" capital rotation (`R-06-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchlistDiscountCandidate {
    pub symbol: Symbol,
    pub asset_class: AssetClass,
    pub current_usd: Decimal,
    pub target_buy_usd: Decimal,
}

/// Post-sale Zero-Cost simulation summary (`R-06-01`, `R-06-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZeroCostSimulation {
    pub tranche_index: usize,
    pub tranche_ratio: Decimal,
    pub sell_qty: Quantity,
    pub remaining_qty_after_sell: Quantity,
    pub estimated_net_proceeds_usd: Decimal,
    pub cumulative_proceeds_after_usd: Decimal,
    pub total_invested_real_usd: Decimal,
    pub achieves_zero_cost: bool,
    pub remaining_capital_at_risk_after_usd: Decimal,
}

/// Output of staged sell + Zero-Cost + Sepetten Sepete evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedSellPlan {
    pub simulation: ZeroCostSimulation,
    pub sell_proposal: OrderProposal,
    pub transfer_proposal: Option<OrderProposal>,
}

/// Evaluates 4-tranche staged sell (`%10 / %15 / %20 / %25`), simulates Zero Cost
/// on a real 3%-inflation-adjusted USD basis, and proposes "Sepetten Sepete" rotation
/// into the deepest-discounted candidate in the watchlist (`R-06-01..03`).
#[allow(clippy::too_many_arguments)]
pub fn evaluate_staged_sell_and_transfer(
    position: &Position,
    initial_accumulated_qty: Quantity,
    completed_tranches: usize,
    estimated_fee_rate: Decimal,
    watchlist: &[WatchlistDiscountCandidate],
    catalog: &RuleCatalog,
    clock: &dyn MarketClock,
    sell_proposal_id: String,
    transfer_proposal_id: String,
) -> Result<Option<StagedSellPlan>, EngineError> {
    let tranches = catalog.param_decimal_list("R-06-01", "tranche_ratios_of_initial_qty")?;
    let min_mult = catalog.param_decimal("R-06-01", "min_real_usd_multiple_trigger")?;

    if completed_tranches >= tranches.len() || position.quantity.is_zero() {
        return Ok(None);
    }
    let Some(real_mult) = position.real_multiple else {
        return Ok(None);
    };
    let Some(px_usd) = position.market_price_usd else {
        return Ok(None);
    };
    if real_mult < min_mult {
        return Ok(None);
    }

    let tranche_ratio = tranches[completed_tranches];
    let target_sell = initial_accumulated_qty
        .value()
        .checked_mul(tranche_ratio)
        .ok_or(EngineError::ArithmeticOverflow)?
        .round_dp(0)
        .min(position.quantity.value());

    let sell_qty = Quantity::new(target_sell)?;
    if sell_qty.is_zero() {
        return Ok(None);
    }

    let gross_proceeds = sell_qty
        .value()
        .checked_mul(px_usd)
        .ok_or(EngineError::ArithmeticOverflow)?;
    let net_factor = Decimal::ONE - estimated_fee_rate;
    let net_proceeds = gross_proceeds
        .checked_mul(net_factor)
        .ok_or(EngineError::ArithmeticOverflow)?
        .round_dp(2);

    let cum_after = position
        .cumulative_sell_proceeds_usd
        .checked_add(net_proceeds)
        .ok_or(EngineError::ArithmeticOverflow)?;
    let achieves_zero_cost = cum_after >= position.total_invested_real_usd;
    let remaining_risk = (position.total_invested_real_usd - cum_after).max(Decimal::ZERO);
    let remaining_qty = Quantity::new(position.quantity.value() - sell_qty.value())?;

    let simulation = ZeroCostSimulation {
        tranche_index: completed_tranches + 1,
        tranche_ratio,
        sell_qty,
        remaining_qty_after_sell: remaining_qty,
        estimated_net_proceeds_usd: net_proceeds,
        cumulative_proceeds_after_usd: cum_after.round_dp(2),
        total_invested_real_usd: position.total_invested_real_usd.round_dp(2),
        achieves_zero_cost,
        remaining_capital_at_risk_after_usd: remaining_risk.round_dp(2),
    };

    let mut sell_ev = catalog.evidence_refs("R-06-01")?;
    sell_ev.extend(catalog.evidence_refs("R-06-02")?);

    let sell_proposal = OrderProposal {
        proposal_id: sell_proposal_id,
        created_at: clock.now_utc(),
        status: ProposalStatus::Pending,
        kind: ProposalKind::StagedSell,
        symbol: position.symbol.clone(),
        asset_class: position.asset_class,
        suggested_qty: Some(sell_qty),
        suggested_amount_usd: Some(net_proceeds),
        triggered_rule_ids: vec!["R-06-01".to_owned(), "R-06-02".to_owned()],
        evidence: sell_ev,
        psychology_checks: vec![
            PsychologyCheck {
                question: "4 kademeli (%10/%15/%20/%25) planıma sadık kalıp %30 sıfır maliyet payını koruyor muyum?"
                    .to_owned(),
                acknowledged: false,
            },
            PsychologyCheck {
                question: "Satış gelirini tüketim harcamasına kaçırmadan portföy içinde değerlendirecek miyim?"
                    .to_owned(),
                acknowledged: false,
            },
        ],
        rationale: format!(
            "Kademeli Satış #{}: {} reel USD çarpanı {}x (>= {}x). {} adet ({}%) satış -> ~${} net tahsilat. Sıfır maliyet: {}.",
            completed_tranches + 1,
            position.symbol,
            real_mult,
            min_mult,
            sell_qty.value(),
            (tranche_ratio * Decimal::from(100)).round_dp(0),
            net_proceeds,
            if achieves_zero_cost { "ULAŞILDI" } else { "henüz ulaşılmadı" }
        ),
    };

    // Sepetten Sepete: find the most discounted non-same-symbol candidate below target_buy_usd.
    let mut best_candidate: Option<(&WatchlistDiscountCandidate, Decimal)> = None;
    for cand in watchlist {
        if cand.symbol == position.symbol || cand.target_buy_usd <= Decimal::ZERO {
            continue;
        }
        let discount = (cand.target_buy_usd - cand.current_usd)
            .checked_div(cand.target_buy_usd)
            .ok_or(EngineError::ArithmeticOverflow)?;
        if discount > Decimal::ZERO {
            match best_candidate {
                Some((_, best_disc)) if discount <= best_disc => {}
                _ => best_candidate = Some((cand, discount)),
            }
        }
    }

    let transfer_proposal = if let Some((target, discount)) = best_candidate {
        let est_qty = if target.current_usd > Decimal::ZERO {
            Some(Quantity::new(
                net_proceeds
                    .checked_div(target.current_usd)
                    .ok_or(EngineError::ArithmeticOverflow)?
                    .round_dp(0),
            )?)
        } else {
            None
        };
        Some(OrderProposal {
            proposal_id: transfer_proposal_id,
            created_at: clock.now_utc(),
            status: ProposalStatus::Pending,
            kind: ProposalKind::BasketTransfer,
            symbol: target.symbol.clone(),
            asset_class: target.asset_class,
            suggested_qty: est_qty,
            suggested_amount_usd: Some(net_proceeds),
            triggered_rule_ids: vec!["R-06-03".to_owned()],
            evidence: catalog.evidence_refs("R-06-03")?,
            psychology_checks: vec![PsychologyCheck {
                question: "Olmuş meyveden gelen nakdi gerçekten en iskontolu/olmamış tohuma mı aktarıyorum?"
                    .to_owned(),
                acknowledged: false,
            }],
            rationale: format!(
                "Sepetten Sepete transfer önerisi: {} satışından gelen ${} tutar, hedef USD bandına göre %{} iskontolu {} varlığına aktarılabilir.",
                position.symbol,
                net_proceeds,
                (discount * Decimal::from(100)).round_dp(2),
                target.symbol
            ),
        })
    } else {
        None
    };

    Ok(Some(StagedSellPlan {
        simulation,
        sell_proposal,
        transfer_proposal,
    }))
}

/// Evaluates `XAU/XAG` (`R-08-01`) and `XPT/XAU` (`R-08-02`) parity alarms.
pub fn evaluate_metal_parities(
    xau_usd: Decimal,
    xag_usd: Decimal,
    xpt_usd: Decimal,
    catalog: &RuleCatalog,
    clock: &dyn MarketClock,
    id_prefix: &str,
) -> Result<Vec<OrderProposal>, EngineError> {
    if xau_usd <= Decimal::ZERO || xag_usd <= Decimal::ZERO || xpt_usd <= Decimal::ZERO {
        return Err(EngineError::NonPositiveInput {
            field: "metal_price_usd",
            value: xau_usd.min(xag_usd).min(xpt_usd),
        });
    }

    let xau_xag = xau_usd
        .checked_div(xag_usd)
        .ok_or(EngineError::ArithmeticOverflow)?
        .round_dp(4);
    let xpt_xau = xpt_usd
        .checked_div(xau_usd)
        .ok_or(EngineError::ArithmeticOverflow)?
        .round_dp(4);

    let g2s_alert = catalog.param_decimal("R-08-01", "gold_to_silver_alert_ratio")?;
    let g2s_extreme = catalog.param_decimal("R-08-01", "gold_to_silver_extreme_ratio")?;
    let s2g_safe = catalog.param_decimal("R-08-01", "silver_to_gold_conservative_ratio")?;
    let s2g_agg = catalog.param_decimal("R-08-01", "silver_to_gold_aggressive_ratio")?;
    let xpt_acc = catalog.param_decimal("R-08-02", "xpt_xau_accumulate_threshold")?;
    let xpt_tp = catalog.param_decimal("R-08-02", "xpt_xau_take_profit_threshold")?;

    let mut out = Vec::new();

    if xau_xag >= g2s_alert {
        let severity = if xau_xag >= g2s_extreme {
            "AŞIRI BÖLGE (>= 100): Altından doğrudan banka paritesiyle gümüşe kademeli geçiş fırsatı"
        } else {
            "İZLEME BÖLGESİ (>= 90): Altın/Gümüş rasyosu yükseldi, parite dönüşümü için hazırlan"
        };
        out.push(OrderProposal {
            proposal_id: format!("{id_prefix}-xau-xag-high"),
            created_at: clock.now_utc(),
            status: ProposalStatus::Pending,
            kind: ProposalKind::MetalParity,
            symbol: Symbol::new("XAU_XAG")?,
            asset_class: AssetClass::Silver,
            suggested_qty: None,
            suggested_amount_usd: None,
            triggered_rule_ids: vec!["R-08-01".to_owned()],
            evidence: catalog.evidence_refs("R-08-01")?,
            psychology_checks: vec![PsychologyCheck {
                question: "TL/USD üzerinden çift makas ödemek yerine doğrudan banka paritesini kontrol ettim mi?"
                    .to_owned(),
                acknowledged: false,
            }],
            rationale: format!("XAU/XAG = {xau_xag}. {severity}."),
        });
    } else if xau_xag <= s2g_safe {
        let mode = if xau_xag <= s2g_agg {
            "AGRESİF DÖNÜŞ (<= 50): Gümüşten altına doğrudan pariteyle geçiş ve altın gramını katlama"
        } else {
            "SAĞLAMCI DÖNÜŞ (<= 60): Gümüşten altına kademeli parite dönüşü"
        };
        out.push(OrderProposal {
            proposal_id: format!("{id_prefix}-xau-xag-low"),
            created_at: clock.now_utc(),
            status: ProposalStatus::Pending,
            kind: ProposalKind::MetalParity,
            symbol: Symbol::new("XAU_XAG")?,
            asset_class: AssetClass::Gold,
            suggested_qty: None,
            suggested_amount_usd: None,
            triggered_rule_ids: vec!["R-08-01".to_owned()],
            evidence: catalog.evidence_refs("R-08-01")?,
            psychology_checks: vec![PsychologyCheck {
                question:
                    "Altın gramımı artırmak için doğrudan banka paritesiyle mi dönüş yapıyorum?"
                        .to_owned(),
                acknowledged: false,
            }],
            rationale: format!("XAU/XAG = {xau_xag}. {mode}."),
        });
    }

    if xpt_xau <= xpt_acc {
        out.push(OrderProposal {
            proposal_id: format!("{id_prefix}-xpt-xau-low"),
            created_at: clock.now_utc(),
            status: ProposalStatus::Pending,
            kind: ProposalKind::MetalParity,
            symbol: Symbol::new("XPT_XAU")?,
            asset_class: AssetClass::Platinum,
            suggested_qty: None,
            suggested_amount_usd: None,
            triggered_rule_ids: vec!["R-08-02".to_owned()],
            evidence: catalog.evidence_refs("R-08-02")?,
            psychology_checks: vec![PsychologyCheck {
                question: "XPT/XAU eşiğinin yapılandırılabilir mühendislik normalleştirmesi olduğunu biliyor muyum?"
                    .to_owned(),
                acknowledged: false,
            }],
            rationale: format!(
                "XPT/XAU = {xpt_xau} (<= {xpt_acc}): Platin altına göre iskontolu bölgede, kademeli/parite toplama izlemesi."
            ),
        });
    } else if xpt_xau >= xpt_tp {
        out.push(OrderProposal {
            proposal_id: format!("{id_prefix}-xpt-xau-high"),
            created_at: clock.now_utc(),
            status: ProposalStatus::Pending,
            kind: ProposalKind::MetalParity,
            symbol: Symbol::new("XPT_XAU")?,
            asset_class: AssetClass::Gold,
            suggested_qty: None,
            suggested_amount_usd: None,
            triggered_rule_ids: vec!["R-08-02".to_owned()],
            evidence: catalog.evidence_refs("R-08-02")?,
            psychology_checks: vec![PsychologyCheck {
                question: "Platin primini kademeli olarak altına veya fırsat fonuna aktarıyor muyum?"
                    .to_owned(),
                acknowledged: false,
            }],
            rationale: format!(
                "XPT/XAU = {xpt_xau} (>= {xpt_tp}): Platin paritesi üst eşiğe ulaştı, kademeli çıkış değerlendirmesi."
            ),
        });
    }

    Ok(out)
}

/// Monthly return input for one fund in the 9-fund basket (`R-07-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FundMonthlyPerf {
    pub symbol: Symbol,
    pub category: String,
    pub monthly_return: Decimal, // e.g. -0.08 for -8%, +0.05 for +5%
}

/// Allocated slice for one fund in the monthly budget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FundAllocationSlice {
    pub symbol: Symbol,
    pub category: String,
    pub monthly_return: Decimal,
    pub weight: Decimal,
    pub amount_usd: Decimal,
}

/// Distributes `monthly_budget_usd` across N (typically 9) funds (`R-07-01`):
/// funds that dropped more this month receive higher allocation weights,
/// clamped within `[min_weight_per_fund, max_weight_per_fund]` and normalized
/// so `sum(amount_usd) == monthly_budget_usd` to the exact cent.
pub fn allocate_monthly_funds(
    monthly_budget_usd: Decimal,
    funds: &[FundMonthlyPerf],
    catalog: &RuleCatalog,
) -> Result<Vec<FundAllocationSlice>, EngineError> {
    if monthly_budget_usd <= Decimal::ZERO {
        return Err(EngineError::NonPositiveInput {
            field: "monthly_budget_usd",
            value: monthly_budget_usd,
        });
    }
    if funds.is_empty() {
        return Err(EngineError::EmptyFundList);
    }

    let min_w = catalog.param_decimal("R-07-01", "min_weight_per_fund")?;
    let max_w = catalog.param_decimal("R-07-01", "max_weight_per_fund")?;

    let n = Decimal::from(funds.len() as u64);
    let mut ret_sum = Decimal::ZERO;
    for f in funds {
        ret_sum = ret_sum
            .checked_add(f.monthly_return)
            .ok_or(EngineError::ArithmeticOverflow)?;
    }
    let mean_ret = ret_sum
        .checked_div(n)
        .ok_or(EngineError::ArithmeticOverflow)?;

    let base_w = Decimal::ONE
        .checked_div(n)
        .ok_or(EngineError::ArithmeticOverflow)?;

    // Inverse-return score: lower return than mean => higher weight (sensitivity = 1.5).
    let sensitivity = Decimal::new(15, 1);
    let mut raw_weights: Vec<Decimal> = Vec::with_capacity(funds.len());
    for f in funds {
        let delta = mean_ret
            .checked_sub(f.monthly_return)
            .ok_or(EngineError::ArithmeticOverflow)?;
        let scaled = delta
            .checked_mul(sensitivity)
            .ok_or(EngineError::ArithmeticOverflow)?;
        let factor = Decimal::ONE
            .checked_add(scaled)
            .ok_or(EngineError::ArithmeticOverflow)?
            .max(Decimal::new(10, 2));
        let w = base_w
            .checked_mul(factor)
            .ok_or(EngineError::ArithmeticOverflow)?
            .clamp(min_w, max_w);
        raw_weights.push(w);
    }

    let mut sum_w = Decimal::ZERO;
    for w in &raw_weights {
        sum_w = sum_w
            .checked_add(*w)
            .ok_or(EngineError::ArithmeticOverflow)?;
    }
    let mut norm_weights: Vec<Decimal> = Vec::with_capacity(funds.len());
    for w in raw_weights {
        norm_weights.push(
            w.checked_div(sum_w)
                .ok_or(EngineError::ArithmeticOverflow)?,
        );
    }

    let budget_cents = monthly_budget_usd.round_dp(2);
    let mut amounts: Vec<Decimal> = Vec::with_capacity(norm_weights.len());
    for w in &norm_weights {
        let amt = budget_cents
            .checked_mul(*w)
            .ok_or(EngineError::ArithmeticOverflow)?
            .round_dp(2);
        amounts.push(amt);
    }

    // Deterministic cent reconciliation: apply any rounding remainder to the lowest-return fund.
    let mut allocated_sum = Decimal::ZERO;
    for a in &amounts {
        allocated_sum = allocated_sum
            .checked_add(*a)
            .ok_or(EngineError::ArithmeticOverflow)?;
    }
    let diff = budget_cents
        .checked_sub(allocated_sum)
        .ok_or(EngineError::ArithmeticOverflow)?;
    if !diff.is_zero() {
        let mut worst_idx = 0_usize;
        for (idx, f) in funds.iter().enumerate().skip(1) {
            if f.monthly_return < funds[worst_idx].monthly_return {
                worst_idx = idx;
            }
        }
        amounts[worst_idx] = amounts[worst_idx]
            .checked_add(diff)
            .ok_or(EngineError::ArithmeticOverflow)?;
    }

    let mut out = Vec::with_capacity(funds.len());
    for ((f, w), amt) in funds.iter().zip(norm_weights).zip(amounts) {
        out.push(FundAllocationSlice {
            symbol: f.symbol.clone(),
            category: f.category.clone(),
            monthly_return: f.monthly_return,
            weight: w.round_dp(4),
            amount_usd: amt,
        });
    }
    Ok(out)
}

/// BES governance evaluation result (`R-07-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BesGovernanceStatus {
    pub account_count: u32,
    pub account_diversification_ok: bool,
    pub rebalances_used_this_year: u32,
    pub max_rebalances_per_year: u32,
    pub can_rebalance: bool,
    pub current_state_contribution_rate: Decimal,
    pub warning: Option<String>,
}

/// Checks BES multi-account (3-4) and annual rebalance discipline (max 2-3/year, `R-07-02`).
pub fn evaluate_bes_governance(
    account_count: u32,
    rebalances_used_this_year: u32,
    catalog: &RuleCatalog,
) -> Result<BesGovernanceStatus, EngineError> {
    let min_acc = catalog.param_decimal("R-07-02", "recommended_bes_accounts_min")?;
    let max_reb = catalog.param_decimal("R-07-02", "max_rebalances_per_year_max")?;
    let state_rate = catalog.param_decimal("R-07-02", "current_state_contribution_rate")?;

    let max_reb_u32: u32 = max_reb.try_into().unwrap_or(3);
    let min_acc_u32: u32 = min_acc.try_into().unwrap_or(3);

    let acc_ok = account_count >= min_acc_u32;
    let can_rebalance = rebalances_used_this_year < max_reb_u32;

    let warning = if !can_rebalance {
        Some(format!(
            "Yıllık BES fon dağılım değişikliği sınırı ({max_reb_u32}) doldu; kısa vadeli dalgalanmalarla değişiklik yapma (R-07-02)."
        ))
    } else if !acc_ok {
        Some(format!(
            "BES hesap sayısı ({account_count}) önerilen 3–4 hesap çeşitlendirmesinin altında (R-07-02)."
        ))
    } else {
        None
    };

    Ok(BesGovernanceStatus {
        account_count,
        account_diversification_ok: acc_ok,
        rebalances_used_this_year,
        max_rebalances_per_year: max_reb_u32,
        can_rebalance,
        current_state_contribution_rate: state_rate,
        warning,
    })
}

/// Eurobond coupon split result (`R-09-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EurobondCouponSplit {
    pub coupon_usd: Decimal,
    pub mandatory_reinvest_usd: Decimal,
    pub max_spendable_usd: Decimal,
    pub reinvest_ratio: Decimal,
}

/// Splits Eurobond coupon income so at least 50% is reinvested to prevent principal erosion (`R-09-01`).
pub fn split_eurobond_coupon(
    coupon_usd: Decimal,
    catalog: &RuleCatalog,
) -> Result<EurobondCouponSplit, EngineError> {
    if coupon_usd <= Decimal::ZERO {
        return Err(EngineError::NonPositiveInput {
            field: "coupon_usd",
            value: coupon_usd,
        });
    }
    let ratio = catalog.param_decimal("R-09-01", "min_coupon_reinvest_ratio")?;
    let reinvest = (coupon_usd * ratio).round_dp(2);
    let max_spend = coupon_usd.round_dp(2) - reinvest;
    Ok(EurobondCouponSplit {
        coupon_usd: coupon_usd.round_dp(2),
        mandatory_reinvest_usd: reinvest,
        max_spendable_usd: max_spend,
        reinvest_ratio: ratio,
    })
}

/// Audits 1/3 allocation (`R-02-02`), Emergency Fund (`R-03-01`), and Opportunity Fund (`R-03-02`).
pub fn evaluate_one_third_and_reserves(
    summary: &PortfolioSummary,
    catalog: &RuleCatalog,
    clock: &dyn MarketClock,
    id_prefix: &str,
) -> Result<Vec<OrderProposal>, EngineError> {
    let mut alerts = Vec::new();
    let opp_min = catalog.param_decimal("R-03-02", "opportunity_fund_ratio_min")?;
    let tol = catalog.param_decimal("R-02-02", "rebalance_tolerance_band")?;
    let target_third = catalog.param_decimal("R-02-02", "target_equity_and_funds_ratio")?;

    if !summary.emergency_fund.is_healthy {
        alerts.push(OrderProposal {
            proposal_id: format!("{id_prefix}-emergency-fund"),
            created_at: clock.now_utc(),
            status: ProposalStatus::Pending,
            kind: ProposalKind::ReserveAlert,
            symbol: Symbol::new("EMERGENCY_FUND")?,
            asset_class: AssetClass::Cash,
            suggested_qty: None,
            suggested_amount_usd: Some(
                (summary.emergency_fund.short_term_target_usd
                    - summary.emergency_fund.short_term_actual_usd)
                    .max(Decimal::ZERO)
                    + (summary.emergency_fund.long_term_target_min_usd
                        - summary.emergency_fund.long_term_actual_usd)
                        .max(Decimal::ZERO),
            ),
            triggered_rule_ids: vec!["R-03-01".to_owned()],
            evidence: catalog.evidence_refs("R-03-01")?,
            psychology_checks: vec![PsychologyCheck {
                question:
                    "Riskli varlık alımına geçmeden önce acil durum fonumu tamamlamalı mıyım?"
                        .to_owned(),
                acknowledged: false,
            }],
            rationale: format!(
                "Acil durum fonu eksik: Kısa dönem ${}/${}, uzun dönem ${}/${} (R-03-01).",
                summary.emergency_fund.short_term_actual_usd,
                summary.emergency_fund.short_term_target_usd,
                summary.emergency_fund.long_term_actual_usd,
                summary.emergency_fund.long_term_target_min_usd
            ),
        });
    }

    if summary.one_third_buckets.investable_total_usd > Decimal::ZERO
        && summary.one_third_buckets.opportunity_fund_ratio < opp_min
    {
        alerts.push(OrderProposal {
            proposal_id: format!("{id_prefix}-opportunity-low"),
            created_at: clock.now_utc(),
            status: ProposalStatus::Pending,
            kind: ProposalKind::ReserveAlert,
            symbol: Symbol::new("OPPORTUNITY_FUND")?,
            asset_class: AssetClass::Cash,
            suggested_qty: None,
            suggested_amount_usd: None,
            triggered_rule_ids: vec!["R-03-02".to_owned()],
            evidence: catalog.evidence_refs("R-03-02")?,
            psychology_checks: vec![PsychologyCheck {
                question: "Fırsat fonum %25'in altına indi; yeni nakit akışıyla yedek akçemi güçlendirmeli miyim?"
                    .to_owned(),
                acknowledged: false,
            }],
            rationale: format!(
                "Yedek akçe (Fırsat Fonu) oranı %{} < %{} alt sınırı (R-03-02).",
                (summary.one_third_buckets.opportunity_fund_ratio * Decimal::from(100)).round_dp(2),
                (opp_min * Decimal::from(100)).round_dp(0)
            ),
        });
    }

    if summary.one_third_buckets.investable_total_usd > Decimal::ZERO {
        let eq_diff = (summary.one_third_buckets.equity_and_funds_ratio - target_third).abs();
        let real_diff = (summary.one_third_buckets.real_assets_ratio - target_third).abs();
        if eq_diff > tol || real_diff > tol {
            alerts.push(OrderProposal {
                proposal_id: format!("{id_prefix}-one-third-drift"),
                created_at: clock.now_utc(),
                status: ProposalStatus::Pending,
                kind: ProposalKind::ReserveAlert,
                symbol: Symbol::new("ONE_THIRD_ALLOC")?,
                asset_class: AssetClass::Cash,
                suggested_qty: None,
                suggested_amount_usd: None,
                triggered_rule_ids: vec!["R-02-02".to_owned()],
                evidence: catalog.evidence_refs("R-02-02")?,
                psychology_checks: vec![PsychologyCheck {
                    question: "Yeni nakit akışlarımı 1/3 dengesinde eksik kalan kovaya mı yönlendirmeliyim?"
                        .to_owned(),
                    acknowledged: false,
                }],
                rationale: format!(
                    "1/3 kova sapması (+/-%{} bandı dışı): Hisse+Fon+BES={}%, Reel={}%, Fırsat={}%.",
                    (tol * Decimal::from(100)).round_dp(0),
                    (summary.one_third_buckets.equity_and_funds_ratio * Decimal::from(100)).round_dp(2),
                    (summary.one_third_buckets.real_assets_ratio * Decimal::from(100)).round_dp(2),
                    (summary.one_third_buckets.opportunity_fund_ratio * Decimal::from(100)).round_dp(2),
                ),
            });
        }
    }

    Ok(alerts)
}

/// Fields hashed into an `AuditEvent` SHA-256 digest.
#[derive(Debug, Clone, Copy)]
pub struct AuditHashFields<'a> {
    pub seq: u64,
    pub event_id: &'a str,
    pub occurred_at_rfc3339: &'a str,
    pub event_type: &'a str,
    pub actor: &'a str,
    pub entity_ref: &'a str,
    pub payload_json: &'a str,
    pub prev_hash: &'a str,
}

/// SHA-256 hash-chained append-only audit log builder and verifier.
#[derive(Debug, Clone, Default)]
pub struct AuditChain {
    events: Vec<AuditEvent>,
}

impl AuditChain {
    pub const GENESIS_HASH: &'static str =
        "0000000000000000000000000000000000000000000000000000000000000000";

    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> &[AuditEvent] {
        &self.events
    }

    pub fn compute_entry_hash(f: AuditHashFields<'_>) -> String {
        let mut hasher = Sha256::new();
        hasher.update(f.seq.to_string().as_bytes());
        hasher.update(b"|");
        hasher.update(f.event_id.as_bytes());
        hasher.update(b"|");
        hasher.update(f.occurred_at_rfc3339.as_bytes());
        hasher.update(b"|");
        hasher.update(f.event_type.as_bytes());
        hasher.update(b"|");
        hasher.update(f.actor.as_bytes());
        hasher.update(b"|");
        hasher.update(f.entity_ref.as_bytes());
        hasher.update(b"|");
        hasher.update(f.payload_json.as_bytes());
        hasher.update(b"|");
        hasher.update(f.prev_hash.as_bytes());
        hex::encode(hasher.finalize())
    }

    pub fn append(
        &mut self,
        clock: &dyn MarketClock,
        event_id: String,
        event_type: String,
        actor: String,
        entity_ref: String,
        payload_json: String,
    ) -> AuditEvent {
        let seq = (self.events.len() as u64) + 1;
        let prev_hash = self
            .events
            .last()
            .map(|e| e.entry_hash.clone())
            .unwrap_or_else(|| Self::GENESIS_HASH.to_owned());
        let occurred_at = clock.now_utc();
        let ts_str = occurred_at.to_rfc3339();
        let entry_hash = Self::compute_entry_hash(AuditHashFields {
            seq,
            event_id: &event_id,
            occurred_at_rfc3339: &ts_str,
            event_type: &event_type,
            actor: &actor,
            entity_ref: &entity_ref,
            payload_json: &payload_json,
            prev_hash: &prev_hash,
        });
        let ev = AuditEvent {
            seq,
            event_id,
            occurred_at,
            event_type,
            actor,
            entity_ref,
            payload_json,
            prev_hash,
            entry_hash,
        };
        self.events.push(ev.clone());
        ev
    }

    /// Verifies the entire audit chain from genesis (`seq = 1`) to head.
    pub fn verify(events: &[AuditEvent]) -> Result<(), EngineError> {
        let mut expected_prev = Self::GENESIS_HASH.to_owned();
        for (idx, ev) in events.iter().enumerate() {
            let expected_seq = (idx as u64) + 1;
            if ev.seq != expected_seq {
                return Err(EngineError::AuditSequenceMismatch {
                    expected: expected_seq,
                    actual: ev.seq,
                });
            }
            if ev.prev_hash != expected_prev {
                return Err(EngineError::AuditPrevHashMismatch {
                    seq: ev.seq,
                    expected: expected_prev,
                    actual: ev.prev_hash.clone(),
                });
            }
            let ts_str = ev.occurred_at.to_rfc3339();
            let recomputed = Self::compute_entry_hash(AuditHashFields {
                seq: ev.seq,
                event_id: &ev.event_id,
                occurred_at_rfc3339: &ts_str,
                event_type: &ev.event_type,
                actor: &ev.actor,
                entity_ref: &ev.entity_ref,
                payload_json: &ev.payload_json,
                prev_hash: &ev.prev_hash,
            });
            if ev.entry_hash != recomputed {
                return Err(EngineError::AuditHashMismatch {
                    seq: ev.seq,
                    expected: recomputed,
                    actual: ev.entry_hash.clone(),
                });
            }
            expected_prev = ev.entry_hash.clone();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use domain::FixedClock;
    use std::str::FromStr;

    const CANONICAL_YAML: &str = include_str!("../../../rules/lacin-rules-v1.yaml");

    fn dec(s: &str) -> Decimal {
        match Decimal::from_str(s) {
            Ok(d) => d,
            Err(_) => Decimal::ZERO,
        }
    }

    fn test_clock() -> FixedClock {
        let dt = match Utc.with_ymd_and_hms(2026, 12, 2, 12, 0, 0).single() {
            Some(v) => v,
            None => chrono::DateTime::<Utc>::UNIX_EPOCH,
        };
        FixedClock::new(dt)
    }

    #[test]
    fn hunter_gatherer_scales_up_on_dips_and_blocks_peaks() -> Result<(), Box<dyn std::error::Error>>
    {
        let cat = RuleCatalog::from_yaml_str(CANONICAL_YAML)?;
        let clock = test_clock();
        let sym = Symbol::new("EREGL")?;
        let base = Quantity::new_positive(dec("100"))?;

        // At $0.80 (-20% vs $1.00) -> 1.25x = 125 shares
        let dip = evaluate_hunter_gatherer_buy(
            &HunterBuyInput {
                symbol: sym.clone(),
                asset_class: AssetClass::BistEquity,
                current_usd: dec("0.80"),
                target_buy_usd: dec("1.00"),
                base_monthly_qty: base,
            },
            &cat,
            &clock,
            "p-1".to_owned(),
        )?;
        assert_eq!(dip.suggested_qty.value(), dec("125"));
        assert!(dip.proposal.is_some());

        // At $1.10 (+10%) -> 0.90x = 90 shares
        let mild_up = evaluate_hunter_gatherer_buy(
            &HunterBuyInput {
                symbol: sym.clone(),
                asset_class: AssetClass::BistEquity,
                current_usd: dec("1.10"),
                target_buy_usd: dec("1.00"),
                base_monthly_qty: base,
            },
            &cat,
            &clock,
            "p-2".to_owned(),
        )?;
        assert_eq!(mild_up.suggested_qty.value(), dec("90"));

        // At $1.40 (+40% > +30% hard stop) -> blocked!
        let peak = evaluate_hunter_gatherer_buy(
            &HunterBuyInput {
                symbol: sym,
                asset_class: AssetClass::BistEquity,
                current_usd: dec("1.40"),
                target_buy_usd: dec("1.00"),
                base_monthly_qty: base,
            },
            &cat,
            &clock,
            "p-3".to_owned(),
        )?;
        assert!(peak.blocked_overpriced);
        assert!(peak.proposal.is_none());
        Ok(())
    }

    #[test]
    fn nine_fund_allocator_favors_dropped_funds_and_conserves_exact_budget(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let cat = RuleCatalog::from_yaml_str(CANONICAL_YAML)?;
        let returns = [
            "-0.12", "-0.08", "-0.05", "-0.02", "0.00", "0.02", "0.05", "0.08", "0.12",
        ];
        let mut funds = Vec::new();
        for (i, r) in returns.iter().enumerate() {
            funds.push(FundMonthlyPerf {
                symbol: Symbol::new(&format!("FON_{}", i + 1))?,
                category: "mixed".to_owned(),
                monthly_return: dec(r),
            });
        }

        let budget = dec("450.00");
        let slices = allocate_monthly_funds(budget, &funds, &cat)?;
        assert_eq!(slices.len(), 9);
        let total: Decimal = slices.iter().map(|s| s.amount_usd).sum();
        assert_eq!(total, budget, "must conserve budget to exact cent");
        assert!(
            slices[0].amount_usd > slices[8].amount_usd,
            "worst dropped fund must get strictly larger allocation"
        );
        Ok(())
    }

    #[test]
    fn metal_parity_bes_eurobond_and_audit_chain_tamper_detection(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let cat = RuleCatalog::from_yaml_str(CANONICAL_YAML)?;
        let clock = test_clock();

        // XAU/XAG = 104, XPT/XAU = 0.40 -> triggers both!
        let metal_props =
            evaluate_metal_parities(dec("3120"), dec("30"), dec("1248"), &cat, &clock, "m1")?;
        assert_eq!(metal_props.len(), 2);

        // BES 4 accounts, 3 rebalances used -> blocked
        let bes = evaluate_bes_governance(4, 3, &cat)?;
        assert!(bes.account_diversification_ok);
        assert!(!bes.can_rebalance);

        // Eurobond $1000 coupon -> $500 reinvest, $500 max spend
        let eb = split_eurobond_coupon(dec("1000"), &cat)?;
        assert_eq!(eb.mandatory_reinvest_usd, dec("500.00"));
        assert_eq!(eb.max_spendable_usd, dec("500.00"));

        // SHA-256 hash chain verification & tamper detection
        let mut chain = AuditChain::new();
        chain.append(
            &clock,
            "ev-1".to_owned(),
            "PROPOSAL_APPROVED".to_owned(),
            "user".to_owned(),
            "p-1".to_owned(),
            r#"{"qty":"125"}"#.to_owned(),
        );
        chain.append(
            &clock,
            "ev-2".to_owned(),
            "FILL_RECORDED".to_owned(),
            "user".to_owned(),
            "f-1".to_owned(),
            r#"{"usd":"100.00"}"#.to_owned(),
        );
        AuditChain::verify(chain.events())?;

        // Tamper payload -> must fail verification!
        let mut tampered = chain.events().to_vec();
        tampered[0].payload_json = r#"{"qty":"999"}"#.to_owned();
        assert!(matches!(
            AuditChain::verify(&tampered),
            Err(EngineError::AuditHashMismatch { seq: 1, .. })
        ));
        Ok(())
    }

    #[test]
    fn staged_sell_zero_cost_sepetten_sepete_and_reserve_alerts(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let cat = RuleCatalog::from_yaml_str(CANONICAL_YAML)?;
        let clock = test_clock();

        let pos = Position {
            symbol: Symbol::new("EREGL")?,
            asset_class: AssetClass::BistEquity,
            quantity: Quantity::new_positive(dec("1000"))?,
            nominal_cost_usd: dec("1000.00"),
            real_cost_usd: dec("1092.73"),
            avg_nominal_unit_cost_usd: dec("1.00"),
            avg_real_unit_cost_usd: dec("1.09273"),
            total_invested_real_usd: dec("1092.73"),
            cumulative_sell_proceeds_usd: dec("850.00"),
            is_zero_cost: false,
            remaining_capital_at_risk_usd: dec("242.73"),
            market_price_usd: Some(dec("3.30")),
            market_value_usd: Some(dec("3300.00")),
            unrealized_real_pnl_usd: Some(dec("2207.27")),
            real_multiple: Some(dec("3.02")),
        };

        let watchlist = vec![
            WatchlistDiscountCandidate {
                symbol: Symbol::new("AKSEN")?,
                asset_class: AssetClass::BistEquity,
                current_usd: dec("1.35"),
                target_buy_usd: dec("1.50"), // 10% discount
            },
            WatchlistDiscountCandidate {
                symbol: Symbol::new("SASA")?,
                asset_class: AssetClass::BistEquity,
                current_usd: dec("0.042"),
                target_buy_usd: dec("0.060"), // 30% discount -> deepest!
            },
        ];

        // Tranche #1 (10% = 100 shares @ $3.30 -> ~$329 net -> cumulative ~$1179 > $1092.73 -> Zero Cost!)
        let plan = evaluate_staged_sell_and_transfer(
            &pos,
            Quantity::new_positive(dec("1000"))?,
            0,
            dec("0.0021"),
            &watchlist,
            &cat,
            &clock,
            "sell-1".to_owned(),
            "xfer-1".to_owned(),
        )?
        .ok_or("expected staged sell plan")?;

        assert_eq!(plan.simulation.sell_qty.value(), dec("100"));
        assert!(plan.simulation.achieves_zero_cost);
        let xfer = plan
            .transfer_proposal
            .ok_or("expected Sepetten Sepete transfer")?;
        assert_eq!(xfer.symbol.as_str(), "SASA");

        // Reserve & 1/3 drift alert check
        let mut ledger = ledger::Ledger::new();
        let dt0 = clock.now_utc();
        ledger.append_cash(domain::CashLedgerEntry {
            entry_id: "c-low-em".to_owned(),
            occurred_at: dt0,
            bucket: domain::CashBucket::EmergencyShort,
            entry_type: domain::CashEntryType::Deposit,
            amount: domain::Money::usd(dec("1000")), // below $2500 target
            usd_try_rate: dec("44.50"),
            amount_usd: dec("1000"),
            related_fill_id: None,
            note: String::new(),
        })?;
        ledger.append_cash(domain::CashLedgerEntry {
            entry_id: "c-opp-low".to_owned(),
            occurred_at: dt0,
            bucket: domain::CashBucket::OpportunityFund,
            entry_type: domain::CashEntryType::Deposit,
            amount: domain::Money::usd(dec("5000")), // 10% of investable (< 25%)
            usd_try_rate: dec("44.50"),
            amount_usd: dec("5000"),
            related_fill_id: None,
            note: String::new(),
        })?;
        ledger.append_cash(domain::CashLedgerEntry {
            entry_id: "c-brk-high".to_owned(),
            occurred_at: dt0,
            bucket: domain::CashBucket::BrokerCash,
            entry_type: domain::CashEntryType::Deposit,
            amount: domain::Money::usd(dec("45000")), // 90% in equity bucket!
            usd_try_rate: dec("44.50"),
            amount_usd: dec("45000"),
            related_fill_id: None,
            note: String::new(),
        })?;

        let summary = ledger.portfolio_summary(
            ledger::SummaryParams {
                as_of: clock.today(),
                usd_try_rate: dec("44.50"),
                annual_usd_inflation_rate: dec("0.03"),
                monthly_expense_usd: dec("1500"),
                freedom_multiplier: 300,
                short_term_emergency_target_usd: dec("2500"),
                long_term_emergency_months_min: 3,
                long_term_emergency_months_max: 6,
            },
            &std::collections::BTreeMap::new(),
        )?;
        let alerts = evaluate_one_third_and_reserves(&summary, &cat, &clock, "rsv")?;
        assert_eq!(
            alerts.len(),
            3,
            "should alert emergency fund, opportunity fund, and 1/3 drift"
        );
        Ok(())
    }
}
