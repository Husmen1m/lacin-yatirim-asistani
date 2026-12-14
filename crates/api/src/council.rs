#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::Utc;
use data::{MarketKind, StockDossier};
use domain::{
    AssetClass, FixedClock, OrderProposal, Position, ProposalKind, ProposalStatus, PsychologyCheck,
    Quantity, Symbol,
};
use engine::{evaluate_hunter_gatherer_buy, HunterBuyInput};
use ledger::PortfolioSummary;
use rag::RagHit;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{ApiError, AppState};

#[derive(Debug, Clone)]
pub struct CouncilConfig {
    pub dexter_proxy_url: String,
    pub dexter_proxy_model: String,
    pub gemini_api_key: Option<String>,
    pub gemini_model: String,
    pub dexter_cli_dir: Option<PathBuf>,
    pub bun_bin: PathBuf,
    pub offline_mode: bool,
}

impl CouncilConfig {
    pub fn discover(offline_mode: bool) -> Self {
        let dotenv_map = parse_dotenv_file(std::path::Path::new(".env"));

        let get_var = |key: &str| -> Option<String> {
            std::env::var(key)
                .ok()
                .filter(|v| !v.trim().is_empty())
                .or_else(|| {
                    dotenv_map
                        .get(key)
                        .cloned()
                        .filter(|v| !v.trim().is_empty())
                })
        };

        let dexter_proxy_url = get_var("DEXTER_PROXY_URL")
            .or_else(|| get_var("OPENAI_BASE_URL"))
            .unwrap_or_else(|| "http://127.0.0.1:8799/v1".to_owned());
        let dexter_proxy_model =
            get_var("OPENAI_MODEL").unwrap_or_else(|| "deepseek-v4.1-flash-free".to_owned());
        let gemini_api_key = get_var("GEMINI_API_KEY");
        let gemini_model =
            get_var("COUNCIL_GEMINI_MODEL").unwrap_or_else(|| "gemini-3-flash-preview".to_owned());

        let dexter_cli_dir = get_var("DEXTER_DIR")
            .map(PathBuf::from)
            .filter(|p| p.join("src/agent/agent.ts").exists() || p.join("SOUL.md").exists());

        let bun_bin = get_var("BUN_BIN")
            .map(PathBuf::from)
            .or_else(find_local_bun_bin)
            .unwrap_or_else(|| PathBuf::from("bun"));

        Self {
            dexter_proxy_url,
            dexter_proxy_model,
            gemini_api_key,
            gemini_model,
            dexter_cli_dir,
            bun_bin,
            offline_mode,
        }
    }
}

fn parse_dotenv_file(path: &std::path::Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Ok(content) = std::fs::read_to_string(path) else {
        return map;
    };
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim().to_owned();
            let val = v.trim().trim_matches('"').trim_matches('\'').to_owned();
            if !key.is_empty() && !val.is_empty() {
                map.insert(key, val);
            }
        }
    }
    map
}

fn find_local_bun_bin() -> Option<PathBuf> {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let p = PathBuf::from(profile).join(".bun/bin/bun.exe");
        if p.exists() {
            return Some(p);
        }
    }
    None
}

#[derive(Debug, Deserialize)]
pub struct CouncilAnalyzeRequest {
    pub symbol: String,
    #[serde(default = "default_market")]
    pub market: MarketKind,
    #[serde(default)]
    pub user_question: String,
    #[serde(default = "default_model_profile")]
    pub model_profile: String, // "auto" | "pro" | "dexter-proxy"
}

fn default_market() -> MarketKind {
    MarketKind::Auto
}

fn default_model_profile() -> String {
    "auto".to_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvisorOpinion {
    pub advisor_name: String,
    pub role_subtitle: String,
    pub provider: String,
    pub tools_used: Vec<String>,
    pub stance_short_term: String,
    pub stance_long_term: String,
    pub confidence: String,
    pub current_state_summary: String,
    pub short_term_view: String,
    pub long_term_view: String,
    pub key_points: Vec<String>,
    pub risks: Vec<String>,
    pub research_memo: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CouncilConsensus {
    pub alignment: String,
    pub alignment_label: String,
    pub joint_short_term_verdict: String,
    pub joint_long_term_verdict: String,
    pub agreements: Vec<String>,
    pub disagreements: Vec<String>,
    pub suggested_action_plan: String,
    pub final_decision_reminder: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CouncilPortfolioContext {
    pub held_position: Option<Position>,
    pub hunter_suggested_qty: Option<Decimal>,
    pub hunter_lot_multiplier: Option<Decimal>,
    pub hunter_blocked_overpriced: bool,
    pub opportunity_fund_ratio: Decimal,
    pub within_one_third_tolerance: bool,
}

#[derive(Debug, Serialize)]
pub struct CouncilAnalyzeResponse {
    pub analyzed_at: chrono::DateTime<Utc>,
    pub dossier: StockDossier,
    pub portfolio_context: CouncilPortfolioContext,
    pub lacin_opinion: AdvisorOpinion,
    pub dexter_opinion: AdvisorOpinion,
    pub consensus: CouncilConsensus,
    pub lacin_evidence: Vec<RagHit>,
    pub deep_dexter_available: bool,
}

#[derive(Debug, Deserialize)]
pub struct DexterDeepRequest {
    pub symbol: String,
    #[serde(default = "default_market")]
    pub market: MarketKind,
    #[serde(default)]
    pub user_question: String,
    #[serde(default = "default_model_profile")]
    pub model_profile: String,
}

#[derive(Debug, Serialize)]
pub struct DexterDeepResponse {
    pub ok: bool,
    pub symbol: String,
    pub provider: String,
    pub elapsed_ms: u64,
    pub tools_used: Vec<String>,
    pub report_markdown: String,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CouncilDecisionRequest {
    pub symbol: String,
    pub decision: String, // CREATE_BUY_PROPOSAL | CREATE_SELL_PROPOSAL | WATCHLIST_HOLD | PASS
    pub suggested_qty: Option<Decimal>,
    pub suggested_amount_usd: Option<Decimal>,
    pub rationale: String,
    #[serde(default)]
    pub lacin_stance: String,
    #[serde(default)]
    pub dexter_stance: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Serialize)]
pub struct CouncilDecisionResponse {
    pub recorded: bool,
    pub decision: String,
    pub proposal: Option<store::ProposalRecord>,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct LlmAdvisorPayload {
    stance_short_term: String,
    stance_long_term: String,
    confidence: String,
    current_state_summary: String,
    short_term_view: String,
    long_term_view: String,
    #[serde(default)]
    key_points: Vec<String>,
    #[serde(default)]
    risks: Vec<String>,
    #[serde(default)]
    full_research_memo: Option<String>,
}

pub async fn handle_council_analyze(
    state: &AppState,
    req: CouncilAnalyzeRequest,
) -> Result<CouncilAnalyzeResponse, ApiError> {
    let raw_sym = req.symbol.trim();
    if raw_sym.is_empty() {
        return Err(ApiError::validation(
            "Hisse sembolü boş olamaz (örn. hisse kodu girin).",
        ));
    }
    let _ = Symbol::new(raw_sym.trim_end_matches(".IS"))?;

    let now = Utc::now();
    let as_of = now.date_naive();

    // 1. Live + cached multi-year USD technical, fundamental & news dossier
    let dossier = state
        .market
        .fetch_stock_dossier(&state.store, raw_sym, req.market, as_of)
        .await?;

    if dossier.close_usd <= Decimal::ZERO && dossier.sparkline_usd.is_empty() {
        return Err(ApiError::not_found(format!(
            "'{}' sembolü için güncel piyasa verisi bulunamadı. Lütfen geçerli bir BIST veya ABD hisse kodu girin.",
            dossier.symbol
        )));
    }

    // 2. Portfolio context (held position, real cost, 1/3 balance, Avcı-Toplayıcı calculation)
    let (mut px_map, fx) = crate::load_price_map(&state.store).await?;
    let active_fx = if dossier.usd_try_rate > Decimal::ZERO {
        dossier.usd_try_rate
    } else {
        fx
    };
    if dossier.close_usd > Decimal::ZERO {
        if let Ok(s) = Symbol::new(&dossier.symbol) {
            px_map.insert(s, dossier.close_usd);
        }
    }
    let ledger = state.store.load_ledger().await?;
    let positions = ledger.derive_positions(
        as_of,
        &px_map,
        state.config.valuation.annual_usd_inflation_rate,
    )?;
    let held_position = positions
        .into_iter()
        .find(|p| p.symbol.as_str() == dossier.symbol && !p.quantity.is_zero());

    let summary: PortfolioSummary = ledger.portfolio_summary(
        ledger::SummaryParams {
            as_of,
            usd_try_rate: active_fx,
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
    let within_tol = (summary.one_third_buckets.equity_and_funds_ratio
        - state.config.allocation_one_third.equity_and_funds_target)
        .abs()
        <= tol
        && (summary.one_third_buckets.real_assets_ratio
            - state.config.allocation_one_third.real_assets_target)
            .abs()
            <= tol;

    let watchlists = state.store.list_watchlists().await?;
    let wl_entry = watchlists.iter().find(|w| w.symbol == dossier.symbol);
    let clock = FixedClock::new(now);

    let (hunter_qty, hunter_mult, hunter_blocked) = if let (Some(target), Some(base_qty)) = (
        dossier.target_buy_usd.or(dossier.ema_200),
        wl_entry.and_then(|w| w.base_monthly_qty),
    ) {
        if dossier.close_usd > Decimal::ZERO && target > Decimal::ZERO && base_qty > Decimal::ZERO {
            if let (Ok(sym), Ok(q)) = (
                Symbol::new(&dossier.symbol),
                Quantity::new_positive(base_qty),
            ) {
                match evaluate_hunter_gatherer_buy(
                    &HunterBuyInput {
                        symbol: sym,
                        asset_class: AssetClass::BistEquity,
                        current_usd: dossier.close_usd,
                        target_buy_usd: target,
                        base_monthly_qty: q,
                    },
                    &state.catalog,
                    &clock,
                    format!("council-hg-{}", Uuid::new_v4()),
                ) {
                    Ok(res) => (
                        Some(res.suggested_qty.value()),
                        Some(res.lot_multiplier),
                        res.blocked_overpriced,
                    ),
                    Err(_) => (None, None, false),
                }
            } else {
                (None, None, false)
            }
        } else {
            (None, None, false)
        }
    } else {
        (None, None, false)
    };

    let portfolio_context = CouncilPortfolioContext {
        held_position: held_position.clone(),
        hunter_suggested_qty: hunter_qty,
        hunter_lot_multiplier: hunter_mult,
        hunter_blocked_overpriced: hunter_blocked,
        opportunity_fund_ratio: summary.one_third_buckets.opportunity_fund_ratio,
        within_one_third_tolerance: within_tol,
    };

    // 3. Evaluate strictly on Laçin's rules & live stock data (no video transcript clips)
    let lacin_evidence: Vec<RagHit> = Vec::new();

    // 4. Build shared ground-truth briefing (live prices, full financials, live news, portfolio context)
    let briefing = build_ground_truth_briefing(
        &dossier,
        &portfolio_context,
        &req.user_question,
        &lacin_evidence,
    );

    // 5. Run Laçin (deep-thinking Rust+RAG advisor) AND REAL local Dexter (SOUL.md + dexter_web_search + deep thinking) in parallel!
    let (lacin_opinion, dexter_opinion) = tokio::join!(
        generate_lacin_opinion(
            &state.council,
            &dossier,
            &portfolio_context,
            &briefing,
            &req.model_profile
        ),
        generate_dexter_opinion(
            state,
            &dossier,
            &portfolio_context,
            &briefing,
            &req.user_question,
            &req.model_profile
        ),
    );

    // 6. Synthesize Ortak Karar Masası (Consensus)
    let consensus = build_consensus(
        &dossier,
        &lacin_opinion,
        &dexter_opinion,
        &portfolio_context,
    );

    Ok(CouncilAnalyzeResponse {
        analyzed_at: now,
        dossier,
        portfolio_context,
        lacin_opinion,
        dexter_opinion,
        consensus,
        lacin_evidence,
        deep_dexter_available: state.council.dexter_cli_dir.is_some(),
    })
}

fn build_ground_truth_briefing(
    d: &StockDossier,
    ctx: &CouncilPortfolioContext,
    user_question: &str,
    _evidence: &[RagHit],
) -> String {
    let r1 = d
        .range_1y
        .as_ref()
        .map(|r| {
            format!(
                "Zirve ${}, Dip ${}, Zirveden %{}",
                r.peak_usd, r.trough_usd, r.distance_from_peak_pct
            )
        })
        .unwrap_or_else(|| "Veri yok".to_owned());
    let r5 = d
        .range_5y
        .as_ref()
        .map(|r| {
            format!(
                "Zirve ${}, Dip ${}, Zirveden %{}",
                r.peak_usd, r.trough_usd, r.distance_from_peak_pct
            )
        })
        .unwrap_or_else(|| "Veri yok".to_owned());

    let pos_str = match &ctx.held_position {
        Some(p) => format!(
            "ELDE VAR: {} adet, %3 Reel Ort. Maliyet ${}, Güncel Değer ${:?}, Reel Çarpan {:?}x, Sıfır Maliyet: {}",
            p.quantity.value(),
            p.avg_real_unit_cost_usd,
            p.market_value_usd,
            p.real_multiple,
            p.is_zero_cost
        ),
        None => "ELDE YOK (Portföyde açık pozisyon bulunmuyor)".to_owned(),
    };

    let f = &d.fundamentals;
    let news_text: String = if d.recent_news.is_empty() {
        "Anlık haber akışı çekilemedi.".to_owned()
    } else {
        d.recent_news
            .iter()
            .take(5)
            .map(|n| format!("- [{} | {}] {}", n.published_at, n.publisher, n.title))
            .collect::<Vec<_>>()
            .join("\n")
    };

    format!(
        "HİSSE: {} ({}, Piyasa: {}, Veri Kaynağı: {}, Fiyat Zamanı: {:?})\n\
Şirket: {:?} | Sektör: {:?} / {:?}\n\
Güncel Fiyat: ${} USD ({} {}) | USD/TRY: {} | Günlük Değişim: {:?}% | Hacim: {:?}\n\
1 Aylık Değişim: {:?}% | 3 Aylık Değişim: {:?}%\n\
1Y USD Aralık: {}\n\
5Y USD Aralık: {}\n\
EMA25: {:?} | EMA50: {:?} | EMA100: {:?} | EMA200: {:?} | KAMA: {:?}\n\
Toplama Bölgesi: {} | Sebepler: {:?}\n\
Hedef USD Alım Bandı: {:?} | Avcı-Toplayıcı Öneri: {:?} adet (çarpan {:?}x, pahalı engeli: {})\n\
CANLI TEMEL BİLANÇO & DEĞERLEME: Piyasa Değeri(USD): {:?}, F/K: {:?}, İleri F/K: {:?}, PD/DD: {:?}, FD/FAVÖK: {:?}, Temettü: {:?}%, Net Kâr Marjı: {:?}%, Faaliyet Marjı: {:?}%, ROE: {:?}%, Borç/Özkaynak: {:?}, Gelir Büyümesi: {:?}%, Kâr Büyümesi: {:?}%, Serbest Nakit Akışı(USD): {:?}, Analist Hedef Fiyatı: {:?} ({:?}, {:?} analist)\n\
GÜNCEL HABER BAŞLIKLARI:\n{}\n\
PORTFÖY BAĞLAMI: {} | Yedek Akçe Oranı: %{} | 1/3 Denge Toleransında: {}\n\
KULLANICI SORUSU: {}\n\
LAÇİN VİDEO ALINTILARI:\n{}",
        d.symbol,
        d.yahoo_ticker,
        d.market,
        d.source,
        d.quote_time_utc,
        f.company_name,
        f.sector,
        f.industry,
        d.close_usd,
        d.close_native,
        d.native_currency,
        d.usd_try_rate,
        d.change_1d_pct,
        d.volume,
        d.change_1m_pct,
        d.change_3m_pct,
        r1,
        r5,
        d.ema_25,
        d.ema_50,
        d.ema_100,
        d.ema_200,
        d.kama,
        d.in_accumulation_zone,
        d.accumulation_reasons,
        d.target_buy_usd,
        ctx.hunter_suggested_qty,
        ctx.hunter_lot_multiplier,
        ctx.hunter_blocked_overpriced,
        f.market_cap_usd,
        f.trailing_pe,
        f.forward_pe,
        f.price_to_book,
        f.ev_to_ebitda,
        f.dividend_yield_pct,
        f.profit_margin_pct,
        f.operating_margin_pct,
        f.roe_pct,
        f.debt_to_equity,
        f.revenue_growth_pct,
        f.earnings_growth_pct,
        f.free_cash_flow_usd,
        f.analyst_target_mean,
        f.analyst_recommendation,
        f.analyst_count,
        news_text,
        pos_str,
        (ctx.opportunity_fund_ratio * Decimal::from(100)).round_dp(1),
        ctx.within_one_third_tolerance,
        if user_question.trim().is_empty() {
            "Bu hissenin mevcut durumu nedir? Kısa vadede ve uzun vadede alınır mı?"
        } else {
            user_question.trim()
        },
        "Video alıntısı kullanmadan yalnızca bu hissenin canlı verileri ve Laçin'in kuralları üzerinden değerlendir."
    )
}

async fn generate_lacin_opinion(
    cfg: &CouncilConfig,
    dossier: &StockDossier,
    ctx: &CouncilPortfolioContext,
    briefing: &str,
    model_profile: &str,
) -> AdvisorOpinion {
    let system_prompt = "\
Sen 'Laçin Asistanı'sın (Laçin Arıkan'ın 481 videoluk Yol A stratejisi ve 26 kuralına sadık kişisel portföy danışmanı).\n\
İlkelerin:\n\
- Dolar bazlı değerleme (R-04-01), yıllık %3 USD enflasyonlu reel maliyet, 5 yıllık döngü (yükseliş-düşüş-yatay) (R-04-03).\n\
- Avcı-Toplayıcı kademeli alış (R-05-01): Hedefin altında kademeli topla, +%30 üstünde FOMO ile alma, tek seferde büyük para basma (R-01-03).\n\
- Kısa vade (<1 yıl) spekülatif ve duygusaldır (R-01-01, R-01-02); kısa vade yorumunda güncel haber + teknik/momentum görünümünü ver ama FOMO ve kısa vade riskini açıkça uyar.\n\
- Kademeli satış (%10/%15/%20/%25) & Sıfır Maliyet (R-06-01, R-06-02) ve 1/3 sepet dengesi + %25+ yedek akçe (R-02-02, R-03-02).\n\
- ASLA veri uydurma; yalnızca sana verilen güncel canlı piyasa, bilanço, haber ve kural verilerini derin analiz et.\n\
YANITINI YALNIZCA GEÇERLİ BİR JSON NESNESİ OLARAK VER (başka metin veya markdown ekleme):\n\
{\n\
  \"stance_short_term\": \"UZAK_DUR\" | \"BEKLE\" | \"TEMKINLI_IZLE\" | \"FIRSAT_KADEME\",\n\
  \"stance_long_term\": \"KADEMELI_TOPLA\" | \"TUT\" | \"KADEMELI_SAT\" | \"BEKLE\" | \"UZAK_DUR\",\n\
  \"confidence\": \"YUKSEK\" | \"ORTA\" | \"DUSUK\",\n\
  \"current_state_summary\": \"3 cümle Türkçe mevcut dolar bazlı durum ve son haber özeti\",\n\
  \"short_term_view\": \"2-3 cümle kısa vade görünümü + FOMO/risk uyarısı\",\n\
  \"long_term_view\": \"2-3 cümle 5+ yıllık döngü ve kademeli strateji görünümü\",\n\
  \"key_points\": [\"kural ID'li ve canlı rakamlı 3-4 madde\"],\n\
  \"risks\": [\"2-3 somut risk\"]\n\
}";

    let mut tools = vec!["rust_26_rules".to_owned()];
    if dossier.source == "yahoo-live" {
        tools.push("yahoo_live_5y_usd".to_owned());
    }
    if !dossier.recent_news.is_empty() {
        tools.push("live_news_feed".to_owned());
    }

    if let Some((provider, raw)) =
        call_council_llm(cfg, system_prompt, briefing, model_profile).await
    {
        if let Some(parsed) = parse_llm_advisor_json(&raw) {
            return AdvisorOpinion {
                advisor_name: "Laçin Asistanı".to_owned(),
                role_subtitle: "Laçin Yatırım Asistanı Kriterleri · Dolar Bazlı Döngü & Kademeli Strateji"
                    .to_owned(),
                provider,
                tools_used: tools,
                stance_short_term: parsed.stance_short_term,
                stance_long_term: parsed.stance_long_term,
                confidence: parsed.confidence,
                current_state_summary: parsed.current_state_summary,
                short_term_view: parsed.short_term_view,
                long_term_view: parsed.long_term_view,
                key_points: parsed.key_points,
                risks: parsed.risks,
                research_memo: None,
            };
        }
    }

    deterministic_lacin_fallback(dossier, ctx)
}

async fn generate_dexter_opinion(
    state: &AppState,
    dossier: &StockDossier,
    ctx: &CouncilPortfolioContext,
    briefing: &str,
    user_question: &str,
    model_profile: &str,
) -> AdvisorOpinion {
    // 1) PRIMARY PATH: Invoke REAL local Dexter runner (SOUL.md + Dexter's duckDuckGoSearch + live financials + deep thinking)!
    if !state.council.offline_mode && state.council.dexter_cli_dir.is_some() {
        if let Some(opinion) =
            run_real_local_dexter_opinion(state, dossier, briefing, user_question, model_profile)
                .await
        {
            return opinion;
        }
    }

    // 2) Secondary fallback if local Dexter runner unavailable/failed: direct LLM with Buffett/Munger prompt + live financials & news
    let system_prompt = "\
Sen 'Dexter'sın (Warren Buffett ve Charlie Munger felsefesine dayanan bağımsız derin finansal araştırma ajanı).\n\
İlkelerin (SOUL.md):\n\
- 'Price is what you pay, value is what you get': Sadece grafikte ucuz görünmesi yetmez; iş kalitesi, kârlılık, borçluluk, serbest nakit akışı ve güvenlik marjı şarttır.\n\
- Değer tuzağı (value trap) ile kaliteli bileşik getiri (quality compounder) arasındaki farkı net söyle.\n\
- 'Invert, always invert': Önce 'bu yatırım neden başarısız olabilir?' sorusunu sor.\n\
- Eksik bilanço verisi varsa dürüstçe belirt, kesinlikle sayı uydurma.\n\
YANITINI YALNIZCA GEÇERLİ BİR JSON NESNESİ OLARAK VER (başka metin veya markdown ekleme):\n\
{\n\
  \"stance_short_term\": \"UZAK_DUR\" | \"BEKLE\" | \"TEMKINLI_IZLE\" | \"FIRSAT_KADEME\",\n\
  \"stance_long_term\": \"KADEMELI_TOPLA\" | \"TUT\" | \"KADEMELI_SAT\" | \"BEKLE\" | \"UZAK_DUR\",\n\
  \"confidence\": \"YUKSEK\" | \"ORTA\" | \"DUSUK\",\n\
  \"current_state_summary\": \"3 cümle iş kalitesi, bilanço ve değerleme özeti\",\n\
  \"short_term_view\": \"2-3 cümle kısa vade oylama makinesi / katalizör / değerleme riski\",\n\
  \"long_term_view\": \"2-3 cümle uzun vade güvenlik marjı, rekabet avantajı ve değer tuzağı testi\",\n\
  \"key_points\": [\"3-4 somut temel/değerleme maddesi\"],\n\
  \"risks\": [\"2-3 inversiyon riski (neden başarısız olabilir?)\"]\n\
}";

    if let Some((provider, raw)) =
        call_council_llm(&state.council, system_prompt, briefing, model_profile).await
    {
        if let Some(parsed) = parse_llm_advisor_json(&raw) {
            return AdvisorOpinion {
                advisor_name: "Dexter Asistanı".to_owned(),
                role_subtitle: "Buffett/Munger Temel Değerleme & İnversiyon".to_owned(),
                provider,
                tools_used: vec![
                    "yahoo_live_financials".to_owned(),
                    "live_news_feed".to_owned(),
                ],
                stance_short_term: parsed.stance_short_term,
                stance_long_term: parsed.stance_long_term,
                confidence: parsed.confidence,
                current_state_summary: parsed.current_state_summary,
                short_term_view: parsed.short_term_view,
                long_term_view: parsed.long_term_view,
                key_points: parsed.key_points,
                risks: parsed.risks,
                research_memo: parsed.full_research_memo,
            };
        }
    }

    deterministic_dexter_fallback(dossier, ctx)
}

async fn run_real_local_dexter_opinion(
    state: &AppState,
    dossier: &StockDossier,
    briefing: &str,
    user_question: &str,
    model_profile: &str,
) -> Option<AdvisorOpinion> {
    let dexter_dir = state.council.dexter_cli_dir.as_ref()?;
    let script = PathBuf::from("tools/council/run_dexter_deep.mjs");
    if !script.exists() {
        return None;
    }

    let mut cmd = tokio::process::Command::new(&state.council.bun_bin);
    cmd.kill_on_drop(true);
    cmd.arg("run")
        .arg(&script)
        .env("DEXTER_DIR", dexter_dir)
        .env("COUNCIL_SYMBOL", &dossier.symbol)
        .env("COUNCIL_MARKET", &dossier.market)
        .env("COUNCIL_QUESTION", user_question.trim())
        .env("COUNCIL_BRIEFING", briefing)
        .env("DEXTER_DEEP_MODEL", model_profile)
        .env("DEXTER_PROXY_URL", &state.council.dexter_proxy_url)
        .env("OPENAI_MODEL", &state.council.dexter_proxy_model);

    if let Some(ref gkey) = state.council.gemini_api_key {
        cmd.env("GOOGLE_API_KEY", gkey);
        cmd.env("GEMINI_API_KEY", gkey);
    }

    let out = tokio::time::timeout(Duration::from_secs(45), cmd.output())
        .await
        .ok()?
        .ok()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let s = stdout.find("__DEXTER_JSON__")?;
    let e = stdout.rfind("__END_DEXTER_JSON__")?;
    if e <= s {
        return None;
    }
    let json_slice = &stdout[s + "__DEXTER_JSON__".len()..e];
    let v: serde_json::Value = serde_json::from_str(json_slice).ok()?;
    if !v.get("ok").and_then(|b| b.as_bool()).unwrap_or(false) {
        return None;
    }
    let provider = v
        .get("provider")
        .and_then(|x| x.as_str())
        .unwrap_or("Gerçek Dexter")
        .to_owned();
    let mut tools_used: Vec<String> = v
        .get("tools_used")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(ToOwned::to_owned))
                .collect()
        })
        .unwrap_or_default();
    if dossier.source == "yahoo-live" {
        tools_used.push("yahoo_live_financials".to_owned());
    }
    if !dossier.recent_news.is_empty() {
        tools_used.push("live_news_feed".to_owned());
    }

    let structured_val = v.get("structured")?;
    let parsed: LlmAdvisorPayload = serde_json::from_value(structured_val.clone()).ok()?;
    let memo = v
        .get("report_markdown")
        .and_then(|x| x.as_str())
        .map(ToOwned::to_owned)
        .or(parsed.full_research_memo);

    Some(AdvisorOpinion {
        advisor_name: "Dexter Asistanı".to_owned(),
        role_subtitle: "Gerçek Yerel Dexter (SOUL.md + Canlı Web + Temel Değerleme)".to_owned(),
        provider,
        tools_used,
        stance_short_term: parsed.stance_short_term,
        stance_long_term: parsed.stance_long_term,
        confidence: parsed.confidence,
        current_state_summary: parsed.current_state_summary,
        short_term_view: parsed.short_term_view,
        long_term_view: parsed.long_term_view,
        key_points: parsed.key_points,
        risks: parsed.risks,
        research_memo: memo,
    })
}

async fn call_council_llm(
    cfg: &CouncilConfig,
    system_prompt: &str,
    user_prompt: &str,
    model_profile: &str,
) -> Option<(String, String)> {
    if cfg.offline_mode {
        return None;
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .ok()?;

    // 1) Try local dexter-proxy (OpenCode DeepSeek) when running
    if model_profile == "dexter-proxy" || model_profile == "auto" {
        let proxy_url = format!(
            "{}/chat/completions",
            cfg.dexter_proxy_url.trim_end_matches('/')
        );
        let proxy_body = serde_json::json!({
            "model": cfg.dexter_proxy_model,
            "temperature": 0.2,
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_prompt }
            ]
        });
        if let Ok(resp) = client
            .post(&proxy_url)
            .header("Authorization", "Bearer local")
            .json(&proxy_body)
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<serde_json::Value>().await {
                    if let Some(txt) = val
                        .get("choices")
                        .and_then(|c| c.get(0))
                        .and_then(|c| c.get("message"))
                        .and_then(|m| m.get("content"))
                        .and_then(|c| c.as_str())
                    {
                        if !txt.trim().is_empty() {
                            return Some((
                                format!("dexter-proxy ({})", cfg.dexter_proxy_model),
                                txt.to_owned(),
                            ));
                        }
                    }
                }
            }
        }
    }

    // 2) Google Gemini API with deep thinkingConfig (4096 reasoning tokens)
    let api_key = cfg.gemini_api_key.as_deref()?;
    let gemini_body = serde_json::json!({
        "system_instruction": {
            "parts": [{ "text": system_prompt }]
        },
        "contents": [{
            "role": "user",
            "parts": [{ "text": user_prompt }]
        }],
        "generationConfig": {
            "temperature": 0.2,
            "responseMimeType": "application/json",
            "thinkingConfig": { "thinkingBudget": 4096 }
        }
    });

    let mut candidate_models: Vec<&str> = Vec::new();
    if model_profile == "pro" {
        candidate_models.push("gemini-3.1-pro-preview");
    }
    candidate_models.push(cfg.gemini_model.as_str());
    for fb in ["gemini-3-flash-preview", "gemini-3.1-flash-lite-preview"] {
        if !candidate_models.contains(&fb) {
            candidate_models.push(fb);
        }
    }

    for model_name in candidate_models {
        let gemini_url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model_name}:generateContent"
        );
        let Ok(resp) = client
            .post(&gemini_url)
            .header("x-goog-api-key", api_key)
            .json(&gemini_body)
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(val) = resp.json::<serde_json::Value>().await else {
            continue;
        };
        if let Some(parts) = val
            .get("candidates")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(|p| p.as_array())
        {
            let txt: String = parts
                .iter()
                .filter(|p| !p.get("thought").and_then(|b| b.as_bool()).unwrap_or(false))
                .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join("\n");
            if !txt.trim().is_empty() {
                return Some((format!("gemini ({model_name} · Derin Düşünme)"), txt));
            }
        }
    }
    None
}

fn parse_llm_advisor_json(raw: &str) -> Option<LlmAdvisorPayload> {
    let trimmed = raw.trim();
    if let Ok(v) = serde_json::from_str::<LlmAdvisorPayload>(trimmed) {
        return Some(v);
    }
    let start = trimmed.find('{')?;
    let end = trimmed.rfind('}')?;
    if end > start {
        return serde_json::from_str::<LlmAdvisorPayload>(&trimmed[start..=end]).ok();
    }
    None
}

fn deterministic_lacin_fallback(d: &StockDossier, ctx: &CouncilPortfolioContext) -> AdvisorOpinion {
    let real_mult = ctx.held_position.as_ref().and_then(|p| p.real_multiple);
    let (short_st, long_st, summary_txt) = if ctx.hunter_blocked_overpriced {
        (
            "UZAK_DUR".to_owned(),
            "BEKLE".to_owned(),
            format!(
                "{} güncel ${} fiyatıyla hedef USD alım bandının +%30 üzerinde. R-05-01 kuralı gereği pahalı/hype bölgesinde yeni alış durdurulmuştur.",
                d.symbol, d.close_usd
            ),
        )
    } else if real_mult.is_some_and(|m| m >= Decimal::from(2)) {
        (
            "TEMKINLI_IZLE".to_owned(),
            "KADEMELI_SAT".to_owned(),
            format!(
                "{} pozisyonunda %3 reel USD çarpanı {:?}x seviyesine ulaşmış durumda. R-06-01/02 gereği %10/%15/%20/%25 kademeli satış ve Sıfır Maliyet planı değerlendirilmelidir.",
                d.symbol, real_mult
            ),
        )
    } else if d.in_accumulation_zone {
        (
            "TEMKINLI_IZLE".to_owned(),
            "KADEMELI_TOPLA".to_owned(),
            format!(
                "{} güncel ${} USD fiyatıyla 5 yıllık dolar bazlı grafikte Toplama Bölgesi kriterlerini karşılıyor ({}).",
                d.symbol,
                d.close_usd,
                d.accumulation_reasons.join("; ")
            ),
        )
    } else {
        (
            "BEKLE".to_owned(),
            "TUT".to_owned(),
            format!(
                "{} güncel ${} USD fiyatıyla ne derin toplama bandında ne de aşırı kâr realizasyonu eşiğinde; disiplinli izleme modunda.",
                d.symbol, d.close_usd
            ),
        )
    };

    AdvisorOpinion {
        advisor_name: "Laçin Asistanı".to_owned(),
        role_subtitle: "Yol A Döngü, Dolar Bazlı Teknik & 26 Kural".to_owned(),
        provider: "deterministic-rust-engine".to_owned(),
        tools_used: vec!["rust_26_rules".to_owned(), "fts5_481_videos".to_owned()],
        stance_short_term: short_st,
        stance_long_term: long_st,
        confidence: "YUKSEK".to_owned(),
        current_state_summary: summary_txt,
        short_term_view: "R-01-01 ve R-01-02 gereği 1 yıl altı kısa vadeli işlemler yüksek duygusal hata ve FOMO riski taşır; kısa vadeli sıçrama kovalamak yerine dolar bazlı bant takibi esastır.".to_owned(),
        long_term_view: if d.in_accumulation_zone {
            "5+ yıllık vade ve kademeli Avcı-Toplayıcı stratejisiyle (R-05-01) tek seferde değil, aylık/kademeli parçalarla toplama için uygun bölgede.".to_owned()
        } else {
            "5+ yıllık döngüde yeni agresif giriş için 5Y zirveden anlamlı iskonto veya EMA200/KAMA altı geri çekilme beklenmelidir (R-04-03).".to_owned()
        },
        key_points: vec![
            format!("Güncel USD fiyatı: ${} ({} {})", d.close_usd, d.close_native, d.native_currency),
            format!("Toplama Bölgesi durumu: {}", if d.in_accumulation_zone { "EVET" } else { "HAYIR" }),
            format!("Yedek Akçe (Fırsat Fonu) oranı: %{}", (ctx.opportunity_fund_ratio * Decimal::from(100)).round_dp(1)),
        ],
        risks: vec![
            "R-01-03: Tek seferde tek varlığa büyük sermaye koyma yasağı.".to_owned(),
            "R-04-01: TL nominal getiri yanılsamasına karşı yıllık %3 USD enflasyon eşiği unutulmamalıdır.".to_owned(),
        ],
        research_memo: None,
    }
}

fn deterministic_dexter_fallback(
    d: &StockDossier,
    _ctx: &CouncilPortfolioContext,
) -> AdvisorOpinion {
    let f = &d.fundamentals;
    let cheap_pe = f
        .trailing_pe
        .is_some_and(|pe| pe > Decimal::ZERO && pe <= Decimal::from(14));
    let pricey_pe = f.trailing_pe.is_some_and(|pe| pe > Decimal::from(30));
    let strong_roe = f.roe_pct.is_some_and(|r| r >= Decimal::from(15));

    let (short_st, long_st) = if pricey_pe {
        ("UZAK_DUR".to_owned(), "BEKLE".to_owned())
    } else if cheap_pe && strong_roe {
        ("TEMKINLI_IZLE".to_owned(), "KADEMELI_TOPLA".to_owned())
    } else if d.in_accumulation_zone {
        ("BEKLE".to_owned(), "KADEMELI_TOPLA".to_owned())
    } else {
        ("BEKLE".to_owned(), "TUT".to_owned())
    };

    AdvisorOpinion {
        advisor_name: "Dexter Asistanı".to_owned(),
        role_subtitle: "Buffett/Munger Temel Değerleme & İnversiyon".to_owned(),
        provider: "deterministic-valuation-fallback".to_owned(),
        tools_used: vec!["valuation_rules".to_owned()],
        stance_short_term: short_st,
        stance_long_term: long_st,
        confidence: if f.trailing_pe.is_some() {
            "ORTA".to_owned()
        } else {
            "DUSUK".to_owned()
        },
        current_state_summary: format!(
            "{} için mevcut değerleme özeti: F/K {:?}, PD/DD {:?}, ROE {:?}%, Borç/Özkaynak {:?}. ({})",
            d.symbol, f.trailing_pe, f.price_to_book, f.roe_pct, f.debt_to_equity, f.data_note
        ),
        short_term_view: "Kısa vadede piyasa bir oylama makinesidir; makro faiz, kur ve bilanço sürprizleri fiyatı içsel değerden uzağa itebilir.".to_owned(),
        long_term_view: "Uzun vadede belirleyici olan serbest nakit akışı, özsermaye kârlılığı (ROE) ve borç sürdürülebilirliğidir. Fiyat düşüşü yalnızca bilanço bozulmadıysa güvenlik marjıdır.".to_owned(),
        key_points: vec![
            format!("Sektör / Endüstri: {:?} / {:?}", f.sector, f.industry),
            format!("5Y USD zirveden uzaklık: {:?}%", d.range_5y.as_ref().map(|r| r.distance_from_peak_pct)),
        ],
        risks: vec![
            "İnversiyon Riski #1: Düşük fiyat/çarpan, yapısal marj erimesi kaynaklı bir değer tuzağı olabilir.".to_owned(),
            "İnversiyon Riski #2: Yüksek borçluluk veya negatif serbest nakit akışı döngü dibinde sermayeyi eritebilir.".to_owned(),
        ],
        research_memo: None,
    }
}

fn stance_rank(s: &str) -> i32 {
    match s {
        "KADEMELI_TOPLA" | "FIRSAT_KADEME" => 2,
        "TUT" | "TEMKINLI_IZLE" => 1,
        "BEKLE" => 0,
        "KADEMELI_SAT" => -1,
        "UZAK_DUR" => -2,
        _ => 0,
    }
}

fn build_consensus(
    d: &StockDossier,
    lacin: &AdvisorOpinion,
    dexter: &AdvisorOpinion,
    ctx: &CouncilPortfolioContext,
) -> CouncilConsensus {
    let diff_long =
        (stance_rank(&lacin.stance_long_term) - stance_rank(&dexter.stance_long_term)).abs();
    let (alignment, alignment_label) =
        if lacin.stance_long_term == "UZAK_DUR" && dexter.stance_long_term == "UZAK_DUR" {
            (
                "UZAK_DUR".to_owned(),
                "UZAK DUR (İki Analist de Alım Önermiyor)".to_owned(),
            )
        } else if (lacin.stance_long_term == "UZAK_DUR" || dexter.stance_long_term == "UZAK_DUR")
            && diff_long <= 1
        {
            (
                "UZAK_DUR".to_owned(),
                "TEMKİNLİ / UZAK DUR (Alım Önerilmiyor)".to_owned(),
            )
        } else if lacin.stance_long_term == dexter.stance_long_term {
            (
                "TAM_UZLASI".to_owned(),
                "TAM UZLAŞI (İki Analist Aynı Yönde)".to_owned(),
            )
        } else if diff_long <= 1 {
            (
                "KISMI_UZLASI".to_owned(),
                "KISMİ UZLAŞI (Yakın Görüş, Temkinli Adım)".to_owned(),
            )
        } else {
            (
                "GORUS_AYRILIGI".to_owned(),
                "GÖRÜŞ AYRILIĞI (Ek İnceleme Önerilir)".to_owned(),
            )
        };

    let mut agreements = Vec::new();
    let mut disagreements = Vec::new();

    if lacin.stance_short_term == dexter.stance_short_term {
        agreements.push(format!(
            "Kısa vadede her iki analist de '{}' duruşunda birleşiyor.",
            lacin.stance_short_term
        ));
    } else {
        disagreements.push(format!(
            "Kısa vade ayrışması: Laçin '{}' derken Dexter '{}' diyor.",
            lacin.stance_short_term, dexter.stance_short_term
        ));
    }

    if lacin.stance_long_term == dexter.stance_long_term {
        agreements.push(format!(
            "Uzun vadede (5+ yıl) ortak karar: '{}'.",
            lacin.stance_long_term
        ));
    } else {
        disagreements.push(format!(
            "Uzun vade ayrışması: Laçin (döngü/teknik) '{}' derken Dexter (temel değerleme) '{}' diyor.",
            lacin.stance_long_term, dexter.stance_long_term
        ));
    }

    if d.in_accumulation_zone {
        agreements.push(format!(
            "{} dolar bazlı 5Y grafikte iskontolu toplama kriterlerini karşılıyor.",
            d.symbol
        ));
    }
    if ctx.hunter_blocked_overpriced {
        agreements.push(
            "Hedef USD bandının +%30 üzeri kati FOMO engeline takılıyor (R-05-01).".to_owned(),
        );
    }

    let joint_short_term_verdict = if stance_rank(&lacin.stance_short_term) <= 0
        || stance_rank(&dexter.stance_short_term) <= 0
    {
        format!(
            "Kısa Vadede Temkinli Ol ({} / {}) — FOMO ile tek seferde giriş yapma.",
            lacin.stance_short_term, dexter.stance_short_term
        )
    } else {
        format!(
            "Kısa Vadede Kontrollü İzleme ({} / {})",
            lacin.stance_short_term, dexter.stance_short_term
        )
    };

    let joint_long_term_verdict = if lacin.stance_long_term == "KADEMELI_TOPLA"
        && dexter.stance_long_term == "KADEMELI_TOPLA"
    {
        "Uzun Vade (5+ Yıl): KADEMELİ TOPLAMA İÇİN UYGUN (Hem döngü hem temel destekli)".to_owned()
    } else if lacin.stance_long_term == "KADEMELI_SAT" || dexter.stance_long_term == "KADEMELI_SAT"
    {
        "Uzun Vade: KADEMELİ KÂR REALİZASYONU & SIFIR MALİYET DEĞERLENDİRMESİ".to_owned()
    } else if diff_long >= 2 {
        "Uzun Vade: BEKLE & DERİN ARAŞTIRMA YAP (Döngü ucuzluğu ile temel kalite arasında ayrışma var)"
            .to_owned()
    } else {
        format!(
            "Uzun Vade: {} / {} — Küçük kademeli izleme veya sabırlı bekleme.",
            lacin.stance_long_term, dexter.stance_long_term
        )
    };

    let mult_str = ctx
        .hunter_lot_multiplier
        .map(|m| format!("{m}x"))
        .unwrap_or_else(|| "1x".to_owned());

    let suggested_action_plan = if alignment == "UZAK_DUR" {
        "İki analist de mevcut koşullarda alım önermiyor. Aşırı değerleme veya risk sinyalleri nedeniyle beklemek daha güvenli."
            .to_owned()
    } else if lacin.stance_long_term == "KADEMELI_TOPLA"
        && dexter.stance_long_term == "KADEMELI_TOPLA"
    {
        match ctx.hunter_suggested_qty {
            Some(q) if q > Decimal::ZERO => format!(
                "İki analist de uzun vade kademeli toplamada uzlaştı. Avcı-Toplayıcı motoru {} adet (çarpan {}) öneriyor. İsterseniz aşağıdan tek tıkla Onay Kutusuna teklif oluşturabilirsiniz.",
                q, mult_str
            ),
            _ => "İki analist de uzun vade kademeli toplamada uzlaştı. Bütçenizin küçük bir kademesiyle Onay Kutusuna teklif oluşturabilirsiniz.".to_owned(),
        }
    } else if diff_long >= 2 {
        "İki analist arasında görüş ayrılığı var. Dexter'ın tam araştırma raporunu ve risk maddelerini okuyup acele etmeden karar verin.".to_owned()
    } else {
        "Mevcut fiyatlarda acele etmeden izleme listesinde tutabilir veya kendi hedef USD bandınızı bekleyebilirsiniz.".to_owned()
    };

    CouncilConsensus {
        alignment,
        alignment_label,
        joint_short_term_verdict,
        joint_long_term_verdict,
        agreements,
        disagreements,
        suggested_action_plan,
        final_decision_reminder:
            "Son karar her zaman sizindir. Hiçbir otomatik broker emri gönderilmez; seçtiğiniz aksiyon yalnızca Onay Kutusu ve SHA-256 audit_log'a işlenir."
                .to_owned(),
    }
}

pub async fn handle_dexter_deep(
    state: &AppState,
    req: DexterDeepRequest,
) -> Result<DexterDeepResponse, ApiError> {
    let symbol = req.symbol.trim().to_uppercase();
    if symbol.is_empty() {
        return Err(ApiError::validation("Sembol boş olamaz."));
    }
    let _ = Symbol::new(symbol.trim_end_matches(".IS"))?;

    if state.council.offline_mode {
        return Ok(DexterDeepResponse {
            ok: false,
            symbol,
            provider: "local-dexter-offline".to_owned(),
            elapsed_ms: 0,
            tools_used: Vec::new(),
            report_markdown: String::new(),
            error: Some(
                "Çevrimdışı (--offline) modda yerel Dexter web araması devre dışıdır.".to_owned(),
            ),
        });
    }

    let safe_model_profile = match req.model_profile.trim() {
        "pro" => "pro",
        "dexter-proxy" => "dexter-proxy",
        _ => "auto",
    };

    let Some(ref dexter_dir) = state.council.dexter_cli_dir else {
        return Ok(DexterDeepResponse {
            ok: false,
            symbol,
            provider: "local-dexter".to_owned(),
            elapsed_ms: 0,
            tools_used: Vec::new(),
            report_markdown: String::new(),
            error: Some(
                "Yerel Dexter dizini bulunamadı. DEXTER_DIR ortam değişkenini ayarlayın."
                    .to_owned(),
            ),
        });
    };

    let script = PathBuf::from("tools/council/run_dexter_deep.mjs");
    if !script.exists() {
        return Err(ApiError::validation(
            "tools/council/run_dexter_deep.mjs dosyası bulunamadı.",
        ));
    }

    let market_str = match req.market {
        MarketKind::Auto => "AUTO",
        MarketKind::Bist => "BIST",
        MarketKind::Us => "US",
    };

    let briefing = match state
        .market
        .fetch_stock_dossier(&state.store, &symbol, req.market, Utc::now().date_naive())
        .await
    {
        Ok(d) => format!(
            "Sembol: {} ({}) | Fiyat: ${} ({} {}) | 5Y Zirve Uzaklığı: {:?}% | F/K: {:?} | İleri F/K: {:?} | PD/DD: {:?} | FD/FAVÖK: {:?} | FCF: ${:?}",
            d.symbol,
            d.market,
            d.close_usd,
            d.close_native,
            d.native_currency,
            d.range_5y.as_ref().map(|r| r.distance_from_peak_pct),
            d.fundamentals.trailing_pe,
            d.fundamentals.forward_pe,
            d.fundamentals.price_to_book,
            d.fundamentals.ev_to_ebitda,
            d.fundamentals.free_cash_flow_usd
        ),
        Err(_) => String::new(),
    };

    let started = Instant::now();
    let mut cmd = tokio::process::Command::new(&state.council.bun_bin);
    cmd.kill_on_drop(true);
    cmd.arg("run")
        .arg(&script)
        .env("DEXTER_DIR", dexter_dir)
        .env("COUNCIL_SYMBOL", &symbol)
        .env("COUNCIL_MARKET", market_str)
        .env("COUNCIL_QUESTION", req.user_question.trim())
        .env("COUNCIL_BRIEFING", &briefing)
        .env("DEXTER_DEEP_MODEL", safe_model_profile)
        .env("DEXTER_PROXY_URL", &state.council.dexter_proxy_url)
        .env("OPENAI_MODEL", &state.council.dexter_proxy_model);

    if let Some(ref gkey) = state.council.gemini_api_key {
        cmd.env("GOOGLE_API_KEY", gkey);
        cmd.env("GEMINI_API_KEY", gkey);
    }

    let output_res = tokio::time::timeout(Duration::from_secs(60), cmd.output()).await;
    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    match output_res {
        Err(_) => Ok(DexterDeepResponse {
            ok: false,
            symbol,
            provider: "local-dexter".to_owned(),
            elapsed_ms,
            tools_used: Vec::new(),
            report_markdown: String::new(),
            error: Some("Yerel Dexter derin araştırması zaman aşımına uğradı.".to_owned()),
        }),
        Ok(Err(err)) => Ok(DexterDeepResponse {
            ok: false,
            symbol,
            provider: "local-dexter".to_owned(),
            elapsed_ms,
            tools_used: Vec::new(),
            report_markdown: String::new(),
            error: Some(format!("Bun/Dexter başlatılamadı: {err}")),
        }),
        Ok(Ok(out)) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            if let (Some(s), Some(e)) = (
                stdout.find("__DEXTER_JSON__"),
                stdout.rfind("__END_DEXTER_JSON__"),
            ) {
                let json_slice = &stdout[s + "__DEXTER_JSON__".len()..e];
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(json_slice) {
                    let ok = v.get("ok").and_then(|b| b.as_bool()).unwrap_or(false);
                    let provider = v
                        .get("provider")
                        .and_then(|x| x.as_str())
                        .unwrap_or("Gerçek Dexter")
                        .to_owned();
                    let tools_used = v
                        .get("tools_used")
                        .and_then(|a| a.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|x| x.as_str().map(ToOwned::to_owned))
                                .collect()
                        })
                        .unwrap_or_default();
                    let report_markdown = v
                        .get("report_markdown")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_owned();
                    let error = v
                        .get("error")
                        .and_then(|x| x.as_str())
                        .map(ToOwned::to_owned);
                    return Ok(DexterDeepResponse {
                        ok,
                        symbol,
                        provider,
                        elapsed_ms,
                        tools_used,
                        report_markdown,
                        error,
                    });
                }
            }
            Ok(DexterDeepResponse {
                ok: false,
                symbol,
                provider: "local-dexter".to_owned(),
                elapsed_ms,
                tools_used: Vec::new(),
                report_markdown: String::new(),
                error: Some(format!(
                    "Dexter çıktısı ayrıştırılamadı (exit {:?}): {}",
                    out.status.code(),
                    stderr.chars().take(400).collect::<String>()
                )),
            })
        }
    }
}

pub async fn handle_council_decision(
    state: &AppState,
    req: CouncilDecisionRequest,
) -> Result<CouncilDecisionResponse, ApiError> {
    let sym = Symbol::new(req.symbol.trim().trim_end_matches(".IS"))?;
    let decision = req.decision.trim().to_uppercase();

    match decision.as_str() {
        "CREATE_BUY_PROPOSAL" | "CREATE_SELL_PROPOSAL" => {
            let is_buy = decision == "CREATE_BUY_PROPOSAL";
            let kind = if is_buy {
                ProposalKind::HunterBuy
            } else {
                ProposalKind::StagedSell
            };
            let rule_id = if is_buy { "R-05-01" } else { "R-06-01" };
            let evidence = state.catalog.evidence_refs(rule_id).unwrap_or_default();

            let qty = match req.suggested_qty {
                Some(q) if q > Decimal::ZERO => Some(Quantity::new_positive(q)?),
                _ => None,
            };

            let proposal = OrderProposal {
                proposal_id: format!("prop-council-{}", &Uuid::new_v4().to_string()[..8]),
                created_at: Utc::now(),
                status: ProposalStatus::Pending,
                kind,
                symbol: sym.clone(),
                asset_class: AssetClass::BistEquity,
                suggested_qty: qty,
                suggested_amount_usd: req.suggested_amount_usd,
                triggered_rule_ids: vec![rule_id.to_owned()],
                evidence,
                psychology_checks: vec![
                    PsychologyCheck {
                        question: "Laçin (döngü/teknik) ve Dexter (temel/risk) görüşlerini okudum; son kararı kendi irademle veriyorum."
                            .to_owned(),
                        acknowledged: false,
                    },
                    PsychologyCheck {
                        question: "Bu karar 5+ yıllık vademe, bütçeme ve kademeli disiplinime uyuyor mu?"
                            .to_owned(),
                        acknowledged: false,
                    },
                ],
                rationale: format!(
                    "[Asistan Masası Ortak Kararı | Laçin: {} | Dexter: {}] {} {}",
                    req.lacin_stance,
                    req.dexter_stance,
                    req.rationale,
                    if req.note.trim().is_empty() {
                        String::new()
                    } else {
                        format!("(Kullanıcı notu: {})", req.note.trim())
                    }
                ),
            };
            let rec = state
                .store
                .insert_proposal(&proposal, "user-council")
                .await?;
            Ok(CouncilDecisionResponse {
                recorded: true,
                decision,
                proposal: Some(rec),
                message: format!(
                    "{} için manuel onay bekleyen teklif kartı Onay Kutusuna eklendi (audit_log kayıtlı).",
                    sym
                ),
            })
        }
        "WATCHLIST_HOLD" | "PASS" => {
            let payload = serde_json::json!({
                "symbol": sym.as_str(),
                "decision": decision,
                "lacin_stance": req.lacin_stance,
                "dexter_stance": req.dexter_stance,
                "rationale": req.rationale,
                "note": req.note,
            })
            .to_string();
            state
                .store
                .append_audit_event("COUNCIL_DECISION_RECORDED", "user", sym.as_str(), &payload)
                .await?;
            Ok(CouncilDecisionResponse {
                recorded: true,
                decision,
                proposal: None,
                message: format!(
                    "{} için 'İzlemede Tut / Pas Geç' kararınız SHA-256 audit_log'a işlendi.",
                    sym
                ),
            })
        }
        _ => Err(ApiError::validation(
            "Geçersiz decision değeri. CREATE_BUY_PROPOSAL, CREATE_SELL_PROPOSAL, WATCHLIST_HOLD veya PASS kullanın.",
        )),
    }
}
