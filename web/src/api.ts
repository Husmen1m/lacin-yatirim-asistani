// Strictly typed REST API client for /api/v1/* (docs/api-contract.md)
// All monetary values, prices, quantities, rates, and ratios arrive as exact decimal strings.

export interface ApiErrorEnvelope {
  error: {
    code: string;
    message: string;
    details?: Record<string, unknown>;
  };
}

export interface HealthResponse {
  status: string;
  profile_name: string;
  rule_schema_version: string;
  rules_count: number;
  audit_chain: {
    chain_valid: boolean;
    total_events: number;
    latest_hash: string;
    error_message: string | null;
  };
  rag_index: {
    indexed_videos: number;
    indexed_chunks: number;
    newly_indexed_videos: number;
  };
}

export interface PortfolioSummary {
  as_of: string;
  usd_try_rate: string;
  total_net_worth_usd: string;
  total_net_worth_try: string;
  total_cash_usd: string;
  total_positions_value_usd: string;
  cash_by_bucket_usd: Record<string, string>;
  financial_freedom: {
    monthly_expense_usd: string;
    multiplier: number;
    target_net_worth_usd: string;
    progress_ratio: string;
    implied_annual_withdrawal_usd: string;
  };
  emergency_fund: {
    short_term_actual_usd: string;
    short_term_target_usd: string;
    long_term_actual_usd: string;
    long_term_target_min_usd: string;
    long_term_target_max_usd: string;
    is_healthy: boolean;
  };
  one_third_buckets: {
    investable_total_usd: string;
    equity_and_funds_usd: string;
    real_assets_usd: string;
    opportunity_fund_usd: string;
    equity_and_funds_ratio: string;
    real_assets_ratio: string;
    opportunity_fund_ratio: string;
    within_tolerance: boolean;
  };
  reserve_warnings: string[];
}

export interface Position {
  symbol: string;
  asset_class: string;
  quantity: string;
  nominal_cost_usd: string;
  real_cost_usd: string;
  avg_nominal_unit_cost_usd: string;
  avg_real_unit_cost_usd: string;
  total_invested_real_usd: string;
  cumulative_sell_proceeds_usd: string;
  is_zero_cost: boolean;
  remaining_capital_at_risk_usd: string;
  market_price_usd: string | null;
  market_value_usd: string | null;
  unrealized_real_pnl_usd: string | null;
  real_multiple: string | null;
}

export interface FillRow {
  id: number;
  fill_uuid: string;
  trade_date: string;
  executed_at: string;
  symbol: string;
  asset_class: string;
  side: "BUY" | "SELL";
  quantity: string;
  unit_price: string;
  currency: "TRY" | "USD";
  usd_try_rate: string;
  unit_cost_usd: string;
  fee_usd: string;
  tax_usd: string;
  target_exit_mult: string | null;
  proposal_uuid: string | null;
  note: string;
}

export interface WindowPeakTrough {
  label: string;
  peak_usd: string;
  trough_usd: string;
  distance_from_peak_pct: string;
  distance_from_trough_pct: string;
}

export interface RadarItem {
  symbol: string;
  asset_class: string;
  as_of_date: string;
  close_usd: string;
  close_try: string;
  usd_try_rate: string;
  target_buy_usd: string | null;
  discount_to_target_pct: string | null;
  range_1y: WindowPeakTrough | null;
  range_5y: WindowPeakTrough | null;
  range_all: WindowPeakTrough | null;
  ema_25: string | null;
  ema_50: string | null;
  ema_100: string | null;
  ema_200: string | null;
  kama: string | null;
  in_accumulation_zone: boolean;
  accumulation_reasons: string[];
  quality: {
    symbol: string;
    is_healthy: boolean;
    safe_halt: boolean;
    bar_count: number;
    latest_date: string | null;
    stale_days: number | null;
    issues: Array<{ severity: string; code: string; message: string }>;
  };
  sparkline_usd: string[];
}

export interface RadarResponse {
  as_of: string;
  usd_try_rate: string;
  total_count: number;
  accumulation_count: number;
  items: RadarItem[];
}

export interface RuleEvidenceRef {
  rule_id: string;
  video_id: string;
  published_at: string;
  timestamp: string;
  verbatim_quote: string;
}

export interface PsychologyCheck {
  question: string;
  acknowledged: boolean;
}

export interface ProposalRecord {
  proposal_uuid: string;
  created_at: string;
  status: "PENDING" | "APPROVED" | "REJECTED" | "EXECUTED" | "EXPIRED";
  proposal_kind: string;
  symbol: string;
  asset_class: string;
  suggested_qty: string | null;
  suggested_amount_usd: string | null;
  triggered_rule_ids: string[];
  evidence: RuleEvidenceRef[];
  psychology_checks: PsychologyCheck[];
  rationale: string;
  decided_at: string | null;
  decision_note: string | null;
}

export interface HunterBuyResult {
  deviation_ratio: string;
  lot_multiplier: string;
  suggested_qty: string;
  blocked_overpriced: boolean;
  proposal: { rationale: string; suggested_amount_usd: string | null } | null;
}

export interface StagedSellPreviewResponse {
  symbol: string;
  eligible: boolean;
  reason: string;
  real_multiple: string | null;
  plan: {
    simulation: {
      tranche_index: number;
      tranche_ratio: string;
      sell_qty: string;
      remaining_qty_after_sell: string;
      estimated_net_proceeds_usd: string;
      cumulative_proceeds_after_usd: string;
      total_invested_real_usd: string;
      achieves_zero_cost: boolean;
      remaining_capital_at_risk_after_usd: string;
    };
    sell_proposal: { rationale: string };
    transfer_proposal: {
      symbol: string;
      suggested_qty: string | null;
      suggested_amount_usd: string | null;
      rationale: string;
    } | null;
  } | null;
}

export interface FundAllocationSlice {
  symbol: string;
  category: string;
  monthly_return: string;
  weight: string;
  amount_usd: string;
}

export interface FundAllocatorResponse {
  monthly_budget_usd: string;
  total_allocated_usd: string;
  slices: FundAllocationSlice[];
}

export interface EurobondSplitResponse {
  coupon_usd: string;
  mandatory_reinvest_usd: string;
  max_spendable_usd: string;
  reinvest_ratio: string;
}

export interface MetalsResponse {
  as_of: string;
  xau_usd: string;
  xag_usd: string;
  xpt_usd: string;
  xau_xag_ratio: string;
  xpt_xau_ratio: string;
  xau_xag_zone: string;
  xpt_xau_zone: string;
}

export interface BesStatusResponse {
  calendar_year: number;
  governance: {
    account_count: number;
    account_diversification_ok: boolean;
    rebalances_used_this_year: number;
    max_rebalances_per_year: number;
    can_rebalance: boolean;
    current_state_contribution_rate: string;
    warning: string | null;
  };
  monthly_contribution_usd: string;
  events: Array<{
    id: number;
    account_name: string;
    calendar_year: number;
    occurred_at: string;
    from_allocation: string;
    to_allocation: string;
    note: string;
  }>;
}

export interface AuditLogResponse {
  chain_valid: boolean;
  total_events: number;
  latest_hash: string;
  error_message: string | null;
  events: Array<{
    seq: number;
    event_id: string;
    occurred_at: string;
    event_type: string;
    actor: string;
    entity_ref: string;
    payload_json: string;
    prev_hash: string;
    entry_hash: string;
  }>;
}

export interface SimulatorRunResponse {
  comparison: {
    start_date: string;
    end_date: string;
    points_count: number;
    lump_sum: StrategyMetrics;
    lacin_yol_a: StrategyMetrics;
    real_outperformance_usd: string;
  };
  curve: Array<{
    date: string;
    equity_usd: string;
    xau_xag_ratio: string;
    lump_sum_usd: string;
    lacin_yol_a_usd: string;
  }>;
}

export interface StrategyMetrics {
  strategy_name: string;
  initial_total_usd: string;
  inflation_adjusted_initial_usd: string;
  final_nominal_usd: string;
  nominal_return_ratio: string;
  real_return_ratio: string;
  max_drawdown_ratio: string;
  total_fees_and_bsmv_usd: string;
  zero_cost_achieved: boolean;
  staged_sells_executed: number;
  final_gold_grams: string;
  parity_conversions: number;
}

export interface RagHit {
  video_id: string;
  video_title: string;
  published_at: string;
  published_date: string;
  timestamp: string;
  start_seconds: number;
  youtube_url: string;
  verbatim_quote: string;
  relevance_score: string;
}

export interface RagSearchResponse {
  query: string;
  total_hits: number;
  indexed_videos: number;
  indexed_chunks: number;
  zero_fabrication_notice: string;
  hits: RagHit[];
}

export interface RuleDefinition {
  id: string;
  pillar: string;
  title: string;
  category: string;
  enforcement: string;
  status: string;
  summary: string;
  sadelestirme_notu: string;
  evidence: Array<{
    video_id: string;
    published_at: string;
    timestamp: string;
    video_title: string;
    verbatim_quote: string;
  }>;
}

export interface WatchlistRow {
  symbol: string;
  asset_class: string;
  category: string;
  target_buy_usd: string | null;
  base_monthly_qty: string | null;
  target_exit_mult: string | null;
  note: string;
}

export interface NewsHeadline {
  title: string;
  publisher: string;
  link: string;
  published_at: string;
}

export interface MarketPulseItem {
  symbol: string;
  label: string;
  price: string;
  unit: string;
  change_1d_pct: string | null;
  source: string;
}

export interface MarketPulse {
  fetched_at_utc: string;
  usd_try: string;
  xau_usd: string;
  xag_usd: string;
  xpt_usd: string;
  xau_xag_ratio: string;
  xpt_xau_ratio: string;
  gram_gold_try: string;
  items: MarketPulseItem[];
}

export interface FundamentalSnapshot {
  company_name: string | null;
  exchange: string | null;
  currency: string | null;
  sector: string | null;
  industry: string | null;
  market_cap_usd: string | null;
  trailing_pe: string | null;
  forward_pe: string | null;
  price_to_book: string | null;
  ev_to_ebitda: string | null;
  dividend_yield_pct: string | null;
  profit_margin_pct: string | null;
  operating_margin_pct: string | null;
  roe_pct: string | null;
  debt_to_equity: string | null;
  revenue_growth_pct: string | null;
  earnings_growth_pct: string | null;
  free_cash_flow_usd: string | null;
  analyst_target_mean: string | null;
  analyst_recommendation: string | null;
  analyst_count: number | null;
  fifty_two_week_high: string | null;
  fifty_two_week_low: string | null;
  data_note: string;
}

export interface StockDossier {
  symbol: string;
  yahoo_ticker: string;
  market: string;
  as_of_date: string;
  quote_time_utc: string | null;
  source: string;
  close_usd: string;
  close_native: string;
  native_currency: string;
  usd_try_rate: string;
  change_1d_pct: string | null;
  change_1m_pct: string | null;
  change_3m_pct: string | null;
  volume: number | null;
  range_1y: WindowPeakTrough | null;
  range_5y: WindowPeakTrough | null;
  range_all: WindowPeakTrough | null;
  ema_25: string | null;
  ema_50: string | null;
  ema_100: string | null;
  ema_200: string | null;
  kama: string | null;
  in_accumulation_zone: boolean;
  accumulation_reasons: string[];
  target_buy_usd: string | null;
  sparkline_usd: string[];
  fundamentals: FundamentalSnapshot;
  recent_news: NewsHeadline[];
}

export interface AdvisorOpinion {
  advisor_name: string;
  role_subtitle: string;
  provider: string;
  tools_used: string[];
  stance_short_term: string;
  stance_long_term: string;
  confidence: string;
  current_state_summary: string;
  short_term_view: string;
  long_term_view: string;
  key_points: string[];
  risks: string[];
  research_memo: string | null;
}

export interface CouncilConsensus {
  alignment: string;
  alignment_label: string;
  joint_short_term_verdict: string;
  joint_long_term_verdict: string;
  agreements: string[];
  disagreements: string[];
  suggested_action_plan: string;
  final_decision_reminder: string;
}

export interface CouncilAnalyzeResponse {
  analyzed_at: string;
  dossier: StockDossier;
  portfolio_context: {
    held_position: Position | null;
    hunter_suggested_qty: string | null;
    hunter_lot_multiplier: string | null;
    hunter_blocked_overpriced: boolean;
    opportunity_fund_ratio: string;
    within_one_third_tolerance: boolean;
  };
  lacin_opinion: AdvisorOpinion;
  dexter_opinion: AdvisorOpinion;
  consensus: CouncilConsensus;
  lacin_evidence: RagHit[];
  deep_dexter_available: boolean;
}

export interface DexterDeepResponse {
  ok: boolean;
  symbol: string;
  provider: string;
  elapsed_ms: number;
  tools_used: string[];
  report_markdown: string;
  error: string | null;
}

export interface CouncilDecisionResponse {
  recorded: boolean;
  decision: string;
  proposal: ProposalRecord | null;
  message: string;
}

async function request<T>(url: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url, {
    headers: { "Content-Type": "application/json", ...(init?.headers ?? {}) },
    ...init,
  });
  const text = await res.text();
  let json: unknown = null;
  try {
    json = text ? JSON.parse(text) : null;
  } catch {
    throw new Error(`HTTP ${res.status}: geçersiz JSON yanıtı`);
  }
  if (!res.ok) {
    const errEnv = json as ApiErrorEnvelope | null;
    const msg = errEnv?.error?.message ?? `HTTP ${res.status} hatası`;
    throw new Error(msg);
  }
  return json as T;
}

export const api = {
  health: () => request<HealthResponse>("/api/v1/health"),
  summary: () => request<PortfolioSummary>("/api/v1/portfolio/summary"),
  positions: () =>
    request<{ as_of: string; annual_usd_inflation_rate: string; positions: Position[] }>(
      "/api/v1/portfolio/positions",
    ),
  fills: () => request<{ fills: FillRow[] }>("/api/v1/ledger/fills"),
  createFill: (payload: Record<string, unknown>) =>
    request<FillRow>("/api/v1/ledger/fills", { method: "POST", body: JSON.stringify(payload) }),
  createCash: (payload: Record<string, unknown>) =>
    request<Record<string, unknown>>("/api/v1/ledger/cash", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  radar: (onlyAcc = false) =>
    request<RadarResponse>(`/api/v1/market/radar?only_accumulation=${onlyAcc}`),
  refreshMarket: () =>
    request<{
      attempted_online: boolean;
      updated_symbols: string[];
      fallback_cache_symbols: string[];
      safe_halt_symbols: string[];
      usd_try_rate: string;
    }>("/api/v1/market/refresh", { method: "POST", body: "{}" }),
  metals: () => request<MetalsResponse>("/api/v1/market/metals"),
  marketPulse: () => request<MarketPulse>("/api/v1/market/pulse"),
  watchlists: () => request<{ items: WatchlistRow[] }>("/api/v1/watchlists"),
  addWatchlist: (payload: Record<string, unknown>) =>
    request<WatchlistRow>("/api/v1/watchlists", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  removeWatchlist: (symbol: string) =>
    request<{ deleted: string }>(`/api/v1/watchlists/${encodeURIComponent(symbol)}`, {
      method: "DELETE",
    }),
  evaluateEngine: () =>
    request<{ generated_count: number; safe_halt_symbols: string[] }>("/api/v1/engine/evaluate", {
      method: "POST",
      body: "{}",
    }),
  hunterPreview: (payload: Record<string, unknown>) =>
    request<HunterBuyResult>("/api/v1/engine/hunter-preview", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  stagedSellPreview: (payload: Record<string, unknown>) =>
    request<StagedSellPreviewResponse>("/api/v1/engine/staged-sell-preview", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  fundAllocator: (payload: Record<string, unknown>) =>
    request<FundAllocatorResponse>("/api/v1/engine/fund-allocator", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  eurobondSplit: (coupon_usd: string) =>
    request<EurobondSplitResponse>("/api/v1/engine/eurobond-split", {
      method: "POST",
      body: JSON.stringify({ coupon_usd }),
    }),
  besStatus: () => request<BesStatusResponse>("/api/v1/bes/status"),
  createBesRebalance: (payload: Record<string, unknown>) =>
    request<Record<string, unknown>>("/api/v1/bes/rebalance", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  proposals: (status = "") =>
    request<{ proposals: ProposalRecord[] }>(
      status ? `/api/v1/proposals?status=${encodeURIComponent(status)}` : "/api/v1/proposals",
    ),
  approveProposal: (uuid: string, psychology_acks: PsychologyCheck[], decision_note: string) =>
    request<ProposalRecord>(`/api/v1/proposals/${encodeURIComponent(uuid)}/approve`, {
      method: "POST",
      body: JSON.stringify({ psychology_acks, decision_note }),
    }),
  rejectProposal: (uuid: string, decision_note: string) =>
    request<ProposalRecord>(`/api/v1/proposals/${encodeURIComponent(uuid)}/reject`, {
      method: "POST",
      body: JSON.stringify({ decision_note }),
    }),
  auditLog: () => request<AuditLogResponse>("/api/v1/audit/log"),
  simulatorRun: (payload: Record<string, unknown>) =>
    request<SimulatorRunResponse>("/api/v1/simulator/run", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  ragSearch: (q: string, limit = 10) =>
    request<RagSearchResponse>(`/api/v1/rag/search?q=${encodeURIComponent(q)}&limit=${limit}`),
  rules: () => request<{ schema_version: string; rules: RuleDefinition[] }>("/api/v1/rules"),
  councilAnalyze: (payload: {
    symbol: string;
    market: string;
    user_question: string;
    model_profile?: string;
  }) =>
    request<CouncilAnalyzeResponse>("/api/v1/council/analyze", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  councilDexterDeep: (payload: {
    symbol: string;
    market: string;
    user_question: string;
    model_profile?: string;
  }) =>
    request<DexterDeepResponse>("/api/v1/council/dexter-deep", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  councilDecide: (payload: Record<string, unknown>) =>
    request<CouncilDecisionResponse>("/api/v1/council/decide", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
};

export function esc(raw: unknown): string {
  return String(raw ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

export function fmtUsd(val: string | null | undefined): string {
  if (val === null || val === undefined || val === "") return "—";
  const n = Number(val);
  if (Number.isNaN(n)) return `$${val}`;
  return new Intl.NumberFormat("tr-TR", {
    style: "currency",
    currency: "USD",
    maximumFractionDigits: Math.abs(n) < 2 ? 4 : 2,
  }).format(n);
}

export function fmtTry(val: string | null | undefined): string {
  if (val === null || val === undefined || val === "") return "—";
  const n = Number(val);
  if (Number.isNaN(n)) return `${val} ₺`;
  return new Intl.NumberFormat("tr-TR", {
    style: "currency",
    currency: "TRY",
    maximumFractionDigits: 2,
  }).format(n);
}

export function fmtPctFromRatio(ratio: string | null | undefined): string {
  if (ratio === null || ratio === undefined || ratio === "") return "—";
  const n = Number(ratio) * 100;
  if (Number.isNaN(n)) return ratio;
  return `%${n.toFixed(2)}`;
}

export function fmtPctDirect(pct: string | null | undefined): string {
  if (pct === null || pct === undefined || pct === "") return "—";
  const n = Number(pct);
  if (Number.isNaN(n)) return `%${pct}`;
  const sign = n > 0 ? "+" : n < 0 ? "-" : "";
  return `${sign}%${Math.abs(n).toFixed(2)}`;
}

export const BUCKET_LABELS: Record<string, string> = {
  DAILY_CASH: "Günlük Nakit",
  EMERGENCY_SHORT: "Acil Fon (Kısa)",
  EMERGENCY_LONG: "Acil Fon (Uzun 3-6 Ay)",
  OPPORTUNITY_FUND: "Yedek Akçe (Fırsat Fonu)",
  BROKER_CASH: "Aracı Kurum Nakdi",
  BES_CASH: "BES Nakit",
  EUROBOND_COUPON: "Eurobond Kupon",
};

export const ASSET_LABELS: Record<string, string> = {
  BIST_EQUITY: "BIST Hisse",
  FUND: "TEFAS Fon",
  BES: "BES",
  GOLD: "Altın",
  SILVER: "Gümüş",
  PLATINUM: "Platin",
  EUROBOND: "Eurobond",
  CASH: "Nakit",
};

export const PROPOSAL_KIND_LABELS: Record<string, string> = {
  HUNTER_BUY: "Avcı-Toplayıcı Alış",
  STAGED_SELL: "Kademeli Satış",
  BASKET_TRANSFER: "Sepetten Sepete",
  FUND_MONTHLY_ALLOC: "Aylık Fon Dağıtımı",
  BES_REBALANCE: "BES Dağılım Değişikliği",
  METAL_PARITY: "Metal Parite Alarmı",
  EUROBOND_COUPON_SPLIT: "Eurobond Kupon Bölüşümü",
  RESERVE_ALERT: "Yedek Akçe / Denge Uyarısı",
};
