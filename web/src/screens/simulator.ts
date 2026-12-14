import { api, esc, fmtPctFromRatio, fmtUsd, RagSearchResponse, SimulatorRunResponse } from "../api";
import { renderSimulatorChartSvg, setupDialog, wireFormValidation } from "../ux";

export async function renderSimulatorAndRagScreen(
  container: HTMLElement,
  onToast: (msg: string, kind: "good" | "danger") => void,
): Promise<void> {
  const [simInit, ragInit, rulesCatalog] = await Promise.all([
    api.simulatorRun({}),
    api.ragSearch("sıfır maliyet", 6),
    api.rules(),
  ]);

  container.innerHTML = `
    <div class="screen-header">
      <div>
        <h1>Tarihsel Simülatör &amp; Kanıtlı “Laçin'e Sor” (Yerel FTS5)</h1>
        <p>Tek Seferde Alım vs Laçin Stratejisi (Avcı-Toplayıcı + Sıfır Maliyet + XAU/XAG parite) backtest grafiği ve 481 videoda sıfır uydurmalı zaman damgalı arama.</p>
      </div>
      <button type="button" class="btn" id="btn-open-rules">Playbook 26 Kuralını İncele</button>
    </div>

    <section class="card">
      <h2>1. Dolar Bazlı Uzun Vade Strateji Kıyaslama Simülatörü</h2>
      <form id="form-sim" class="form-grid" style="margin-bottom:1rem;" novalidate>
        <div class="field">
          <label for="sim-cap">Başlangıç Hisse Sermayesi (USD)</label>
          <input id="sim-cap" name="initial_equity_capital_usd" type="text" inputmode="decimal" value="10000" required pattern="^[0-9]+(\\.[0-9]+)?$" />
        </div>
        <div class="field">
          <label for="sim-gold">Başlangıç Altın (Gram)</label>
          <input id="sim-gold" name="initial_gold_grams" type="text" inputmode="decimal" value="100" required pattern="^[0-9]+(\\.[0-9]+)?$" />
        </div>
        <div class="field">
          <label for="sim-target">Hedef Alım Bandı (USD)</label>
          <input id="sim-target" name="target_buy_usd" type="text" inputmode="decimal" value="1.00" required pattern="^[0-9]+(\\.[0-9]+)?$" />
        </div>
        <div class="field">
          <label for="sim-qty">Taban Periyot Lotu</label>
          <input id="sim-qty" name="base_monthly_qty" type="text" inputmode="decimal" value="1500" required pattern="^[0-9]+(\\.[0-9]+)?$" />
        </div>
        <div class="field">
          <button type="submit" class="btn btn-primary">Simülasyonu Çalıştır</button>
        </div>
      </form>
      <div id="sim-output">${renderSimOutput(simInit)}</div>
    </section>

    <section class="card">
      <h2>
        <span>2. Kanıtlı “Laçin'e Sor” — Yerel SQLite FTS5 Arama</span>
        <span class="status-pill ok" id="rag-stats-pill">${ragInit.indexed_videos} video · ${ragInit.indexed_chunks.toLocaleString("tr-TR")} paragraf</span>
      </h2>
      <div class="alert" style="margin-bottom:.85rem;">
        <strong>Sıfır Uydurma İlkesi (ADR 0002):</strong> ${esc(ragInit.zero_fabrication_notice)}
      </div>
      <form id="form-rag" style="display:flex;gap:.6rem;flex-wrap:wrap;margin-bottom:.85rem;" novalidate>
        <label for="rag-q" class="visually-hidden">Laçin Arıkan transkript arşivinde ara</label>
        <input id="rag-q" name="q" type="search" value="sıfır maliyet" required minlength="2" placeholder="Örn: sıfır maliyet, yedek akçe, XAU XAG rasyo, BES 4 hesap, kademeli satış..." style="flex:1;min-width:240px;padding:.55rem .8rem;border:1px solid var(--border);border-radius:8px;background:var(--surface);color:var(--text);font:inherit;" />
        <button type="submit" class="btn btn-primary">Arşivde Kanıt Ara</button>
      </form>
      <div style="display:flex;gap:.4rem;flex-wrap:wrap;margin-bottom:.9rem;">
        ${["sıfır maliyet", "yedek akçe", "altın gümüş rasyo", "kademeli satış", "finansal özgürlük 300", "BES fon dağılımı"]
          .map(
            (q) =>
              `<button type="button" class="btn btn-sm" data-quick-q="${esc(q)}">${esc(q)}</button>`,
          )
          .join("")}
      </div>
      <div id="rag-results" style="display:grid;gap:.75rem;">${renderRagHits(ragInit)}</div>
    </section>

    <!-- Native Modal <dialog> for 26 Canonical Playbook Rules -->
    <dialog id="dlg-rules" aria-labelledby="dlg-rules-title" closedby="any" style="max-inline-size:min(840px, calc(100vw - 2rem));">
      <div style="display:flex;justify-content:space-between;align-items:center;gap:1rem;">
        <h1 id="dlg-rules-title">Playbook Kuralları (${rulesCatalog.rules.length} Kural — v${esc(rulesCatalog.schema_version)})</h1>
        <button type="button" class="btn btn-sm" id="btn-close-rules" autofocus>Kapat</button>
      </div>
      <div style="max-block-size:65vh;overflow:auto;display:grid;gap:.7rem;padding-inline-end:.25rem;">
        ${rulesCatalog.rules
          .map(
            (r) => `<article style="border:1px solid var(--border);border-radius:8px;padding:.75rem;">
              <div style="display:flex;justify-content:space-between;gap:.5rem;flex-wrap:wrap;">
                <strong><code>${esc(r.id)}</code> — ${esc(r.title)}</strong>
                <span class="tag">${esc(r.enforcement)}</span>
              </div>
              <p style="margin:.35rem 0;font-size:.86rem;">${esc(r.summary)}</p>
              <p style="margin:0;font-size:.8rem;" class="text-muted"><strong>Sadeleştirme Notu:</strong> ${esc(r.sadelestirme_notu)}</p>
            </article>`,
          )
          .join("")}
      </div>
    </dialog>
  `;

  wireFormValidation(container);

  const rulesDialog = container.querySelector<HTMLDialogElement>("#dlg-rules");
  if (rulesDialog) setupDialog(rulesDialog);
  container.querySelector("#btn-open-rules")?.addEventListener("click", () => {
    rulesDialog?.showModal();
  });
  container.querySelector("#btn-close-rules")?.addEventListener("click", () => {
    rulesDialog?.close();
  });

  container.querySelector<HTMLFormElement>("#form-sim")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const form = e.currentTarget as HTMLFormElement;
    if (!form.checkValidity()) return;
    const fd = new FormData(form);
    try {
      const res = await api.simulatorRun({
        initial_equity_capital_usd: fd.get("initial_equity_capital_usd"),
        initial_gold_grams: fd.get("initial_gold_grams"),
        target_buy_usd: fd.get("target_buy_usd"),
        base_monthly_qty: fd.get("base_monthly_qty"),
      });
      const out = container.querySelector("#sim-output");
      if (out) out.innerHTML = renderSimOutput(res);
      onToast("Simülasyon deterministik Rust çekirdeğiyle tamamlandı.", "good");
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Simülasyon hatası", "danger");
    }
  });

  const runSearch = async (query: string) => {
    const out = container.querySelector("#rag-results");
    if (!out) return;
    try {
      const res = await api.ragSearch(query, 8);
      out.innerHTML = renderRagHits(res);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Arama hatası", "danger");
    }
  };

  container.querySelector<HTMLFormElement>("#form-rag")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const inp = container.querySelector<HTMLInputElement>("#rag-q");
    if (inp && inp.value.trim()) {
      void runSearch(inp.value.trim());
    }
  });

  container.querySelectorAll<HTMLButtonElement>("[data-quick-q]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const q = btn.dataset.quickQ ?? "";
      const inp = container.querySelector<HTMLInputElement>("#rag-q");
      if (inp) inp.value = q;
      void runSearch(q);
    });
  });
}

function renderSimOutput(sim: SimulatorRunResponse): string {
  const { lump_sum: ls, lacin_yol_a: la, real_outperformance_usd } = sim.comparison;
  return `
    <div class="chart-box">
      ${renderSimulatorChartSvg(sim.curve)}
      <div class="chart-legend">
        <span><span class="legend-dot" style="background:var(--good)"></span><strong>Laçin Stratejisi</strong> (Avcı-Toplayıcı + Sıfır Maliyet + XAU/XAG Parite): <strong class="mono text-good">${fmtUsd(la.final_nominal_usd)}</strong></span>
        <span><span class="legend-dot" style="background:var(--muted)"></span><strong>Tek Seferde Alım (Lump-Sum)</strong>: <strong class="mono">${fmtUsd(ls.final_nominal_usd)}</strong></span>
        <span class="tag good">Fark: ${Number(real_outperformance_usd) >= 0 ? "+" : ""}${fmtUsd(real_outperformance_usd)}</span>
      </div>
    </div>

    <div tabindex="0" role="region" aria-labelledby="sim-metrics-caption" class="table-wrapper" style="margin-top:.9rem;">
      <table class="data-table">
        <caption id="sim-metrics-caption">Dönem: ${esc(sim.comparison.start_date)} → ${esc(sim.comparison.end_date)} (${sim.comparison.points_count} periyot, %3 USD enflasyonu + komisyon + BSMV dahil)</caption>
        <thead>
          <tr>
            <th scope="col">Strateji</th>
            <th scope="col">Başlangıç (Enflasyonlu)</th>
            <th scope="col">Final Değer (USD)</th>
            <th scope="col">Reel Getiri</th>
            <th scope="col">Maks. Düşüş (MDD)</th>
            <th scope="col">Komisyon + BSMV</th>
            <th scope="col">Sıfır Maliyet</th>
            <th scope="col">Final Altın (gr)</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <th scope="row">${esc(ls.strategy_name)}</th>
            <td data-label="Enflasyonlu Başlangıç" class="mono">${fmtUsd(ls.inflation_adjusted_initial_usd)}</td>
            <td data-label="Final Değer" class="mono">${fmtUsd(ls.final_nominal_usd)}</td>
            <td data-label="Reel Getiri" class="mono">${fmtPctFromRatio(ls.real_return_ratio)}</td>
            <td data-label="Maks. Düşüş" class="mono text-danger">-${fmtPctFromRatio(ls.max_drawdown_ratio)}</td>
            <td data-label="Komisyon+BSMV" class="mono">${fmtUsd(ls.total_fees_and_bsmv_usd)}</td>
            <td data-label="Sıfır Maliyet">—</td>
            <td data-label="Final Altın" class="mono">${esc(ls.final_gold_grams)} gr</td>
          </tr>
          <tr>
            <th scope="row">${esc(la.strategy_name)}</th>
            <td data-label="Enflasyonlu Başlangıç" class="mono">${fmtUsd(la.inflation_adjusted_initial_usd)}</td>
            <td data-label="Final Değer" class="mono text-good"><strong>${fmtUsd(la.final_nominal_usd)}</strong></td>
            <td data-label="Reel Getiri" class="mono text-good"><strong>${fmtPctFromRatio(la.real_return_ratio)}</strong></td>
            <td data-label="Maks. Düşüş" class="mono">-${fmtPctFromRatio(la.max_drawdown_ratio)}</td>
            <td data-label="Komisyon+BSMV" class="mono">${fmtUsd(la.total_fees_and_bsmv_usd)}</td>
            <td data-label="Sıfır Maliyet">${la.zero_cost_achieved ? `<span class="tag good">ULAŞILDI (${la.staged_sells_executed} satış)</span>` : "Hayır"}</td>
            <td data-label="Final Altın" class="mono text-good"><strong>${esc(la.final_gold_grams)} gr</strong> (${la.parity_conversions} parite)</td>
          </tr>
        </tbody>
      </table>
    </div>
  `;
}

function renderRagHits(res: RagSearchResponse): string {
  if (!res.hits.length) {
    return `<div class="alert warn">“${esc(res.query)}” için yerel transkript arşivinde eşleşen alıntı bulunamadı. Farklı anahtar kelimeler deneyin.</div>`;
  }
  return res.hits
    .map(
      (h) => `<article class="proposal-card">
        <div class="proposal-header">
          <div>
            <strong>${esc(h.video_title)}</strong>
            <div class="kpi-sub">Video ID: <code class="mono">${esc(h.video_id)}</code> · Yayın: <span class="mono">${esc(h.published_date || h.published_at)}</span> · Zaman: <strong class="mono">${esc(h.timestamp)}</strong></div>
          </div>
          <a href="${esc(h.youtube_url)}" target="_blank" rel="noopener noreferrer" class="btn btn-sm btn-primary">YouTube'da Aç (${esc(h.timestamp)}) ↗</a>
        </div>
        <blockquote class="quote-box">${esc(h.verbatim_quote)}</blockquote>
      </article>`,
    )
    .join("");
}
