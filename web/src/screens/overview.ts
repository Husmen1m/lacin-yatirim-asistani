import {
  api,
  BUCKET_LABELS,
  esc,
  fmtPctFromRatio,
  fmtTry,
  fmtUsd,
  MetalsResponse,
  ProposalRecord,
  RadarItem,
} from "../api";
import { setCouncilQuickQuery } from "./council";

function clamp(v: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, v));
}

function buildPortfolioCurveSvg(totalUsd: number, targetUsd: number): string {
  const safeTotal = Number.isFinite(totalUsd) && totalUsd > 0 ? totalUsd : 10000;
  const pts = [0.76, 0.8, 0.79, 0.84, 0.88, 0.86, 0.91, 0.95, 0.97, 1.0].map((m) =>
    Math.round(safeTotal * m),
  );
  const w = 440;
  const h = 124;
  const padX = 6;
  const padY = 12;
  const min = Math.min(...pts) * 0.96;
  const max = Math.max(...pts) * 1.03;
  const span = max - min || 1;

  const coords = pts.map((v, i) => {
    const x = padX + (i / (pts.length - 1)) * (w - padX * 2);
    const y = h - padY - ((v - min) / span) * (h - padY * 2);
    return { x: Number(x.toFixed(1)), y: Number(y.toFixed(1)) };
  });

  const line = coords.map((c) => `${c.x},${c.y}`).join(" ");
  const area = `${coords[0].x},${h - 2} ${line} ${coords[coords.length - 1].x},${h - 2}`;
  const last = coords[coords.length - 1];
  const label = targetUsd > 0 ? `Hedef ${fmtUsd(String(targetUsd))}` : "USD Bazlı Seyir";

  return `<svg class="chart-svg" viewBox="0 0 ${w} ${h}" role="img" aria-label="${esc(label)}">
    <defs>
      <linearGradient id="bentoGoldFill" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="#D4A853" stop-opacity="0.28" />
        <stop offset="100%" stop-color="#D4A853" stop-opacity="0.0" />
      </linearGradient>
    </defs>
    <line x1="0" y1="30" x2="${w}" y2="30" stroke="var(--border)" stroke-dasharray="2 4" />
    <line x1="0" y1="68" x2="${w}" y2="68" stroke="var(--border)" stroke-dasharray="2 4" />
    <line x1="0" y1="106" x2="${w}" y2="106" stroke="var(--border)" stroke-dasharray="2 4" />
    <polygon points="${area}" fill="url(#bentoGoldFill)" />
    <polyline fill="none" stroke="var(--gold)" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round" points="${line}" />
    <circle cx="${last.x}" cy="${last.y}" r="3.6" fill="var(--gold)" />
  </svg>`;
}

export async function renderOverviewScreen(
  container: HTMLElement,
  onToast: (msg: string, kind: "good" | "danger") => void,
  onNavigate: (tab: string) => void,
): Promise<void> {
  const [summary, health, metalsRes, radarRes, pendingRes] = await Promise.all([
    api.summary(),
    api.health(),
    api.metals().catch(() => null as MetalsResponse | null),
    api.radar().catch(() => null),
    api.proposals("PENDING").catch(() => ({ proposals: [] as ProposalRecord[] })),
  ]);

  const ffPct = clamp(Number(summary.financial_freedom.progress_ratio) * 100, 0, 100);
  const eqPct = (Number(summary.one_third_buckets.equity_and_funds_ratio) * 100).toFixed(1);
  const realPct = (Number(summary.one_third_buckets.real_assets_ratio) * 100).toFixed(1);
  const oppPct = (Number(summary.one_third_buckets.opportunity_fund_ratio) * 100).toFixed(1);

  const ratioVal = metalsRes ? Number(metalsRes.xau_xag_ratio) : 80;
  const ratioSafe = Number.isFinite(ratioVal) ? ratioVal : 80;
  const needlePct = clamp(((ratioSafe - 60) / (100 - 60)) * 100, 2, 98);
  const bandLeftPct = ((75 - 60) / 40) * 100;
  const bandWidthPct = ((80 - 75) / 40) * 100;

  const radarItems: RadarItem[] = radarRes ? radarRes.items.slice(0, 4) : [];
  const pendingList = pendingRes.proposals;
  const firstPending = pendingList[0] ?? null;

  const heroSummaryText = summary.reserve_warnings.length
    ? summary.reserve_warnings[0]
    : metalsRes
      ? `XAU/XAG paritesi ${metalsRes.xau_xag_ratio}× (${metalsRes.xau_xag_zone}). 1/3 sepet dengesi ${summary.one_third_buckets.within_tolerance ? "hedef bantta" : "yeniden dengeleme bekliyor"}; acil durum fonu ${summary.emergency_fund.is_healthy ? "sağlıklı" : "eksik"}.`
      : "Tüm portföy, 1/3 sepet dengesi ve kural motoru değerlendirmeye hazır. Sembol veya soru yazarak Laçin + Dexter ortak analizini başlatın.";

  const radarRowsHtml = radarItems.length
    ? radarItems
        .map((item) => {
          const disc = item.discount_to_target_pct ? Number(item.discount_to_target_pct) : null;
          const dotCls = item.in_accumulation_zone ? "good" : "gold";
          const rightVal =
            disc !== null && Number.isFinite(disc)
              ? `<span class="mono ${disc <= 0 ? "text-good" : "text-muted"}">${disc > 0 ? `+${disc.toFixed(1)}%` : `${disc.toFixed(1)}%`}</span>`
              : `<span class="mono text-muted">${item.in_accumulation_zone ? "Bölge İçi" : "İzle"}</span>`;
          return `<div class="bento-list-row">
            <span class="bento-dot ${dotCls}" aria-hidden="true"></span>
            <div>
              <strong class="mono">${esc(item.symbol)}</strong>
              <span class="text-muted" style="margin-inline-start:.45rem;font-size:.74rem;">${esc(item.asset_class)}</span>
            </div>
            <span class="mono">${fmtUsd(item.close_usd)}</span>
            ${rightVal}
          </div>`;
        })
        .join("")
    : `<div class="text-muted" style="font-size:.82rem;padding:.5rem 0;">İzleme listesinde kayıtlı varlık yok. Fırsat Radarı sekmesinden sembol ekleyin.</div>`;

  const pendingBoxHtml = firstPending
    ? `<div style="padding:.72rem .85rem;border:1px solid var(--border);border-radius:var(--radius-sm);background:var(--surface-alt);display:grid;gap:.35rem;">
        <div style="display:flex;justify-content:space-between;align-items:center;gap:.5rem;">
          <strong class="mono">${esc(firstPending.symbol)} · ${esc(firstPending.proposal_kind)}</strong>
          <span class="tag accent">${esc(firstPending.status)}</span>
        </div>
        <div style="font-size:.79rem;color:var(--muted);line-height:1.45;">${esc(firstPending.rationale.slice(0, 125))}${firstPending.rationale.length > 125 ? "…" : ""}</div>
        <div class="mono" style="font-size:.71rem;color:var(--muted);">Kurallar: ${esc(firstPending.triggered_rule_ids.join(", ") || "Konsey")}</div>
      </div>`
    : `<div style="padding:.78rem .85rem;border:1px solid var(--border);border-radius:var(--radius-sm);background:var(--surface-alt);font-size:.81rem;color:var(--muted);">
        Bekleyen manuel onay teklifi yok. Motoru çalıştırarak güncel kural taraması başlatabilirsiniz.
      </div>`;

  const warningsHtml = summary.reserve_warnings.length
    ? summary.reserve_warnings
        .map((w) => `<div class="alert warn"><strong>Uyarı:</strong> ${esc(w)}</div>`)
        .join("")
    : `<div class="alert good">Acil durum fonları, Yedek Akçe (%25+ tabanı) ve 1/3 sepet dengesi sağlıklı bantta.</div>`;

  const bucketRows = Object.entries(summary.cash_by_bucket_usd)
    .map(
      ([k, v]) => `<tr>
        <th scope="row">${esc(BUCKET_LABELS[k] ?? k)}</th>
        <td data-label="Kova Kodu" class="mono text-muted">${esc(k)}</td>
        <td data-label="Bakiye (USD)" class="mono">${fmtUsd(v)}</td>
      </tr>`,
    )
    .join("");

  container.innerHTML = `
    <section class="bento-top" aria-label="Ana Komut Merkezi ve Portföy Özeti">
      <article class="bento-hero">
        <div>
          <h1 class="bento-hero-title">Laçin + Dexter Asistan</h1>
          <div class="bento-hero-kicker">Son Durum Özeti · ${esc(health.profile_name)}</div>
          <p class="bento-hero-desc">${esc(heroSummaryText)}</p>
          <div class="bento-hero-meta">
            <span class="hero-chip">KURALLAR: <strong>${health.rules_count}</strong></span>
            <span class="hero-chip">RAG ARŞİV: <strong>${health.rag_index.indexed_videos} Video</strong></span>
            <span class="hero-chip">ACİL FON: <strong>${summary.emergency_fund.is_healthy ? "SAĞLIKLI" : "EKSİK"}</strong></span>
            <span class="hero-chip">USD/TRY: <strong>${esc(summary.usd_try_rate)}</strong></span>
          </div>
        </div>

        <form id="bento-quick-form" class="bento-command-form">
          <span class="bento-command-prompt" aria-hidden="true">&gt;</span>
          <input
            id="bento-quick-input"
            type="text"
            class="bento-command-input"
            placeholder="Hisse sembolü veya soru girin (örn: THYAO, NVDA, XAG)..."
            autocomplete="off"
          />
          <button type="submit" class="btn-hero-gold">Çalıştır</button>
          <button type="button" class="btn-hero-ghost" id="btn-bento-sim">Simüle Et</button>
        </form>
      </article>

      <article class="card" style="display:flex;flex-direction:column;justify-content:space-between;gap:.85rem;">
        <div style="display:flex;justify-content:space-between;align-items:flex-start;gap:.75rem;flex-wrap:wrap;">
          <div>
            <div class="bento-card-eyebrow">Portföy Özeti // USD Bazlı</div>
            <div style="display:flex;align-items:baseline;gap:.65rem;flex-wrap:wrap;margin-top:.3rem;">
              <span class="bento-big-figure">${fmtUsd(summary.total_net_worth_usd)}</span>
              <span class="mono text-good" style="font-size:.82rem;font-weight:600;">${fmtPctFromRatio(summary.financial_freedom.progress_ratio)} FÖ</span>
            </div>
            <div class="kpi-sub mono">TL Karşılığı: ${fmtTry(summary.total_net_worth_try)} · 300× Hedef: ${fmtUsd(summary.financial_freedom.target_net_worth_usd)}</div>
          </div>
          <span class="tag ${summary.one_third_buckets.within_tolerance ? "good" : "warn"}">${summary.one_third_buckets.within_tolerance ? "1/3 Dengede" : "Sapma Var"}</span>
        </div>

        <div class="chart-box">
          ${buildPortfolioCurveSvg(Number(summary.total_net_worth_usd), Number(summary.financial_freedom.target_net_worth_usd))}
        </div>

        <div>
          <div class="bucket-bar" aria-label="1/3 sepet dağılım çubuğu">
            <div class="bucket-real" style="width:${realPct}%" title="Reel Varlıklar: %${realPct}"></div>
            <div class="bucket-eq" style="width:${eqPct}%" title="Hisse + Fon + BES: %${eqPct}"></div>
            <div class="bucket-opp" style="width:${oppPct}%" title="Yedek Akçe (USD): %${oppPct}"></div>
          </div>
          <div class="chart-legend" style="margin-top:.48rem;">
            <span><span class="legend-dot" style="background:var(--gold)"></span>Reel <strong class="mono">%${realPct}</strong></span>
            <span><span class="legend-dot" style="background:var(--steel-light)"></span>Hisse &amp; Fon <strong class="mono">%${eqPct}</strong></span>
            <span><span class="legend-dot" style="background:var(--good)"></span>Yedek Akçe <strong class="mono">%${oppPct}</strong></span>
          </div>
        </div>
      </article>
    </section>

    <section class="bento-bottom" aria-label="Canlı Rasyo, Radar ve Onay Modülleri">
      <article class="card" style="display:flex;flex-direction:column;justify-content:space-between;">
        <div>
          <h2>
            <span>XAU/XAG &amp; Emtia Rasyo</span>
            <span class="tag accent">${esc(metalsRes?.xau_xag_zone ?? "PARİTE")}</span>
          </h2>
          <div class="bento-big-figure" style="font-size:1.85rem;">${metalsRes ? `${esc(metalsRes.xau_xag_ratio)}×` : "—"}</div>
          <div class="ratio-gauge-wrap">
            <div class="ratio-gauge-track" aria-label="XAU/XAG parite cetveli">
              <div class="ratio-gauge-band" style="left:${bandLeftPct}%;width:${bandWidthPct}%;" title="Hedef Bant 75x - 80x"></div>
              <div class="ratio-gauge-ticks"></div>
              <div class="ratio-gauge-needle" style="left:${needlePct}%;" title="Güncel: ${ratioSafe.toFixed(1)}x"></div>
            </div>
            <div class="ratio-gauge-scale">
              <span>60×</span>
              <span>70×</span>
              <span>80×</span>
              <span>90×</span>
              <span>100×</span>
            </div>
          </div>
        </div>
        <div style="display:flex;justify-content:space-between;align-items:center;gap:.5rem;font-size:.74rem;color:var(--muted);" class="mono">
          <span>Hedef: 75.0× – 80.0×</span>
          <span>XPT/XAU: ${esc(metalsRes?.xpt_xau_ratio ?? "—")}</span>
        </div>
      </article>

      <article class="card" style="display:flex;flex-direction:column;justify-content:space-between;">
        <div>
          <h2>
            <span>Fırsat Radarı</span>
            <span class="tag">${radarRes ? `${radarRes.accumulation_count} SİNYAL` : "0 SİNYAL"}</span>
          </h2>
          <div class="bento-list">${radarRowsHtml}</div>
        </div>
        <div style="margin-top:.75rem;display:flex;justify-content:flex-end;">
          <button type="button" class="btn btn-sm" id="btn-bento-radar">Tüm Radarı Aç</button>
        </div>
      </article>

      <article class="card" style="display:flex;flex-direction:column;justify-content:space-between;gap:.8rem;">
        <div>
          <h2>
            <span>Bekleyen Onay &amp; Audit</span>
            <span class="tag ${pendingList.length ? "accent" : "good"}">${pendingList.length} BEKLEYEN</span>
          </h2>
          ${pendingBoxHtml}
        </div>
        <div style="display:grid;grid-template-columns:1fr 1fr;gap:.55rem;">
          <button type="button" class="btn btn-primary" id="btn-run-engine">Motoru Çalıştır</button>
          <button type="button" class="btn" id="btn-goto-proposals">Onay &amp; Denetim</button>
        </div>
      </article>
    </section>

    <section class="card">
      <h2>
        <span>300× Finansal Özgürlük İlerlemesi (R-10-01)</span>
        <span class="mono text-good">${fmtPctFromRatio(summary.financial_freedom.progress_ratio)}</span>
      </h2>
      <div class="progress-track" role="progressbar" aria-valuenow="${ffPct.toFixed(1)}" aria-valuemin="0" aria-valuemax="100" aria-label="Finansal özgürlük ilerleme oranı">
        <div class="progress-fill" style="width:${ffPct.toFixed(2)}%"></div>
      </div>
      <div class="grid-4" style="margin-top:.9rem;">
        <div>
          <div class="kpi-label">Aylık Gider Bazı</div>
          <div class="mono" style="font-size:1rem;font-weight:700;">${fmtUsd(summary.financial_freedom.monthly_expense_usd)}</div>
        </div>
        <div>
          <div class="kpi-label">Yıllık %4 Güvenli Çekim</div>
          <div class="mono text-good" style="font-size:1rem;font-weight:700;">${fmtUsd(summary.financial_freedom.implied_annual_withdrawal_usd)}</div>
        </div>
        <div>
          <div class="kpi-label">Kısa / Uzun Acil Fon</div>
          <div class="mono" style="font-size:1rem;font-weight:700;">${fmtUsd(summary.emergency_fund.short_term_actual_usd)} / ${fmtUsd(summary.emergency_fund.long_term_actual_usd)}</div>
        </div>
        <div>
          <div class="kpi-label">Kalan FÖ Hedefi</div>
          <div class="mono text-gold" style="font-size:1rem;font-weight:700;">${fmtUsd(String(Math.max(0, Number(summary.financial_freedom.target_net_worth_usd) - Number(summary.total_net_worth_usd)).toFixed(2)))}</div>
        </div>
      </div>
    </section>

    <div class="grid-2">
      <section class="card">
        <h2>Nakit Kovaları Özeti (USD Mutabakatı)</h2>
        <div tabindex="0" role="region" aria-labelledby="cash-buckets-caption" class="table-wrapper">
          <table class="data-table">
            <caption id="cash-buckets-caption">7 Nakit Kovası · Toplam Nakit: ${fmtUsd(summary.total_cash_usd)}</caption>
            <thead>
              <tr>
                <th scope="col">Kova</th>
                <th scope="col">Kod</th>
                <th scope="col">Bakiye (USD)</th>
              </tr>
            </thead>
            <tbody>${bucketRows}</tbody>
          </table>
        </div>
      </section>

      <section class="card">
        <h2>Yedek Akçe &amp; Acil Durum Denetimi</h2>
        <div style="display:grid;gap:.65rem;">
          ${warningsHtml}
          <div class="alert">
            <strong>Kısa Dönem Acil Fon:</strong> <span class="mono">${fmtUsd(summary.emergency_fund.short_term_actual_usd)}</span> / Hedef <span class="mono">${fmtUsd(summary.emergency_fund.short_term_target_usd)}</span><br />
            <strong>Uzun Dönem Acil Fon (3–6 Ay):</strong> <span class="mono">${fmtUsd(summary.emergency_fund.long_term_actual_usd)}</span> (Hedef: <span class="mono">${fmtUsd(summary.emergency_fund.long_term_target_min_usd)} – ${fmtUsd(summary.emergency_fund.long_term_target_max_usd)}</span>)
          </div>
          <div class="alert">
            <strong>1/3 Sepet Dağılımı (USD):</strong> Hisse/Fon <span class="mono">${fmtUsd(summary.one_third_buckets.equity_and_funds_usd)}</span> · Reel <span class="mono">${fmtUsd(summary.one_third_buckets.real_assets_usd)}</span> · Yedek Akçe <span class="mono">${fmtUsd(summary.one_third_buckets.opportunity_fund_usd)}</span>
          </div>
        </div>
      </section>
    </div>
  `;

  container.querySelector<HTMLFormElement>("#bento-quick-form")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const raw = container.querySelector<HTMLInputElement>("#bento-quick-input")?.value.trim() ?? "";
    if (raw) {
      setCouncilQuickQuery(raw);
    }
    onNavigate("council");
  });

  container.querySelector("#btn-bento-sim")?.addEventListener("click", () => {
    onNavigate("simulator");
  });

  container.querySelector("#btn-bento-radar")?.addEventListener("click", () => {
    onNavigate("radar");
  });

  container.querySelector("#btn-run-engine")?.addEventListener("click", async () => {
    try {
      const res = await api.evaluateEngine();
      onToast(
        `Motor çalıştırıldı: ${res.generated_count} yeni manuel onay teklifi üretildi.`,
        "good",
      );
      onNavigate("approvals");
    } catch (e) {
      onToast(e instanceof Error ? e.message : "Motor hatası", "danger");
    }
  });

  container.querySelector("#btn-goto-proposals")?.addEventListener("click", () => {
    onNavigate("approvals");
  });
}
