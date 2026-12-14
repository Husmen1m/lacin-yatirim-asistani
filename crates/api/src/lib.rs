#![forbid(unsafe_code)]

pub mod council;

use std::collections::BTreeMap;
use std::str::FromStr;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::{Datelike, NaiveDate, Utc};
use data::MarketDataService;
use domain::{
    AssetClass, CashBucket, CashEntryType, Currency, FixedClock, PsychologyCheck, Quantity, Side,
    Symbol,
};
use engine::{
    allocate_monthly_funds, evaluate_bes_governance, evaluate_hunter_gatherer_buy,
    evaluate_metal_parities, evaluate_one_third_and_reserves, evaluate_staged_sell_and_transfer,
    split_eurobond_coupon, FundMonthlyPerf, HunterBuyInput, WatchlistDiscountCandidate,
};
use ledger::SummaryParams;
use rules::RuleCatalog;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use simulator::{run_backtest, BacktestConfig, MarketPoint};
use store::{
    AppConfig, BesRebalanceRow, NewBesRebalance, NewCashEntry, NewFillInput, Store, StoreError,
};
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub store: Store,
    pub catalog: Arc<RuleCatalog>,
    pub config: Arc<AppConfig>,
    pub market: Arc<MarketDataService>,
    pub council: Arc<council::CouncilConfig>,
}

/// Standard contract error payload (`docs/api-contract.md`).
#[derive(Debug, Serialize)]
struct ApiErrorEnvelope {
    error: ApiErrorBody,
}

#[derive(Debug, Serialize)]
struct ApiErrorBody {
    code: &'static str,
    message: String,
    details: serde_json::Value,
}

pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
    details: serde_json::Value,
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            details: serde_json::json!({}),
        }
    }

    fn validation(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "VALIDATION_ERROR", message)
    }

    fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "NOT_FOUND", message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ApiErrorEnvelope {
            error: ApiErrorBody {
                code: self.code,
                message: self.message,
                details: self.details,
            },
        };
        (self.status, Json(body)).into_response()
    }
}

impl From<StoreError> for ApiError {
    fn from(err: StoreError) -> Self {
        match err {
            StoreError::Validation(m) => Self::validation(m),
            StoreError::NotFound(m) => Self::not_found(m),
            StoreError::Conflict(m) => Self::new(StatusCode::CONFLICT, "CONFLICT", m),
            StoreError::Domain(e) => Self::validation(e.to_string()),
            StoreError::Ledger(e) => Self::validation(e.to_string()),
            other => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORE_ERROR",
                other.to_string(),
            ),
        }
    }
}

impl From<domain::DomainError> for ApiError {
    fn from(err: domain::DomainError) -> Self {
        Self::validation(err.to_string())
    }
}

impl From<ledger::LedgerError> for ApiError {
    fn from(err: ledger::LedgerError) -> Self {
        Self::validation(err.to_string())
    }
}

impl From<engine::EngineError> for ApiError {
    fn from(err: engine::EngineError) -> Self {
        Self::validation(err.to_string())
    }
}

impl From<simulator::SimulatorError> for ApiError {
    fn from(err: simulator::SimulatorError) -> Self {
        Self::validation(err.to_string())
    }
}

impl From<data::DataError> for ApiError {
    fn from(err: data::DataError) -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "DATA_ERROR",
            err.to_string(),
        )
    }
}

impl From<rag::RagError> for ApiError {
    fn from(err: rag::RagError) -> Self {
        match err {
            rag::RagError::EmptyQuery => Self::validation("Arama sorgusu boş olamaz."),
            other => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "RAG_ERROR",
                other.to_string(),
            ),
        }
    }
}

pub fn build_api_router(state: AppState) -> Router {
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/portfolio/summary", get(portfolio_summary))
        .route("/api/v1/portfolio/positions", get(portfolio_positions))
        .route("/api/v1/ledger/cash", get(list_cash).post(create_cash))
        .route("/api/v1/ledger/fills", get(list_fills).post(create_fill))
        .route("/api/v1/engine/evaluate", post(engine_evaluate))
        .route("/api/v1/engine/fund-allocator", post(engine_fund_allocator))
        .route("/api/v1/engine/eurobond-split", post(engine_eurobond_split))
        .route("/api/v1/engine/hunter-preview", post(engine_hunter_preview))
        .route(
            "/api/v1/engine/staged-sell-preview",
            post(engine_staged_sell_preview),
        )
        .route("/api/v1/proposals", get(list_proposals))
        .route("/api/v1/proposals/{uuid}/approve", post(approve_proposal))
        .route("/api/v1/proposals/{uuid}/reject", post(reject_proposal))
        .route("/api/v1/rules", get(list_rules))
        .route("/api/v1/rules/{id}", get(get_rule))
        .route("/api/v1/simulator/run", post(simulator_run))
        .route("/api/v1/audit/log", get(audit_log))
        .route("/api/v1/market/radar", get(market_radar))
        .route("/api/v1/market/refresh", post(market_refresh))
        .route("/api/v1/market/metals", get(market_metals))
        .route("/api/v1/market/pulse", get(market_pulse))
        .route(
            "/api/v1/watchlists",
            get(list_watchlists).post(add_watchlist),
        )
        .route("/api/v1/watchlists/{symbol}", delete(remove_watchlist))
        .route("/api/v1/bes/status", get(bes_status))
        .route("/api/v1/bes/rebalance", post(create_bes_rebalance))
        .route("/api/v1/rag/search", get(rag_search))
        .route("/api/v1/rag/status", get(rag_status))
        .route("/api/v1/council/analyze", post(council_analyze))
        .route("/api/v1/council/dexter-deep", post(council_dexter_deep))
        .route("/api/v1/council/decide", post(council_decide))
        .with_state(state)
}

async fn council_analyze(
    State(state): State<AppState>,
    Json(req): Json<council::CouncilAnalyzeRequest>,
) -> Result<Json<council::CouncilAnalyzeResponse>, ApiError> {
    let res = council::handle_council_analyze(&state, req).await?;
    Ok(Json(res))
}

async fn council_dexter_deep(
    State(state): State<AppState>,
    Json(req): Json<council::DexterDeepRequest>,
) -> Result<Json<council::DexterDeepResponse>, ApiError> {
    let res = council::handle_dexter_deep(&state, req).await?;
    Ok(Json(res))
}

async fn council_decide(
    State(state): State<AppState>,
    Json(req): Json<council::CouncilDecisionRequest>,
) -> Result<Json<council::CouncilDecisionResponse>, ApiError> {
    let res = council::handle_council_decision(&state, req).await?;
    Ok(Json(res))
}

async fn load_price_map(store: &Store) -> Result<(BTreeMap<Symbol, Decimal>, Decimal), ApiError> {
    let snaps = store.list_latest_market_snapshots().await?;
    let mut map = BTreeMap::new();
    let mut fx = store.latest_usd_try_rate().await?;
    for s in snaps {
        if s.usd_try_rate > Decimal::ZERO {
            fx = s.usd_try_rate;
        }
        if let Ok(sym) = Symbol::new(&s.symbol) {
            map.insert(sym, s.price_usd);
        }
    }
    Ok((map, fx))
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    profile_name: String,
    rule_schema_version: String,
    rules_count: usize,
    audit_chain: store::AuditChainStatus,
    rag_index: rag::RagIndexStats,
}

async fn health(State(state): State<AppState>) -> Result<Json<HealthResponse>, ApiError> {
    let audit_chain = state.store.verify_audit_chain().await?;
    let rag_index = rag::index_stats(state.store.pool()).await?;
    Ok(Json(HealthResponse {
        status: "ok",
        profile_name: state.config.profile.name.clone(),
        rule_schema_version: state.catalog.schema_version.clone(),
        rules_count: state.catalog.rules.len(),
        audit_chain,
        rag_index,
    }))
}

#[derive(Serialize)]
struct OneThirdBucketsDto {
    investable_total_usd: Decimal,
    equity_and_funds_usd: Decimal,
    real_assets_usd: Decimal,
    opportunity_fund_usd: Decimal,
    equity_and_funds_ratio: Decimal,
    real_assets_ratio: Decimal,
    opportunity_fund_ratio: Decimal,
    within_tolerance: bool,
}

#[derive(Serialize)]
struct PortfolioSummaryDto {
    as_of: NaiveDate,
    usd_try_rate: Decimal,
    total_net_worth_usd: Decimal,
    total_net_worth_try: Decimal,
    total_cash_usd: Decimal,
    total_positions_value_usd: Decimal,
    cash_by_bucket_usd: BTreeMap<CashBucket, Decimal>,
    financial_freedom: ledger::FinancialFreedomStatus,
    emergency_fund: ledger::EmergencyFundStatus,
    one_third_buckets: OneThirdBucketsDto,
    reserve_warnings: Vec<String>,
}

async fn portfolio_summary(
    State(state): State<AppState>,
) -> Result<Json<PortfolioSummaryDto>, ApiError> {
    let as_of = Utc::now().date_naive();
    let (px_map, cached_fx) = load_price_map(&state.store).await?;
    let pulse = state.market.fetch_live_market_pulse(&state.store).await;
    let fx = if pulse.usd_try > Decimal::ZERO {
        pulse.usd_try
    } else {
        cached_fx
    };
    let ledger = state.store.load_ledger().await?;

    let summary = ledger.portfolio_summary(
        SummaryParams {
            as_of,
            usd_try_rate: fx,
            annual_usd_inflation_rate: state.config.valuation.annual_usd_inflation_rate,
            monthly_expense_usd: state.config.budget_and_freedom.monthly_expense_usd,
            freedom_multiplier: state.config.budget_and_freedom.freedom_multiplier,
            short_term_emergency_target_usd: state.config.reserves.short_term_emergency_usd,
            long_term_emergency_months_min: state.config.reserves.long_term_emergency_months_min,
            long_term_emergency_months_max: state.config.reserves.long_term_emergency_months_max,
        },
        &px_map,
    )?;

    let tol = state.config.allocation_one_third.tolerance_band;
    let target_eq = state.config.allocation_one_third.equity_and_funds_target;
    let target_real = state.config.allocation_one_third.real_assets_target;
    let target_opp = state.config.allocation_one_third.opportunity_fund_target;

    let within_tolerance = (summary.one_third_buckets.equity_and_funds_ratio - target_eq).abs()
        <= tol
        && (summary.one_third_buckets.real_assets_ratio - target_real).abs() <= tol
        && (summary.one_third_buckets.opportunity_fund_ratio - target_opp).abs() <= tol;

    let clock = FixedClock::new(Utc::now());
    let alerts = evaluate_one_third_and_reserves(&summary, &state.catalog, &clock, "chk")?;
    let reserve_warnings: Vec<String> = alerts.into_iter().map(|a| a.rationale).collect();

    Ok(Json(PortfolioSummaryDto {
        as_of: summary.as_of,
        usd_try_rate: summary.usd_try_rate,
        total_net_worth_usd: summary.total_net_worth_usd,
        total_net_worth_try: summary.total_net_worth_try,
        total_cash_usd: summary.total_cash_usd,
        total_positions_value_usd: summary.total_positions_value_usd,
        cash_by_bucket_usd: summary.cash_by_bucket_usd,
        financial_freedom: summary.financial_freedom,
        emergency_fund: summary.emergency_fund,
        one_third_buckets: OneThirdBucketsDto {
            investable_total_usd: summary.one_third_buckets.investable_total_usd,
            equity_and_funds_usd: summary.one_third_buckets.equity_and_funds_usd,
            real_assets_usd: summary.one_third_buckets.real_assets_usd,
            opportunity_fund_usd: summary.one_third_buckets.opportunity_fund_usd,
            equity_and_funds_ratio: summary.one_third_buckets.equity_and_funds_ratio,
            real_assets_ratio: summary.one_third_buckets.real_assets_ratio,
            opportunity_fund_ratio: summary.one_third_buckets.opportunity_fund_ratio,
            within_tolerance,
        },
        reserve_warnings,
    }))
}

#[derive(Serialize)]
struct PositionsResponse {
    as_of: NaiveDate,
    annual_usd_inflation_rate: Decimal,
    positions: Vec<domain::Position>,
}

async fn portfolio_positions(
    State(state): State<AppState>,
) -> Result<Json<PositionsResponse>, ApiError> {
    let as_of = Utc::now().date_naive();
    let (px_map, _) = load_price_map(&state.store).await?;
    let ledger = state.store.load_ledger().await?;
    let positions = ledger.derive_positions(
        as_of,
        &px_map,
        state.config.valuation.annual_usd_inflation_rate,
    )?;
    Ok(Json(PositionsResponse {
        as_of,
        annual_usd_inflation_rate: state.config.valuation.annual_usd_inflation_rate,
        positions,
    }))
}

#[derive(Deserialize)]
struct CashQuery {
    bucket: Option<String>,
    from: Option<String>,
    to: Option<String>,
}

#[derive(Serialize)]
struct CashListResponse {
    entries: Vec<store::CashLedgerRow>,
    balances_by_bucket_usd: BTreeMap<CashBucket, Decimal>,
}

async fn list_cash(
    State(state): State<AppState>,
    Query(q): Query<CashQuery>,
) -> Result<Json<CashListResponse>, ApiError> {
    let bucket = match q.bucket.as_deref() {
        Some(s) if !s.trim().is_empty() => Some(store::str_to_cash_bucket(s.trim())?),
        _ => None,
    };
    let from = match q.from.as_deref() {
        Some(s) if !s.trim().is_empty() => Some(
            NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d")
                .map_err(|e| ApiError::validation(format!("Geçersiz `from` tarihi: {e}")))?,
        ),
        _ => None,
    };
    let to = match q.to.as_deref() {
        Some(s) if !s.trim().is_empty() => Some(
            NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d")
                .map_err(|e| ApiError::validation(format!("Geçersiz `to` tarihi: {e}")))?,
        ),
        _ => None,
    };

    let entries = state.store.list_cash_ledger(bucket, from, to).await?;
    let ledger = state.store.load_ledger().await?;
    let balances_by_bucket_usd = ledger.reconcile_cash()?;
    Ok(Json(CashListResponse {
        entries,
        balances_by_bucket_usd,
    }))
}

#[derive(Deserialize)]
struct CreateCashRequest {
    occurred_at: Option<chrono::DateTime<Utc>>,
    account_bucket: CashBucket,
    entry_type: CashEntryType,
    currency: Currency,
    amount: Decimal,
    usd_try_rate: Option<Decimal>,
    #[serde(default)]
    note: String,
}

async fn create_cash(
    State(state): State<AppState>,
    Json(req): Json<CreateCashRequest>,
) -> Result<(StatusCode, Json<store::CashLedgerRow>), ApiError> {
    let fx = match req.usd_try_rate {
        Some(r) => r,
        None => state.store.latest_usd_try_rate().await?,
    };
    let row = state
        .store
        .insert_cash_entry(
            NewCashEntry {
                occurred_at: req.occurred_at,
                account_bucket: req.account_bucket,
                entry_type: req.entry_type,
                currency: req.currency,
                amount: req.amount,
                usd_try_rate: fx,
                note: req.note,
            },
            "user",
        )
        .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[derive(Deserialize)]
struct FillsQuery {
    symbol: Option<String>,
    asset_class: Option<String>,
}

#[derive(Serialize)]
struct FillsListResponse {
    fills: Vec<store::FillRow>,
}

async fn list_fills(
    State(state): State<AppState>,
    Query(q): Query<FillsQuery>,
) -> Result<Json<FillsListResponse>, ApiError> {
    let ac = match q.asset_class.as_deref() {
        Some(s) if !s.trim().is_empty() => Some(store::str_to_asset_class(s.trim())?),
        _ => None,
    };
    let fills = state.store.list_fills(q.symbol.as_deref(), ac).await?;
    Ok(Json(FillsListResponse { fills }))
}

#[derive(Deserialize)]
struct CreateFillRequest {
    trade_date: NaiveDate,
    executed_at: Option<chrono::DateTime<Utc>>,
    symbol: String,
    asset_class: AssetClass,
    side: Side,
    quantity: Decimal,
    unit_price: Decimal,
    currency: Currency,
    usd_try_rate: Option<Decimal>,
    #[serde(default)]
    fee_usd: Decimal,
    #[serde(default)]
    tax_usd: Decimal,
    target_exit_mult: Option<Decimal>,
    proposal_uuid: Option<String>,
    settlement_bucket: Option<CashBucket>,
    #[serde(default)]
    note: String,
}

async fn create_fill(
    State(state): State<AppState>,
    Json(req): Json<CreateFillRequest>,
) -> Result<(StatusCode, Json<store::FillRow>), ApiError> {
    let fx = match req.usd_try_rate {
        Some(r) => r,
        None => state.store.latest_usd_try_rate().await?,
    };
    let row = state
        .store
        .insert_fill_with_settlement(
            NewFillInput {
                trade_date: req.trade_date,
                executed_at: req.executed_at,
                symbol: req.symbol,
                asset_class: req.asset_class,
                side: req.side,
                quantity: req.quantity,
                unit_price: req.unit_price,
                currency: req.currency,
                usd_try_rate: fx,
                fee_usd: req.fee_usd,
                tax_usd: req.tax_usd,
                target_exit_mult: req.target_exit_mult,
                proposal_uuid: req.proposal_uuid,
                settlement_bucket: req.settlement_bucket,
                note: req.note,
            },
            "user",
        )
        .await?;
    // Ensure a market snapshot exists for this symbol so portfolio_summary never fails on brand-new user tickers
    let existing_snaps = state.store.list_latest_market_snapshots().await?;
    if !existing_snaps.iter().any(|s| s.symbol == row.symbol) {
        let _ = state
            .store
            .upsert_market_snapshot(&store::MarketSnapshotRow {
                as_of_date: Utc::now().date_naive(),
                symbol: row.symbol.clone(),
                asset_class: row.asset_class,
                price_usd: row.unit_cost_usd,
                price_try: (row.unit_cost_usd * fx).round_dp(4),
                usd_try_rate: fx,
                monthly_return: None,
                source: "user-fill".to_owned(),
            })
            .await;
    }
    Ok((StatusCode::CREATED, Json(row)))
}

#[derive(Serialize)]
struct EvaluateResponse {
    evaluated_at: chrono::DateTime<Utc>,
    safe_halt_symbols: Vec<String>,
    generated_count: usize,
    proposals: Vec<store::ProposalRecord>,
}

async fn engine_evaluate(
    State(state): State<AppState>,
) -> Result<Json<EvaluateResponse>, ApiError> {
    let now = Utc::now();
    let as_of = now.date_naive();
    let clock = FixedClock::new(now);

    // 1. Data quality safe-halt check
    let radar = state
        .market
        .compute_radar(&state.store, as_of, false)
        .await?;
    let safe_halt_symbols: Vec<String> = radar
        .iter()
        .filter(|r| r.quality.safe_halt)
        .map(|r| r.symbol.clone())
        .collect();

    let (px_map, fx) = load_price_map(&state.store).await?;
    let ledger = state.store.load_ledger().await?;
    let positions = ledger.derive_positions(
        as_of,
        &px_map,
        state.config.valuation.annual_usd_inflation_rate,
    )?;
    let summary = ledger.portfolio_summary(
        SummaryParams {
            as_of,
            usd_try_rate: fx,
            annual_usd_inflation_rate: state.config.valuation.annual_usd_inflation_rate,
            monthly_expense_usd: state.config.budget_and_freedom.monthly_expense_usd,
            freedom_multiplier: state.config.budget_and_freedom.freedom_multiplier,
            short_term_emergency_target_usd: state.config.reserves.short_term_emergency_usd,
            long_term_emergency_months_min: state.config.reserves.long_term_emergency_months_min,
            long_term_emergency_months_max: state.config.reserves.long_term_emergency_months_max,
        },
        &px_map,
    )?;

    let mut generated = Vec::new();
    let run_tag = &Uuid::new_v4().to_string()[..8];

    // 2. Reserve & 1/3 allocation alerts
    let reserve_alerts = evaluate_one_third_and_reserves(
        &summary,
        &state.catalog,
        &clock,
        &format!("prop-rsv-{run_tag}"),
    )?;
    for p in reserve_alerts {
        generated.push(state.store.insert_proposal(&p, "engine").await?);
    }

    // 3. Watchlist Hunter-Gatherer buys (skipping any symbol in safe_halt)
    let watchlists = state.store.list_watchlists().await?;
    let mut discount_candidates = Vec::new();
    for w in &watchlists {
        if w.asset_class != AssetClass::BistEquity {
            continue;
        }
        if safe_halt_symbols.contains(&w.symbol) {
            continue;
        }
        let Ok(sym) = Symbol::new(&w.symbol) else {
            continue;
        };
        let Some(curr_px) = px_map.get(&sym).copied() else {
            continue;
        };
        let Some(target) = w.target_buy_usd else {
            continue;
        };
        discount_candidates.push(WatchlistDiscountCandidate {
            symbol: sym.clone(),
            asset_class: AssetClass::BistEquity,
            current_usd: curr_px,
            target_buy_usd: target,
        });
        if let Some(base_qty) = w.base_monthly_qty {
            if let Ok(qty) = Quantity::new_positive(base_qty) {
                let res = evaluate_hunter_gatherer_buy(
                    &HunterBuyInput {
                        symbol: sym,
                        asset_class: AssetClass::BistEquity,
                        current_usd: curr_px,
                        target_buy_usd: target,
                        base_monthly_qty: qty,
                    },
                    &state.catalog,
                    &clock,
                    format!("prop-hg-{run_tag}-{}", w.symbol.to_lowercase()),
                )?;
                if let Some(prop) = res.proposal {
                    generated.push(state.store.insert_proposal(&prop, "engine").await?);
                }
            }
        }
    }

    // 4. Staged sell + Sepetten Sepete for eligible positions
    let eff_fee = state.config.valuation.default_commission_rate
        * (Decimal::ONE + state.config.valuation.default_bsmv_rate);
    for pos in &positions {
        if pos.asset_class != AssetClass::BistEquity || pos.quantity.is_zero() {
            continue;
        }
        if safe_halt_symbols.contains(&pos.symbol.as_str().to_owned()) {
            continue;
        }
        if let Some(plan) = evaluate_staged_sell_and_transfer(
            pos,
            pos.quantity,
            0,
            eff_fee,
            &discount_candidates,
            &state.catalog,
            &clock,
            format!("prop-sell-{run_tag}-{}", pos.symbol.as_str().to_lowercase()),
            format!("prop-xfer-{run_tag}-{}", pos.symbol.as_str().to_lowercase()),
        )? {
            generated.push(
                state
                    .store
                    .insert_proposal(&plan.sell_proposal, "engine")
                    .await?,
            );
            if let Some(xfer) = plan.transfer_proposal {
                generated.push(state.store.insert_proposal(&xfer, "engine").await?);
            }
        }
    }

    // 5. Precious metal parity alarms
    let xau = Symbol::new("XAUUSD")
        .ok()
        .and_then(|s| px_map.get(&s).copied());
    let xag = Symbol::new("XAGUSD")
        .ok()
        .and_then(|s| px_map.get(&s).copied());
    let xpt = Symbol::new("XPTUSD")
        .ok()
        .and_then(|s| px_map.get(&s).copied());
    if let (Some(au), Some(ag), Some(pt)) = (xau, xag, xpt) {
        let metal_props = evaluate_metal_parities(
            au,
            ag,
            pt,
            &state.catalog,
            &clock,
            &format!("prop-met-{run_tag}"),
        )?;
        for mp in metal_props {
            generated.push(state.store.insert_proposal(&mp, "engine").await?);
        }
    }

    Ok(Json(EvaluateResponse {
        evaluated_at: now,
        safe_halt_symbols,
        generated_count: generated.len(),
        proposals: generated,
    }))
}

#[derive(Deserialize)]
struct FundAllocatorRequest {
    monthly_budget_usd: Option<Decimal>,
    funds: Option<Vec<FundInputItem>>,
}

#[derive(Deserialize)]
struct FundInputItem {
    symbol: String,
    category: String,
    monthly_return: Decimal,
}

#[derive(Serialize)]
struct FundAllocatorResponse {
    monthly_budget_usd: Decimal,
    total_allocated_usd: Decimal,
    slices: Vec<engine::FundAllocationSlice>,
}

async fn engine_fund_allocator(
    State(state): State<AppState>,
    Json(req): Json<FundAllocatorRequest>,
) -> Result<Json<FundAllocatorResponse>, ApiError> {
    let budget = req
        .monthly_budget_usd
        .unwrap_or(state.config.funds_and_bes.monthly_fund_budget_usd);

    let funds: Vec<FundMonthlyPerf> = if let Some(items) = req.funds {
        let mut out = Vec::with_capacity(items.len());
        for i in items {
            out.push(FundMonthlyPerf {
                symbol: Symbol::new(&i.symbol)?,
                category: i.category,
                monthly_return: i.monthly_return,
            });
        }
        out
    } else {
        let watchlists = state.store.list_watchlists().await?;
        let snaps = state.store.list_latest_market_snapshots().await?;
        let ret_map: BTreeMap<String, Decimal> = snaps
            .into_iter()
            .filter_map(|s| s.monthly_return.map(|r| (s.symbol, r)))
            .collect();
        let mut out = Vec::new();
        for w in watchlists {
            if w.asset_class == AssetClass::Fund {
                let mret = ret_map.get(&w.symbol).copied().unwrap_or(Decimal::ZERO);
                out.push(FundMonthlyPerf {
                    symbol: Symbol::new(&w.symbol)?,
                    category: w.category,
                    monthly_return: mret,
                });
            }
        }
        out
    };

    if funds.is_empty() {
        return Ok(Json(FundAllocatorResponse {
            monthly_budget_usd: budget.round_dp(2),
            total_allocated_usd: Decimal::ZERO,
            slices: Vec::new(),
        }));
    }

    let slices = allocate_monthly_funds(budget, &funds, &state.catalog)?;
    let total_allocated_usd: Decimal = slices.iter().map(|s| s.amount_usd).sum();
    Ok(Json(FundAllocatorResponse {
        monthly_budget_usd: budget.round_dp(2),
        total_allocated_usd: total_allocated_usd.round_dp(2),
        slices,
    }))
}

#[derive(Deserialize)]
struct EurobondSplitRequest {
    coupon_usd: Decimal,
}

async fn engine_eurobond_split(
    State(state): State<AppState>,
    Json(req): Json<EurobondSplitRequest>,
) -> Result<Json<engine::EurobondCouponSplit>, ApiError> {
    let split = split_eurobond_coupon(req.coupon_usd, &state.catalog)?;
    Ok(Json(split))
}

#[derive(Deserialize)]
struct HunterPreviewRequest {
    symbol: String,
    current_usd: Decimal,
    target_buy_usd: Decimal,
    base_monthly_qty: Decimal,
}

async fn engine_hunter_preview(
    State(state): State<AppState>,
    Json(req): Json<HunterPreviewRequest>,
) -> Result<Json<engine::HunterBuyResult>, ApiError> {
    let clock = FixedClock::new(Utc::now());
    let res = evaluate_hunter_gatherer_buy(
        &HunterBuyInput {
            symbol: Symbol::new(&req.symbol)?,
            asset_class: AssetClass::BistEquity,
            current_usd: req.current_usd,
            target_buy_usd: req.target_buy_usd,
            base_monthly_qty: Quantity::new_positive(req.base_monthly_qty)?,
        },
        &state.catalog,
        &clock,
        format!("preview-hg-{}", Uuid::new_v4()),
    )?;
    Ok(Json(res))
}

#[derive(Deserialize)]
struct StagedSellPreviewRequest {
    symbol: String,
    #[serde(default)]
    completed_tranches: usize,
    override_price_usd: Option<Decimal>,
}

#[derive(Serialize)]
struct StagedSellPreviewResponse {
    symbol: String,
    eligible: bool,
    reason: String,
    real_multiple: Option<Decimal>,
    plan: Option<engine::StagedSellPlan>,
}

async fn engine_staged_sell_preview(
    State(state): State<AppState>,
    Json(req): Json<StagedSellPreviewRequest>,
) -> Result<Json<StagedSellPreviewResponse>, ApiError> {
    let sym = Symbol::new(&req.symbol)?;
    let as_of = Utc::now().date_naive();
    let (mut px_map, _) = load_price_map(&state.store).await?;
    if let Some(ov) = req.override_price_usd {
        if ov <= Decimal::ZERO {
            return Err(ApiError::validation(
                "override_price_usd pozitif olmalıdır.",
            ));
        }
        px_map.insert(sym.clone(), ov);
    }

    let ledger = state.store.load_ledger().await?;
    let positions = ledger.derive_positions(
        as_of,
        &px_map,
        state.config.valuation.annual_usd_inflation_rate,
    )?;
    let Some(pos) = positions.into_iter().find(|p| p.symbol == sym) else {
        return Err(ApiError::not_found(format!(
            "Açık pozisyon bulunamadı: {}",
            sym
        )));
    };

    // Total accumulated buy quantity for initial tranche sizing
    let fills = state.store.list_fills(Some(sym.as_str()), None).await?;
    let initial_qty: Decimal = fills
        .iter()
        .filter(|f| f.side == Side::Buy)
        .map(|f| f.quantity)
        .sum();
    let initial_q = Quantity::new_positive(initial_qty.max(pos.quantity.value()))?;

    let watchlists = state.store.list_watchlists().await?;
    let candidates: Vec<WatchlistDiscountCandidate> = watchlists
        .into_iter()
        .filter(|w| w.asset_class == AssetClass::BistEquity)
        .filter_map(|w| {
            let s = Symbol::new(&w.symbol).ok()?;
            let px = px_map.get(&s).copied()?;
            let tgt = w.target_buy_usd?;
            Some(WatchlistDiscountCandidate {
                symbol: s,
                asset_class: AssetClass::BistEquity,
                current_usd: px,
                target_buy_usd: tgt,
            })
        })
        .collect();

    let eff_fee = state.config.valuation.default_commission_rate
        * (Decimal::ONE + state.config.valuation.default_bsmv_rate);
    let clock = FixedClock::new(Utc::now());

    let plan = evaluate_staged_sell_and_transfer(
        &pos,
        initial_q,
        req.completed_tranches,
        eff_fee,
        &candidates,
        &state.catalog,
        &clock,
        format!("preview-sell-{}", Uuid::new_v4()),
        format!("preview-xfer-{}", Uuid::new_v4()),
    )?;

    let (eligible, reason) = match &plan {
        Some(_) => (
            true,
            "Reel USD çarpanı kademeli satış eşiğini (>=2.0x) sağladı.".to_owned(),
        ),
        None => (
            false,
            "Reel USD çarpanı henüz kademeli satış eşiğinin (<2.0x) altında veya 4 kademe tamamlandı."
                .to_owned(),
        ),
    };

    Ok(Json(StagedSellPreviewResponse {
        symbol: sym.as_str().to_owned(),
        eligible,
        reason,
        real_multiple: pos.real_multiple,
        plan,
    }))
}

#[derive(Deserialize)]
struct ProposalsQuery {
    status: Option<String>,
}

#[derive(Serialize)]
struct ProposalsListResponse {
    proposals: Vec<store::ProposalRecord>,
}

async fn list_proposals(
    State(state): State<AppState>,
    Query(q): Query<ProposalsQuery>,
) -> Result<Json<ProposalsListResponse>, ApiError> {
    let status = match q.status.as_deref() {
        Some(s) if !s.trim().is_empty() && !s.eq_ignore_ascii_case("ALL") => {
            Some(store::str_to_proposal_status(s.trim())?)
        }
        _ => None,
    };
    let proposals = state.store.list_proposals(status).await?;
    Ok(Json(ProposalsListResponse { proposals }))
}

#[derive(Deserialize)]
struct ApproveProposalRequest {
    psychology_acks: Vec<PsychologyCheck>,
    decision_note: Option<String>,
}

async fn approve_proposal(
    State(state): State<AppState>,
    Path(uuid): Path<String>,
    Json(req): Json<ApproveProposalRequest>,
) -> Result<Json<store::ProposalRecord>, ApiError> {
    let rec = state
        .store
        .approve_proposal(&uuid, req.psychology_acks, req.decision_note, "user")
        .await?;
    Ok(Json(rec))
}

#[derive(Deserialize)]
struct RejectProposalRequest {
    decision_note: String,
}

async fn reject_proposal(
    State(state): State<AppState>,
    Path(uuid): Path<String>,
    Json(req): Json<RejectProposalRequest>,
) -> Result<Json<store::ProposalRecord>, ApiError> {
    let rec = state
        .store
        .reject_proposal(&uuid, req.decision_note, "user")
        .await?;
    Ok(Json(rec))
}

async fn list_rules(State(state): State<AppState>) -> Json<RuleCatalog> {
    Json((*state.catalog).clone())
}

async fn get_rule(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<rules::RuleDefinition>, ApiError> {
    match state.catalog.get(&id) {
        Ok(r) => Ok(Json(r.clone())),
        Err(_) => Err(ApiError::not_found(format!("Kural bulunamadı: {id}"))),
    }
}

#[derive(Deserialize)]
struct SimulatorRunRequest {
    symbol: Option<String>,
    initial_equity_capital_usd: Option<Decimal>,
    initial_gold_grams: Option<Decimal>,
    target_buy_usd: Option<Decimal>,
    base_monthly_qty: Option<Decimal>,
    commission_rate: Option<Decimal>,
    bsmv_rate_on_commission: Option<Decimal>,
    parity_spread_rate: Option<Decimal>,
    annual_usd_inflation_rate: Option<Decimal>,
    series: Option<Vec<MarketPoint>>,
}

#[derive(Serialize)]
struct EquityCurvePoint {
    date: NaiveDate,
    equity_usd: Decimal,
    xau_xag_ratio: Decimal,
    lump_sum_usd: Decimal,
    lacin_yol_a_usd: Decimal,
}

#[derive(Serialize)]
struct SimulatorRunResponse {
    comparison: simulator::BacktestComparison,
    curve: Vec<EquityCurvePoint>,
}

fn default_cycle_series() -> Vec<MarketPoint> {
    let raw = [
        ((2022, 1, 15), "1.20", "60.0", "0.75", "13.5"),
        ((2022, 6, 15), "0.95", "60.0", "0.68", "17.2"),
        ((2022, 12, 15), "0.75", "62.0", "0.60", "18.6"),
        ((2023, 6, 15), "0.65", "65.0", "0.72", "23.6"),
        ((2023, 12, 15), "0.80", "68.0", "0.80", "29.0"),
        ((2024, 6, 15), "1.05", "76.0", "0.95", "32.5"),
        ((2024, 12, 15), "1.80", "85.0", "1.15", "35.0"),
        ((2025, 6, 15), "2.50", "105.0", "1.80", "39.0"),
        ((2025, 10, 15), "3.10", "115.0", "2.10", "42.0"),
        ((2026, 2, 15), "3.60", "130.0", "2.35", "44.0"),
        ((2026, 6, 15), "2.10", "135.0", "2.40", "44.5"),
    ];
    raw.iter()
        .map(|((y, m, d), eq, au, ag, fx)| MarketPoint {
            date: NaiveDate::from_ymd_opt(*y, *m, *d).unwrap_or(NaiveDate::MIN),
            equity_usd: Decimal::from_str(eq).unwrap_or(Decimal::ONE),
            xau_usd: Decimal::from_str(au).unwrap_or(Decimal::ONE),
            xag_usd: Decimal::from_str(ag).unwrap_or(Decimal::ONE),
            usd_try_rate: Decimal::from_str(fx).unwrap_or(Decimal::ONE),
        })
        .collect()
}

async fn simulator_run(
    State(state): State<AppState>,
    Json(req): Json<SimulatorRunRequest>,
) -> Result<Json<SimulatorRunResponse>, ApiError> {
    let symbol = Symbol::new(req.symbol.as_deref().unwrap_or("EREGL"))?;
    let series = match req.series {
        Some(s) if s.len() >= 2 => s,
        _ => default_cycle_series(),
    };

    let cfg = BacktestConfig {
        symbol,
        initial_equity_capital_usd: req
            .initial_equity_capital_usd
            .unwrap_or_else(|| Decimal::from(10000)),
        initial_gold_grams: req.initial_gold_grams.unwrap_or_else(|| Decimal::from(100)),
        target_buy_usd: req.target_buy_usd.unwrap_or(Decimal::ONE),
        base_monthly_qty: Quantity::new_positive(
            req.base_monthly_qty.unwrap_or_else(|| Decimal::from(1500)),
        )?,
        commission_rate: req
            .commission_rate
            .unwrap_or(state.config.valuation.default_commission_rate),
        bsmv_rate_on_commission: req
            .bsmv_rate_on_commission
            .unwrap_or(state.config.valuation.default_bsmv_rate),
        parity_spread_rate: req.parity_spread_rate.unwrap_or_else(|| Decimal::new(3, 3)),
        annual_usd_inflation_rate: req
            .annual_usd_inflation_rate
            .unwrap_or(state.config.valuation.annual_usd_inflation_rate),
    };

    let comparison = run_backtest(&series, &cfg, &state.catalog)?;

    // Build exact prefix equity curve by running deterministic prefix evaluations (fast: ~11-30 points)
    let mut curve = Vec::with_capacity(series.len());
    let init_total = comparison.lump_sum.initial_total_usd;
    let first = &series[0];
    let first_ratio = first
        .xau_usd
        .checked_div(first.xag_usd)
        .unwrap_or(Decimal::ZERO)
        .round_dp(2);
    curve.push(EquityCurvePoint {
        date: first.date,
        equity_usd: first.equity_usd.round_dp(4),
        xau_xag_ratio: first_ratio,
        lump_sum_usd: init_total,
        lacin_yol_a_usd: init_total,
    });

    for end_idx in 2..=series.len() {
        let sub = run_backtest(&series[..end_idx], &cfg, &state.catalog)?;
        let pt = &series[end_idx - 1];
        let ratio = pt
            .xau_usd
            .checked_div(pt.xag_usd)
            .unwrap_or(Decimal::ZERO)
            .round_dp(2);
        curve.push(EquityCurvePoint {
            date: pt.date,
            equity_usd: pt.equity_usd.round_dp(4),
            xau_xag_ratio: ratio,
            lump_sum_usd: sub.lump_sum.final_nominal_usd,
            lacin_yol_a_usd: sub.lacin_yol_a.final_nominal_usd,
        });
    }

    Ok(Json(SimulatorRunResponse { comparison, curve }))
}

#[derive(Serialize)]
struct AuditLogResponse {
    chain_valid: bool,
    total_events: usize,
    latest_hash: String,
    error_message: Option<String>,
    events: Vec<domain::AuditEvent>,
}

async fn audit_log(State(state): State<AppState>) -> Result<Json<AuditLogResponse>, ApiError> {
    let status = state.store.verify_audit_chain().await?;
    let events = state.store.list_audit_log().await?;
    Ok(Json(AuditLogResponse {
        chain_valid: status.chain_valid,
        total_events: status.total_events,
        latest_hash: status.latest_hash,
        error_message: status.error_message,
        events,
    }))
}

#[derive(Deserialize)]
struct RadarQuery {
    #[serde(default)]
    only_accumulation: bool,
}

#[derive(Serialize)]
struct RadarResponse {
    as_of: NaiveDate,
    usd_try_rate: Decimal,
    total_count: usize,
    accumulation_count: usize,
    items: Vec<data::RadarItem>,
}

async fn market_radar(
    State(state): State<AppState>,
    Query(q): Query<RadarQuery>,
) -> Result<Json<RadarResponse>, ApiError> {
    let as_of = Utc::now().date_naive();
    let fx = state.store.latest_usd_try_rate().await?;
    let all_items = state
        .market
        .compute_radar(&state.store, as_of, false)
        .await?;
    let accumulation_count = all_items.iter().filter(|i| i.in_accumulation_zone).count();
    let items: Vec<data::RadarItem> = if q.only_accumulation {
        all_items
            .into_iter()
            .filter(|i| i.in_accumulation_zone)
            .collect()
    } else {
        all_items
    };

    Ok(Json(RadarResponse {
        as_of,
        usd_try_rate: fx,
        total_count: items.len(),
        accumulation_count,
        items,
    }))
}

async fn market_refresh(
    State(state): State<AppState>,
) -> Result<Json<data::RefreshSummary>, ApiError> {
    let as_of = Utc::now().date_naive();
    let summary = state
        .market
        .refresh_or_use_cache(&state.store, as_of)
        .await?;
    Ok(Json(summary))
}

#[derive(Serialize)]
struct MetalsResponse {
    as_of: NaiveDate,
    xau_usd: Decimal,
    xag_usd: Decimal,
    xpt_usd: Decimal,
    xau_xag_ratio: Decimal,
    xpt_xau_ratio: Decimal,
    xau_xag_zone: String,
    xpt_xau_zone: String,
    thresholds: store::config::MetalsAndEurobondConfig,
}

async fn market_pulse(State(state): State<AppState>) -> Json<data::MarketPulse> {
    let pulse = state.market.fetch_live_market_pulse(&state.store).await;
    Json(pulse)
}

async fn market_metals(State(state): State<AppState>) -> Result<Json<MetalsResponse>, ApiError> {
    let as_of = Utc::now().date_naive();
    let pulse = state.market.fetch_live_market_pulse(&state.store).await;
    let xau = pulse.xau_usd;
    let xag = pulse.xag_usd;
    let xpt = pulse.xpt_usd;
    let xau_xag = pulse.xau_xag_ratio;
    let xpt_xau = pulse.xpt_xau_ratio;

    let th = &state.config.metals_and_eurobond;
    let xau_xag_zone = if xau_xag >= th.xau_xag_gold_to_silver_ratio {
        "AŞIRI BÖLGE (>=100): Altından Gümüşe Parite Geçişi".to_owned()
    } else if xau_xag >= th.xau_xag_alert_ratio {
        "İZLEME BÖLGESİ (>=90): Gümüş İskontolu — Parite Alarmı".to_owned()
    } else if xau_xag <= th.xau_xag_silver_to_gold_agg {
        "AGRESİF DÖNÜŞ (<=50): Gümüşten Altına Parite Dönüşü".to_owned()
    } else if xau_xag <= th.xau_xag_silver_to_gold_safe {
        "SAĞLAMCI DÖNÜŞ (<=60): Gümüşten Altına Kademeli Dönüş".to_owned()
    } else {
        "NÖTR BANT (60–90): Mevcut Pozisyonu Koru".to_owned()
    };

    let xpt_xau_zone = if xpt_xau <= th.xpt_xau_accumulate_ratio {
        "TOPLAMA BÖLGESİ (<=0.45): Platin Altına Göre İskontolu".to_owned()
    } else if xpt_xau >= th.xpt_xau_take_profit_ratio {
        "KÂR REALİZASYONU (>=0.75): Platinden Altına Kademeli Geçiş".to_owned()
    } else {
        "NÖTR BANT (0.45–0.75): İzleme".to_owned()
    };

    Ok(Json(MetalsResponse {
        as_of,
        xau_usd: xau,
        xag_usd: xag,
        xpt_usd: xpt,
        xau_xag_ratio: xau_xag,
        xpt_xau_ratio: xpt_xau,
        xau_xag_zone,
        xpt_xau_zone,
        thresholds: th.clone(),
    }))
}

#[derive(Serialize)]
struct WatchlistsResponse {
    items: Vec<store::WatchlistRow>,
}

#[derive(Deserialize)]
struct AddWatchlistRequest {
    symbol: String,
    #[serde(default = "default_market_auto")]
    market: data::MarketKind,
    target_buy_usd: Option<Decimal>,
    base_monthly_qty: Option<Decimal>,
    target_exit_mult: Option<Decimal>,
    #[serde(default)]
    note: String,
}

fn default_market_auto() -> data::MarketKind {
    data::MarketKind::Auto
}

async fn add_watchlist(
    State(state): State<AppState>,
    Json(req): Json<AddWatchlistRequest>,
) -> Result<(StatusCode, Json<store::WatchlistRow>), ApiError> {
    let sym = Symbol::new(req.symbol.trim().trim_end_matches(".IS"))?;
    let now = Utc::now();
    let row = store::WatchlistRow {
        symbol: sym.as_str().to_owned(),
        asset_class: AssetClass::BistEquity,
        category: "user_watchlist".to_owned(),
        target_buy_usd: req.target_buy_usd,
        base_monthly_qty: req.base_monthly_qty,
        target_exit_mult: req.target_exit_mult,
        note: req.note,
        enabled: true,
        updated_at: now,
    };
    state.store.upsert_watchlist(&row).await?;
    // Fetch live 5Y bars immediately so it appears on Radar right away
    if let Ok(dossier) = state
        .market
        .fetch_stock_dossier(&state.store, sym.as_str(), req.market, now.date_naive())
        .await
    {
        if dossier.close_usd > Decimal::ZERO {
            let _ = state
                .store
                .upsert_market_snapshot(&store::MarketSnapshotRow {
                    as_of_date: dossier.as_of_date,
                    symbol: dossier.symbol,
                    asset_class: AssetClass::BistEquity,
                    price_usd: dossier.close_usd,
                    price_try: (dossier.close_usd * dossier.usd_try_rate).round_dp(4),
                    usd_try_rate: dossier.usd_try_rate,
                    monthly_return: None,
                    source: dossier.source,
                })
                .await;
        }
    }
    Ok((StatusCode::CREATED, Json(row)))
}

async fn remove_watchlist(
    State(state): State<AppState>,
    Path(symbol): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state.store.delete_watchlist(&symbol).await?;
    Ok(Json(
        serde_json::json!({ "deleted": symbol.trim().to_uppercase() }),
    ))
}

async fn list_watchlists(
    State(state): State<AppState>,
) -> Result<Json<WatchlistsResponse>, ApiError> {
    let items = state.store.list_watchlists().await?;
    Ok(Json(WatchlistsResponse { items }))
}

#[derive(Serialize)]
struct BesStatusResponse {
    calendar_year: i32,
    governance: engine::BesGovernanceStatus,
    monthly_contribution_usd: Decimal,
    events: Vec<BesRebalanceRow>,
}

async fn bes_status(State(state): State<AppState>) -> Result<Json<BesStatusResponse>, ApiError> {
    let year = Utc::now().date_naive().year();
    let events = state.store.list_bes_rebalances(year).await?;
    let used = u32::try_from(events.len()).unwrap_or(u32::MAX);
    let governance = evaluate_bes_governance(
        state.config.funds_and_bes.bes_account_count,
        used,
        &state.catalog,
    )?;
    Ok(Json(BesStatusResponse {
        calendar_year: year,
        governance,
        monthly_contribution_usd: state.config.funds_and_bes.bes_monthly_contribution_usd,
        events,
    }))
}

#[derive(Deserialize)]
struct CreateBesRebalanceRequest {
    account_name: String,
    from_allocation: String,
    to_allocation: String,
    #[serde(default)]
    note: String,
}

async fn create_bes_rebalance(
    State(state): State<AppState>,
    Json(req): Json<CreateBesRebalanceRequest>,
) -> Result<(StatusCode, Json<BesRebalanceRow>), ApiError> {
    let year = Utc::now().date_naive().year();
    let existing = state.store.list_bes_rebalances(year).await?;
    let used = u32::try_from(existing.len()).unwrap_or(u32::MAX);
    let gov = evaluate_bes_governance(
        state.config.funds_and_bes.bes_account_count,
        used,
        &state.catalog,
    )?;
    if !gov.can_rebalance {
        return Err(ApiError::validation(format!(
            "Yıllık BES fon dağılım değişikliği limiti ({}) doldu (R-07-02).",
            gov.max_rebalances_per_year
        )));
    }
    let row = state
        .store
        .insert_bes_rebalance_with_limit(
            NewBesRebalance {
                account_name: req.account_name,
                calendar_year: year,
                from_allocation: req.from_allocation,
                to_allocation: req.to_allocation,
                note: req.note,
            },
            Some(gov.max_rebalances_per_year),
            "user",
        )
        .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[derive(Deserialize)]
struct RagSearchQuery {
    q: String,
    limit: Option<usize>,
}

async fn rag_search(
    State(state): State<AppState>,
    Query(q): Query<RagSearchQuery>,
) -> Result<Json<rag::RagSearchResponse>, ApiError> {
    let res = rag::search_transcripts(state.store.pool(), &q.q, q.limit.unwrap_or(10)).await?;
    Ok(Json(res))
}

async fn rag_status(State(state): State<AppState>) -> Result<Json<rag::RagIndexStats>, ApiError> {
    let stats = rag::index_stats(state.store.pool()).await?;
    Ok(Json(stats))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Method, Request};
    use tower::ServiceExt;

    const DEMO_TOML: &str = include_str!("../../../config/demo.toml");
    const RULES_YAML: &str = include_str!("../../../rules/lacin-rules-v1.yaml");

    async fn build_test_app() -> Result<Router, Box<dyn std::error::Error>> {
        let store = Store::connect_in_memory().await?;
        let cfg = AppConfig::from_toml_str(DEMO_TOML)?;
        let catalog = RuleCatalog::from_yaml_str(RULES_YAML)?;
        store::seed::seed_demo_if_empty(&store, &cfg, &catalog).await?;
        let state = AppState {
            store,
            catalog: Arc::new(catalog),
            config: Arc::new(cfg),
            market: Arc::new(MarketDataService::new(true)),
            council: Arc::new(council::CouncilConfig::discover(true)),
        };
        Ok(build_api_router(state))
    }

    async fn json_response(
        app: &Router,
        method: Method,
        uri: &str,
        body: Option<serde_json::Value>,
    ) -> Result<(StatusCode, serde_json::Value), Box<dyn std::error::Error>> {
        let mut req_builder = Request::builder().method(method).uri(uri);
        let body_bytes = if let Some(b) = body {
            req_builder = req_builder.header("content-type", "application/json");
            Body::from(b.to_string())
        } else {
            Body::empty()
        };
        let resp = app.clone().oneshot(req_builder.body(body_bytes)?).await?;
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), 4 * 1024 * 1024).await?;
        let val: serde_json::Value = serde_json::from_slice(&bytes)?;
        Ok((status, val))
    }

    #[tokio::test]
    async fn api_contract_endpoints_and_decimal_string_serialization(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let app = build_test_app().await?;

        // 1. Health
        let (st, health) = json_response(&app, Method::GET, "/api/v1/health", None).await?;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(health["status"], "ok");
        assert_eq!(health["audit_chain"]["chain_valid"], true);

        // 2. Portfolio Summary — verify all monetary/ratio fields are JSON strings!
        let (st, summary) =
            json_response(&app, Method::GET, "/api/v1/portfolio/summary", None).await?;
        assert_eq!(st, StatusCode::OK);
        assert!(summary["usd_try_rate"].is_string());
        assert!(summary["total_net_worth_usd"].is_string());
        assert!(summary["financial_freedom"]["progress_ratio"].is_string());
        assert!(summary["one_third_buckets"]["within_tolerance"].is_boolean());

        // 3. Positions
        let (st, pos) =
            json_response(&app, Method::GET, "/api/v1/portfolio/positions", None).await?;
        assert_eq!(st, StatusCode::OK);
        let arr = pos["positions"].as_array().ok_or("positions array")?;
        assert!(!arr.is_empty());
        assert!(arr[0]["real_cost_usd"].is_string());

        // 4. Fund allocator & Eurobond split
        let (st, fa) = json_response(
            &app,
            Method::POST,
            "/api/v1/engine/fund-allocator",
            Some(serde_json::json!({ "monthly_budget_usd": "450.00" })),
        )
        .await?;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(fa["total_allocated_usd"], "450.00");

        let (st, eb) = json_response(
            &app,
            Method::POST,
            "/api/v1/engine/eurobond-split",
            Some(serde_json::json!({ "coupon_usd": "1000.00" })),
        )
        .await?;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(eb["mandatory_reinvest_usd"], "500.00");

        // 5. Rules + single rule
        let (st, rules) = json_response(&app, Method::GET, "/api/v1/rules", None).await?;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(rules["rules"].as_array().map(|a| a.len()), Some(26));
        let (st, r1) = json_response(&app, Method::GET, "/api/v1/rules/R-04-01", None).await?;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(r1["id"], "R-04-01");

        // 6. Proposals list + approve
        let (st, props) =
            json_response(&app, Method::GET, "/api/v1/proposals?status=PENDING", None).await?;
        assert_eq!(st, StatusCode::OK);
        let p0 = &props["proposals"][0];
        let pid = p0["proposal_uuid"].as_str().ok_or("proposal_uuid")?;
        let acks: Vec<serde_json::Value> = p0["psychology_checks"]
            .as_array()
            .ok_or("checks")?
            .iter()
            .map(|c| serde_json::json!({ "question": c["question"], "acknowledged": true }))
            .collect();
        let (st, approved) = json_response(
            &app,
            Method::POST,
            &format!("/api/v1/proposals/{pid}/approve"),
            Some(serde_json::json!({
                "psychology_acks": acks,
                "decision_note": "Kademeli plana uygun."
            })),
        )
        .await?;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(approved["status"], "APPROVED");

        // 7. Simulator run
        let (st, sim) = json_response(
            &app,
            Method::POST,
            "/api/v1/simulator/run",
            Some(serde_json::json!({})),
        )
        .await?;
        assert_eq!(st, StatusCode::OK);
        assert!(sim["comparison"]["lacin_yol_a"]["final_nominal_usd"].is_string());
        assert!(sim["curve"].as_array().map(|a| a.len()).unwrap_or(0) >= 2);

        // 8. Radar + Metals + Audit log
        let (st, radar) = json_response(&app, Method::GET, "/api/v1/market/radar", None).await?;
        assert_eq!(st, StatusCode::OK);
        assert!(radar["items"].as_array().map(|a| a.len()).unwrap_or(0) >= 3);

        let (st, audit) = json_response(&app, Method::GET, "/api/v1/audit/log", None).await?;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(audit["chain_valid"], true);

        // 9. Dual-Analyst Council analyze + user decision
        let (st, council_res) = json_response(
            &app,
            Method::POST,
            "/api/v1/council/analyze",
            Some(serde_json::json!({
                "symbol": "EREGL",
                "market": "BIST",
                "user_question": "Kısa ve uzun vadede alınır mı?"
            })),
        )
        .await?;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(council_res["dossier"]["symbol"], "EREGL");
        assert!(council_res["dossier"]["close_usd"].is_string());
        assert!(!council_res["lacin_opinion"]["stance_long_term"]
            .as_str()
            .unwrap_or("")
            .is_empty());
        assert!(!council_res["dexter_opinion"]["stance_long_term"]
            .as_str()
            .unwrap_or("")
            .is_empty());

        let (st, dec_res) = json_response(
            &app,
            Method::POST,
            "/api/v1/council/decide",
            Some(serde_json::json!({
                "symbol": "EREGL",
                "decision": "CREATE_BUY_PROPOSAL",
                "suggested_qty": "100",
                "rationale": "Laçin + Dexter ortak değerlendirmesi sonrası kademeli alış",
                "lacin_stance": "KADEMELI_TOPLA",
                "dexter_stance": "KADEMELI_TOPLA"
            })),
        )
        .await?;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(dec_res["recorded"], true);
        assert!(dec_res["proposal"]["proposal_uuid"].is_string());

        Ok(())
    }
}
