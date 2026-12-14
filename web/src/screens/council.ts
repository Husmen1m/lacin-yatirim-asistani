import {
  AdvisorOpinion,
  api,
  CouncilAnalyzeResponse,
  DexterDeepResponse,
  esc,
  fmtPctDirect,
  fmtUsd,
} from "../api";
import { renderSparklineSvg, wireFormValidation } from "../ux";

let lastAnalysis: CouncilAnalyzeResponse | null = null;
let lastDeepReport: DexterDeepResponse | null = null;
let lastSymbol = "";
let lastMarket = "AUTO";
let lastModelProfile = "auto";
let lastQuestion = "";

export function setCouncilQuickQuery(raw: string): void {
  const trimmed = raw.trim();
  if (!trimmed) return;
  if (/^[A-Za-z0-9._\-]{1,15}$/.test(trimmed)) {
    lastSymbol = trimmed.toUpperCase();
  } else {
    const firstToken = trimmed.split(/\s+/)[0] ?? "";
    if (/^[A-Za-z0-9._\-]{2,10}$/.test(firstToken) && firstToken === firstToken.toUpperCase()) {
      lastSymbol = firstToken;
    }
    lastQuestion = trimmed;
  }
}

const STANCE_LABELS: Record<string, { label: string; cls: string }> = {
  KADEMELI_TOPLA: { label: "KADEMELİ TOPLA", cls: "good" },
  FIRSAT_KADEME: { label: "FIRSAT KADEMESİ", cls: "good" },
  TUT: { label: "TUT / KORU", cls: "accent" },
  TEMKINLI_IZLE: { label: "TEMKİNLİ İZLE", cls: "warn" },
  BEKLE: { label: "BEKLE", cls: "warn" },
  KADEMELI_SAT: { label: "KADEMELİ SAT", cls: "warn" },
  UZAK_DUR: { label: "UZAK DUR", cls: "danger" },
};

const TOOL_LABELS: Record<string, string> = {
  dexter_soul_md: "Dexter SOUL.md",
  dexter_web_search: "Dexter Canlı Web Arama",
  yahoo_live_financials: "Yahoo Canlı Bilanço",
  live_news_feed: "Canlı Haber/KAP",
  rust_26_rules: "Laçin 26 Kural",
  yahoo_5y_usd_bars: "5Y USD Fiyat/EMA/KAMA",
  yahoo_live_5y_usd: "Yahoo 5Y USD Grafik/EMA",
  deterministic_fallback: "Deterministik Kural Yedeği",
};

function renderStanceBadge(code: string): string {
  const info = STANCE_LABELS[code] ?? { label: code, cls: "" };
  return `<span class="tag ${info.cls}">${esc(info.label)}</span>`;
}

function formatMarketCap(val: string | null): string {
  if (!val) return "—";
  const n = Number(val);
  if (!Number.isFinite(n) || n <= 0) return "—";
  if (n >= 1e12) return `$${(n / 1e12).toFixed(2)}T`;
  if (n >= 1e9) return `$${(n / 1e9).toFixed(2)}B`;
  if (n >= 1e6) return `$${(n / 1e6).toFixed(0)}M`;
  return fmtUsd(val);
}

function formatCompactNum(val: number | null): string {
  if (val === null || !Number.isFinite(val)) return "—";
  if (val >= 1e9) return `${(val / 1e9).toFixed(2)}B`;
  if (val >= 1e6) return `${(val / 1e6).toFixed(2)}M`;
  if (val >= 1e3) return `${(val / 1e3).toFixed(1)}K`;
  return String(val);
}

function formatSignedCurrency(val: string | null): string {
  if (!val) return "—";
  const n = Number(val);
  if (!Number.isFinite(n)) return "—";
  const sign = n < 0 ? "-" : "";
  const abs = Math.abs(n);
  if (abs >= 1e12) return `${sign}$${(abs / 1e12).toFixed(2)}T`;
  if (abs >= 1e9) return `${sign}$${(abs / 1e9).toFixed(2)}B`;
  if (abs >= 1e6) return `${sign}$${(abs / 1e6).toFixed(0)}M`;
  return fmtUsd(val);
}

function formatLocalQuoteTime(iso: string | null): string {
  if (!iso) return "—";
  const dt = new Date(iso);
  if (Number.isNaN(dt.getTime())) return iso.slice(0, 16);
  return dt.toLocaleString("tr-TR", {
    day: "2-digit",
    month: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export async function renderCouncilScreen(
  container: HTMLElement,
  onToast: (msg: string, kind: "good" | "danger") => void,
  onNavigate: (tab: string) => void,
  onBadgeUpdate: () => void,
): Promise<void> {
  container.innerHTML = `
    <div class="screen-header">
      <div>
        <h1>Laçin + Dexter Ortak Karar Konseyi</h1>
        <p>İstediğiniz BIST veya ABD hissesini yazın: <strong>Laçin</strong> (yatırım kuralları ve dolar bazlı döngü şartlarına göre) ve <strong>Dexter</strong> (temel değerleme &amp; canlı araştırma) hisseye özel görüşlerini paylaşsın; <strong>son karar sizde olsun</strong>.</p>
      </div>
    </div>

    <section class="card council-hero">
      <h2>Hisse Değerlendir (BIST &amp; ABD)</h2>
      <form id="form-council" style="display:grid;gap:.85rem;" novalidate>
        <div class="council-form-row">
          <div class="field">
            <label for="cn-symbol">Hisse Sembolü</label>
            <span class="hint">BIST veya ABD hisse kodunu yazın</span>
            <input id="cn-symbol" name="symbol" type="text" value="${esc(lastSymbol)}" required pattern="[A-Za-z0-9._\\-]{1,15}" placeholder="Örn: THYAO, EREGL, AAPL..." data-error="err-cn-sym" />
            <div id="err-cn-sym" class="error-msg">Geçerli bir hisse sembolü girin.</div>
          </div>
          <div class="field">
            <label for="cn-market">Piyasa</label>
            <span class="hint">Otomatik BIST / ABD algılar</span>
            <select id="cn-market" name="market">
              <option value="AUTO" ${lastMarket === "AUTO" ? "selected" : ""}>Otomatik Algıla</option>
              <option value="BIST" ${lastMarket === "BIST" ? "selected" : ""}>BIST (Borsa İstanbul)</option>
              <option value="US" ${lastMarket === "US" ? "selected" : ""}>ABD (NYSE / NASDAQ)</option>
            </select>
          </div>
          <div class="field">
            <label for="cn-model">Model / Muhakeme Gücü</label>
            <span class="hint">Derin düşünme veya Pro / Proxy önceliği</span>
            <select id="cn-model" name="model_profile">
              <option value="auto" ${lastModelProfile === "auto" ? "selected" : ""}>Otomatik En Güçlü (Derin Düşünme)</option>
              <option value="pro" ${lastModelProfile === "pro" ? "selected" : ""}>Gemini 3.1 Pro Öncelikli</option>
              <option value="dexter-proxy" ${lastModelProfile === "dexter-proxy" ? "selected" : ""}>Dexter-Proxy / DeepSeek Öncelikli</option>
            </select>
          </div>
        </div>
        <div class="field">
          <label for="cn-question">Özel Sorunuz (Opsiyonel)</label>
          <span class="hint">Kısa vade, uzun vade, maliyet veya risk sorusu</span>
          <input id="cn-question" name="user_question" type="text" value="${esc(lastQuestion)}" placeholder="Örn: Laçin şartlarına göre bu fiyattan kısa veya uzun vadede alınır mı?" />
        </div>
        <div style="display:flex;gap:.6rem;flex-wrap:wrap;align-items:center;">
          <button type="submit" class="btn btn-primary" id="btn-council-run">Hisseyi Değerlendir (Laçin + Dexter)</button>
          <button type="button" class="btn" id="btn-dexter-deep">Sadece Dexter Tam Rapor</button>
        </div>
      </form>
    </section>

    <div id="council-output" style="display:grid;gap:1.1rem;">
      ${lastAnalysis ? renderAnalysisBody(lastAnalysis) : `<div class="card text-muted">Hazır hisse yok. Yukarıya incelemek istediğiniz hisse kodunu yazıp <strong>Hisseyi Değerlendir (Laçin + Dexter)</strong> butonuna tıklayın.</div>`}
    </div>

    <div id="dexter-deep-output">
      ${lastDeepReport ? renderDeepDexterPanel(lastDeepReport) : ""}
    </div>
  `;

  wireFormValidation(container);

  const formEl = container.querySelector<HTMLFormElement>("#form-council");
  const symInp = container.querySelector<HTMLInputElement>("#cn-symbol");
  const mktSel = container.querySelector<HTMLSelectElement>("#cn-market");
  const modelSel = container.querySelector<HTMLSelectElement>("#cn-model");
  const qInp = container.querySelector<HTMLInputElement>("#cn-question");
  const runBtn = container.querySelector<HTMLButtonElement>("#btn-council-run");
  const deepBtn = container.querySelector<HTMLButtonElement>("#btn-dexter-deep");
  const outDiv = container.querySelector<HTMLElement>("#council-output");
  const deepDiv = container.querySelector<HTMLElement>("#dexter-deep-output");

  const bindDecisionButtons = () => {
    if (!lastAnalysis || !outDiv) return;
    const analysis = lastAnalysis;
    const noteEl = outDiv.querySelector<HTMLInputElement>("#council-user-note");
    const qtyEl = outDiv.querySelector<HTMLInputElement>("#council-user-qty");

    outDiv.querySelectorAll<HTMLButtonElement>("[data-council-decision]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const decision = btn.dataset.councilDecision ?? "";
        const qtyVal = qtyEl?.value.trim() ? qtyEl.value.trim() : null;
        const estAmt =
          qtyVal && Number(qtyVal) > 0 && Number(analysis.dossier.close_usd) > 0
            ? (Number(qtyVal) * Number(analysis.dossier.close_usd)).toFixed(2)
            : null;
        try {
          const res = await api.councilDecide({
            symbol: analysis.dossier.symbol,
            decision,
            suggested_qty: qtyVal,
            suggested_amount_usd: estAmt,
            rationale: `${analysis.consensus.joint_long_term_verdict} — ${analysis.consensus.suggested_action_plan}`,
            lacin_stance: analysis.lacin_opinion.stance_long_term,
            dexter_stance: analysis.dexter_opinion.stance_long_term,
            note: noteEl?.value.trim() ?? "",
          });
          onToast(res.message, "good");
          onBadgeUpdate();
          if (res.proposal) {
            onNavigate("approvals");
          }
        } catch (err) {
          onToast(err instanceof Error ? err.message : "Karar kaydedilemedi", "danger");
        }
      });
    });
  };

  const runAnalysis = async () => {
    if (!symInp || !mktSel || !modelSel || !qInp || !outDiv || !runBtn) return;
    const sym = symInp.value.trim().toUpperCase();
    if (!sym) return;

    if (lastDeepReport && lastDeepReport.symbol !== sym) {
      lastDeepReport = null;
      if (deepDiv) deepDiv.innerHTML = "";
    }

    lastSymbol = sym;
    lastMarket = mktSel.value;
    lastModelProfile = modelSel.value;
    lastQuestion = qInp.value.trim();

    runBtn.disabled = true;
    runBtn.textContent = "Değerlendiriliyor...";
    outDiv.innerHTML = `<div class="card"><strong>${esc(sym)}</strong> için canlı fiyat, dolar bazlı döngü/EMA verileri, tam bilanço rasyoları ve <strong>Laçin + Dexter</strong> görüşleri hazırlanıyor (~10–20 sn)...</div>`;

    try {
      const res = await api.councilAnalyze({
        symbol: sym,
        market: lastMarket,
        user_question: lastQuestion,
        model_profile: lastModelProfile,
      });
      lastAnalysis = res;
      outDiv.innerHTML = renderAnalysisBody(res);
      bindDecisionButtons();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Analiz hatası";
      outDiv.innerHTML = `<div class="alert danger"><strong>Analiz başarısız:</strong> ${esc(msg)}</div>`;
      onToast(msg, "danger");
    } finally {
      runBtn.disabled = false;
      runBtn.textContent = "Hisseyi Değerlendir (Laçin + Dexter)";
    }
  };

  const runDeepDexter = async () => {
    if (!formEl || !symInp || !mktSel || !modelSel || !qInp || !deepDiv || !deepBtn) return;
    if (!formEl.checkValidity()) {
      symInp.classList.add("user-invalid-fallback");
      symInp.focus();
      onToast("Önce geçerli bir hisse sembolü yazın.", "danger");
      return;
    }
    const sym = symInp.value.trim().toUpperCase();
    if (!sym) return;

    deepBtn.disabled = true;
    deepBtn.textContent = "Dexter çalışıyor...";
    deepDiv.innerHTML = `<div class="card">Yerel <strong>Dexter</strong> (<code>SOUL.md</code> + canlı web arama) <strong>${esc(sym)}</strong> için tam araştırma raporu hazırlıyor...</div>`;

    try {
      const res = await api.councilDexterDeep({
        symbol: sym,
        market: mktSel.value,
        user_question: qInp.value.trim(),
        model_profile: modelSel.value,
      });
      lastDeepReport = res;
      deepDiv.innerHTML = renderDeepDexterPanel(res);
      if (!res.ok && res.error) {
        onToast(res.error, "danger");
      } else {
        onToast(`Dexter tam raporu (${(res.elapsed_ms / 1000).toFixed(1)}s) hazır.`, "good");
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Dexter hatası";
      deepDiv.innerHTML = `<div class="alert danger">${esc(msg)}</div>`;
      onToast(msg, "danger");
    } finally {
      deepBtn.disabled = false;
      deepBtn.textContent = "Sadece Dexter Tam Rapor";
    }
  };

  formEl?.addEventListener("submit", (e) => {
    e.preventDefault();
    const form = e.currentTarget as HTMLFormElement;
    if (!form.checkValidity()) {
      form.querySelector<HTMLElement>(":invalid")?.focus();
      return;
    }
    void runAnalysis();
  });

  deepBtn?.addEventListener("click", () => {
    void runDeepDexter();
  });

  if (lastAnalysis) {
    bindDecisionButtons();
  }
}

function renderLacinCriteriaBar(res: CouncilAnalyzeResponse): string {
  const { dossier: d, portfolio_context: ctx } = res;
  const dist5y = d.range_5y ? Number(d.range_5y.distance_from_peak_pct) : null;
  const ema200 = d.ema_200 ? Number(d.ema_200) : null;
  const closeUsd = Number(d.close_usd);
  const oppPct = Number(ctx.opportunity_fund_ratio) * 100;

  const peakCls =
    dist5y === null ? "" : dist5y <= -30 ? "good" : dist5y <= -10 ? "warn" : "danger";
  const peakText =
    dist5y === null
      ? "Veri yok"
      : dist5y <= -30
        ? `%${Math.abs(dist5y).toFixed(1)} iskontolu (Uygun)`
        : `%${Math.abs(dist5y).toFixed(1)} zirveye yakın`;

  const emaCls =
    ema200 === null ? "" : closeUsd <= ema200 ? "good" : closeUsd <= ema200 * 1.1 ? "warn" : "danger";
  const emaText =
    ema200 === null
      ? "Veri yok"
      : closeUsd <= ema200
        ? `EMA200 (${fmtUsd(d.ema_200)}) altında`
        : `EMA200 (${fmtUsd(d.ema_200)}) üzerinde`;

  const zoneCls = ctx.hunter_blocked_overpriced
    ? "danger"
    : d.in_accumulation_zone
      ? "good"
      : "warn";
  const zoneText = ctx.hunter_blocked_overpriced
    ? "+%30 Üstü FOMO Engeli (R-05-01)"
    : d.in_accumulation_zone
      ? "Toplama Bölgesi Aktif"
      : "İzleme / Sabır Bölgesi";

  const reserveCls = oppPct >= 25 ? "good" : "warn";
  const reserveText = `%${oppPct.toFixed(1)} (${oppPct >= 25 ? "≥ %25 Hedefe Uygun" : "%25 Altında — Temkinli"})`;

  return `<div class="lacin-checks-bar" aria-label="Laçin şartları özeti">
    <div class="lacin-check-pill ${peakCls}">
      <span class="kpi-label">1. 5Y USD Zirve İskontosu (R-04-03)</span>
      <strong>${esc(peakText)}</strong>
    </div>
    <div class="lacin-check-pill ${emaCls}">
      <span class="kpi-label">2. USD EMA200 Konumu (R-05-01)</span>
      <strong>${esc(emaText)}</strong>
    </div>
    <div class="lacin-check-pill ${zoneCls}">
      <span class="kpi-label">3. Avcı-Toplayıcı Durumu</span>
      <strong>${esc(zoneText)}</strong>
    </div>
    <div class="lacin-check-pill ${reserveCls}">
      <span class="kpi-label">4. Yedek Akçe (R-03-02)</span>
      <strong>${esc(reserveText)}</strong>
    </div>
  </div>`;
}

function renderAnalysisBody(res: CouncilAnalyzeResponse): string {
  const { dossier: d, portfolio_context: ctx, lacin_opinion: lacin, dexter_opinion: dexter, consensus: con } = res;
  const alignCls =
    con.alignment === "TAM_UZLASI"
      ? "good"
      : con.alignment === "KISMI_UZLASI"
        ? "warn"
        : "danger";

  const heldHtml = ctx.held_position
    ? `<span class="tag accent">Portföyde: ${esc(ctx.held_position.quantity)} adet · %3 Reel Ort: ${fmtUsd(ctx.held_position.avg_real_unit_cost_usd)} · Çarpan: ${esc(ctx.held_position.real_multiple ?? "—")}× ${ctx.held_position.is_zero_cost ? "(SIFIR MALİYET)" : ""}</span>`
    : `<span class="tag">Portföyde Açık Pozisyon Yok</span>`;

  const defaultQty = ctx.hunter_suggested_qty ?? "100";
  const isUzakDur = con.alignment === "UZAK_DUR";

  return `
    <!-- Live Stock Dossier & Laçin Conditions Strip -->
    <section class="card">
      <div style="display:flex;justify-content:space-between;align-items:center;gap:1rem;flex-wrap:wrap;margin-bottom:.75rem;">
        <div>
          <h2 style="margin:0;">
            <span>${esc(d.symbol)} ${d.fundamentals.company_name ? `— ${esc(d.fundamentals.company_name)}` : ""}</span>
          </h2>
          <div class="kpi-sub">
            Piyasa: <strong>${esc(d.market)}</strong> (<code>${esc(d.yahoo_ticker)}</code>) · Kaynak: <code>${esc(d.source)}</code> · Tarih: <span class="mono">${esc(d.as_of_date)}</span>
            ${d.fundamentals.sector ? ` · Sektör: ${esc(d.fundamentals.sector)}` : ""}
          </div>
        </div>
        <div style="display:flex;gap:.5rem;align-items:center;flex-wrap:wrap;">
          ${d.in_accumulation_zone ? `<span class="tag good">TOPLAMA BÖLGESİ</span>` : `<span class="tag">İZLEME BÖLGESİ</span>`}
          ${heldHtml}
          ${renderSparklineSvg(d.sparkline_usd, d.in_accumulation_zone)}
        </div>
      </div>

      <div class="grid-4">
        <div class="alert">
          <div class="kpi-label">Canlı Fiyat (USD / Yerel)</div>
          <div class="mono" style="font-size:1.15rem;font-weight:800;">
            ${fmtUsd(d.close_usd)}
            ${
              d.change_1d_pct
                ? `<span class="tag ${Number(d.change_1d_pct) >= 0 ? "good" : "danger"}" style="margin-left:.35rem;font-size:.75rem;">Günlük ${esc(fmtPctDirect(d.change_1d_pct))}</span>`
                : ""
            }
          </div>
          <div class="kpi-sub">${esc(d.close_native)} ${esc(d.native_currency)} · Hacim: ${esc(formatCompactNum(d.volume))} · 1A: ${fmtPctDirect(d.change_1m_pct)} · 3A: ${fmtPctDirect(d.change_3m_pct)}</div>
        </div>
        <div class="alert">
          <div class="kpi-label">Dolar Bazlı Zirve Uzaklığı</div>
          <div class="mono" style="font-size:1.05rem;font-weight:700;">5Y: ${fmtPctDirect(d.range_5y?.distance_from_peak_pct)}</div>
          <div class="kpi-sub">1Y: ${fmtPctDirect(d.range_1y?.distance_from_peak_pct)} · 5Y Zirve: ${fmtUsd(d.range_5y?.peak_usd)} · USD/TRY: ${esc(d.usd_try_rate)}</div>
        </div>
        <div class="alert">
          <div class="kpi-label">EMA 50 / 200 &amp; KAMA (USD)</div>
          <div class="mono" style="font-size:1rem;font-weight:700;">${fmtUsd(d.ema_50)} / ${fmtUsd(d.ema_200)}</div>
          <div class="kpi-sub">EMA25: ${fmtUsd(d.ema_25)} · EMA100: ${fmtUsd(d.ema_100)} · KAMA: ${fmtUsd(d.kama)}</div>
        </div>
        <div class="alert">
          <div class="kpi-label">Canlı Değerleme &amp; Analist</div>
          <div class="mono" style="font-size:1rem;font-weight:700;">F/K: ${esc(d.fundamentals.trailing_pe ?? "—")} · PD/DD: ${esc(d.fundamentals.price_to_book ?? "—")} · FD/FAVÖK: ${esc(d.fundamentals.ev_to_ebitda ?? "—")}</div>
          <div class="kpi-sub">Piyasa Değ.: ${formatMarketCap(d.fundamentals.market_cap_usd)} · Analist Hedef: ${d.fundamentals.analyst_target_mean ? `${esc(d.fundamentals.analyst_target_mean)} ${esc(d.native_currency)}` : "—"} ${d.fundamentals.analyst_recommendation ? `(${esc(d.fundamentals.analyst_recommendation.toUpperCase())})` : ""}</div>
        </div>
      </div>

      <div class="metrics-strip">
        <span><strong>İleri F/K:</strong> <span class="mono">${esc(d.fundamentals.forward_pe ?? "—")}</span></span>
        <span><strong>ROE:</strong> <span class="mono">${d.fundamentals.roe_pct ? `%${esc(d.fundamentals.roe_pct)}` : "—"}</span></span>
        <span><strong>Net Marj:</strong> <span class="mono">${d.fundamentals.profit_margin_pct ? `%${esc(d.fundamentals.profit_margin_pct)}` : "—"}</span></span>
        <span><strong>Faaliyet Marjı:</strong> <span class="mono">${d.fundamentals.operating_margin_pct ? `%${esc(d.fundamentals.operating_margin_pct)}` : "—"}</span></span>
        <span><strong>Borç/Özkaynak:</strong> <span class="mono">${esc(d.fundamentals.debt_to_equity ?? "—")}</span></span>
        <span><strong>Gelir Büyümesi:</strong> <span class="mono">${d.fundamentals.revenue_growth_pct ? `%${esc(d.fundamentals.revenue_growth_pct)}` : "—"}</span></span>
        <span><strong>Kâr Büyümesi:</strong> <span class="mono">${d.fundamentals.earnings_growth_pct ? `%${esc(d.fundamentals.earnings_growth_pct)}` : "—"}</span></span>
        <span><strong>FCF:</strong> <span class="mono">${esc(formatSignedCurrency(d.fundamentals.free_cash_flow_usd))}</span></span>
        <span><strong>Temettü:</strong> <span class="mono">${d.fundamentals.dividend_yield_pct ? `%${esc(d.fundamentals.dividend_yield_pct)}` : "—"}</span></span>
        ${d.quote_time_utc ? `<span><strong>Son Kotasyon:</strong> <span class="mono">${esc(formatLocalQuoteTime(d.quote_time_utc))}</span></span>` : ""}
      </div>

      ${renderLacinCriteriaBar(res)}
    </section>

    <!-- Ortak Karar Masası (Consensus Card) -->
    <section class="card" style="border-width:2px;">
      <h2>
        <span>Ortak Öneri &amp; Değerlendirme (Laçin × Dexter)</span>
        <span class="tag ${alignCls}">${esc(con.alignment_label)}</span>
      </h2>
      <div class="grid-2" style="margin-bottom:.85rem;">
        <div class="alert warn">
          <div class="kpi-label">Kısa Vade Değerlendirme</div>
          <div style="font-weight:700;margin-top:.2rem;">${esc(con.joint_short_term_verdict)}</div>
        </div>
        <div class="alert ${alignCls}">
          <div class="kpi-label">Uzun Vade (5+ Yıl) Değerlendirme</div>
          <div style="font-weight:700;margin-top:.2rem;">${esc(con.joint_long_term_verdict)}</div>
        </div>
      </div>

      <div class="grid-2" style="margin-bottom:.85rem;">
        <div>
          <h3>Uzlaşılan Noktalar</h3>
          <ul style="margin:.3rem 0 0;padding-left:1.15rem;font-size:.88rem;">
            ${con.agreements.map((a) => `<li>${esc(a)}</li>`).join("") || `<li class="text-muted">Ortak nokta bulunmadı.</li>`}
          </ul>
        </div>
        <div>
          <h3>Ayrışma &amp; Dikkat Noktaları</h3>
          <ul style="margin:.3rem 0 0;padding-left:1.15rem;font-size:.88rem;">
            ${con.disagreements.map((x) => `<li class="text-warn">${esc(x)}</li>`).join("") || `<li class="text-good">İki analist arasında kritik çatışma yok.</li>`}
          </ul>
        </div>
      </div>

      <div class="alert ${isUzakDur ? "danger" : ""}" style="margin-bottom:.85rem;">
        <strong>Önerilen Aksiyon Planı:</strong> ${esc(con.suggested_action_plan)}
      </div>

      <!-- User Final Decision Controls -->
      <div style="border-top:1px solid var(--border);padding-top:.85rem;display:grid;gap:.65rem;">
        <div class="kpi-label">Son Karar Sizde — Değerlendirmeye Göre Harekete Geç</div>
        <div style="display:flex;gap:.6rem;flex-wrap:wrap;align-items:center;">
          <input id="council-user-qty" type="text" inputmode="decimal" value="${esc(defaultQty)}" placeholder="Lot/Adet" aria-label="Önerilen adet" style="width:120px;padding:.46rem .65rem;border:1px solid var(--border);border-radius:8px;background:var(--surface);color:var(--text);" />
          <input id="council-user-note" type="text" placeholder="Kendi karar notunuz (audit_log'a yazılır)" aria-label="Karar notunuz" style="flex:1;min-width:200px;padding:.46rem .65rem;border:1px solid var(--border);border-radius:8px;background:var(--surface);color:var(--text);" />
          <button type="button" class="btn btn-good" data-council-decision="CREATE_BUY_PROPOSAL" ${isUzakDur ? 'title="İki analist de alım önermiyor — yine de manuel teklif oluşturabilirsiniz"' : ""}>Kademeli Alış Teklifi Oluştur</button>
          <button type="button" class="btn btn-primary" data-council-decision="CREATE_SELL_PROPOSAL">Kademeli Satış Teklifi Oluştur</button>
          <button type="button" class="btn" data-council-decision="WATCHLIST_HOLD">İzlemede Tut / Pas Geç</button>
        </div>
        <div class="kpi-sub">${esc(con.final_decision_reminder)}</div>
      </div>
    </section>

    <!-- Side-by-Side Dual Analyst Cards -->
    <div class="grid-2">
      ${renderAdvisorCard(lacin, "accent", "analyst-card-lacin")}
      ${renderAdvisorCard(dexter, "good", "analyst-card-dexter")}
    </div>

    <!-- Collapsible Recent News & KAP Feed -->
    <section class="card">
      <details>
        <summary style="cursor:pointer;display:flex;justify-content:space-between;align-items:center;font-weight:700;">
          <span>Güncel Haberler &amp; KAP Akışı (${esc(d.symbol)})</span>
          <span class="tag">${d.recent_news.length} haber</span>
        </summary>
        <div class="news-list">
          ${
            d.recent_news.length
              ? d.recent_news
                  .map(
                    (n) => `<a class="news-item" href="${esc(n.link)}" target="_blank" rel="noopener noreferrer">
                      <div class="news-title">${esc(n.title)}</div>
                      <div class="kpi-sub">${esc(n.publisher)}${n.published_at ? ` · ${esc(n.published_at)}` : ""} ↗</div>
                    </a>`,
                  )
                  .join("")
              : `<div class="text-muted">Bu hisse için güncel haber başlığı çekilemedi.</div>`
          }
        </div>
      </details>
    </section>
  `;
}

function renderAdvisorCard(op: AdvisorOpinion, accentTag: string, cardCls: string): string {
  const toolsHtml =
    op.tools_used && op.tools_used.length
      ? `<div class="tool-chips">
          ${op.tools_used
            .map((t) => `<span class="tool-chip" title="${esc(t)}">⚙ ${esc(TOOL_LABELS[t] ?? t)}</span>`)
            .join("")}
        </div>`
      : "";

  const memoHtml = op.research_memo
    ? `<details class="research-memo-box">
        <summary>Dexter'ın Tam Araştırma Raporunu Aç (Canlı Web + Bilanço Notu)</summary>
        <pre class="research-memo-pre">${esc(op.research_memo)}</pre>
      </details>`
    : "";

  return `<article class="card ${cardCls}" style="display:grid;gap:.75rem;align-content:start;">
    <div style="display:flex;justify-content:space-between;align-items:flex-start;gap:.5rem;flex-wrap:wrap;">
      <div>
        <h2 style="margin:0;">${esc(op.advisor_name)}</h2>
        <div class="kpi-sub">${esc(op.role_subtitle)}</div>
      </div>
      <span class="tag ${accentTag}">${esc(op.provider)}</span>
    </div>

    ${toolsHtml}

    <div style="display:flex;gap:.5rem;flex-wrap:wrap;align-items:center;">
      <span class="kpi-sub">Kısa Vade:</span> ${renderStanceBadge(op.stance_short_term)}
      <span class="kpi-sub" style="margin-left:.35rem;">Uzun Vade:</span> ${renderStanceBadge(op.stance_long_term)}
      <span class="tag" style="margin-left:auto;">Güven: ${esc(op.confidence)}</span>
    </div>

    <div class="alert">
      <strong>Mevcut Durum:</strong> ${esc(op.current_state_summary)}
    </div>

    <div>
      <h3>Kısa Vade Görüşü</h3>
      <p style="margin:0;font-size:.88rem;">${esc(op.short_term_view)}</p>
    </div>

    <div>
      <h3>Uzun Vade (5+ Yıl) Görüşü</h3>
      <p style="margin:0;font-size:.88rem;">${esc(op.long_term_view)}</p>
    </div>

    <div>
      <h3>Öne Çıkan Dayanaklar</h3>
      <ul style="margin:.25rem 0 0;padding-left:1.15rem;font-size:.86rem;">
        ${op.key_points.map((p) => `<li>${esc(p)}</li>`).join("")}
      </ul>
    </div>

    <div>
      <h3>Kritik Riskler</h3>
      <ul style="margin:.25rem 0 0;padding-left:1.15rem;font-size:.86rem;" class="text-danger">
        ${op.risks.map((r) => `<li>${esc(r)}</li>`).join("")}
      </ul>
    </div>

    ${memoHtml}
  </article>`;
}

function renderDeepDexterPanel(rep: DexterDeepResponse): string {
  if (!rep.ok) {
    return `<section class="card">
      <h2>Derin Dexter Araştırması (Yerel Ajan)</h2>
      <div class="alert warn"><strong>Bilgi:</strong> ${esc(rep.error ?? "Çalıştırılamadı")}</div>
    </section>`;
  }
  return `<section class="card">
    <h2>
      <span>Derin Dexter Araştırma Raporu — ${esc(rep.symbol)}</span>
      <span class="tag good">${esc(rep.provider)} · ${(rep.elapsed_ms / 1000).toFixed(1)}s</span>
    </h2>
    ${
      rep.tools_used.length
        ? `<div class="kpi-sub" style="margin-bottom:.6rem;">Kullanılan Araçlar: ${rep.tools_used.map((t) => `<code>${esc(t)}</code>`).join(", ")}</div>`
        : ""
    }
    <pre style="white-space:pre-wrap;font-family:var(--font-sans);font-size:.88rem;line-height:1.55;margin:0;padding:.85rem;background:var(--surface-alt);border-radius:8px;border:1px solid var(--border);">${esc(rep.report_markdown)}</pre>
  </section>`;
}
