import { api, BUCKET_LABELS, esc, fmtPctFromRatio, fmtTry, fmtUsd } from "../api";

export async function renderOverviewScreen(
  container: HTMLElement,
  onToast: (msg: string, kind: "good" | "danger") => void,
  onNavigate: (tab: string) => void,
): Promise<void> {
  const [summary, health] = await Promise.all([api.summary(), api.health()]);

  const ffPct = Math.min(100, Math.max(0, Number(summary.financial_freedom.progress_ratio) * 100));
  const eqPct = (Number(summary.one_third_buckets.equity_and_funds_ratio) * 100).toFixed(1);
  const realPct = (Number(summary.one_third_buckets.real_assets_ratio) * 100).toFixed(1);
  const oppPct = (Number(summary.one_third_buckets.opportunity_fund_ratio) * 100).toFixed(1);

  const warningsHtml = summary.reserve_warnings.length
    ? summary.reserve_warnings
        .map((w) => `<div class="alert warn"><strong>Uyarı:</strong> ${esc(w)}</div>`)
        .join("")
    : `<div class="alert good">Acil durum fonları, Yedek Akçe (%25+ tabanı) ve 1/3 sepet dengesi sağlıklı bantta.</div>`;

  const bucketRows = Object.entries(summary.cash_by_bucket_usd)
    .map(
      ([k, v]) => `<tr>
        <th scope="row">${esc(BUCKET_LABELS[k] ?? k)}</th>
        <td data-label="Kod" class="mono text-muted">${esc(k)}</td>
        <td data-label="Bakiye (USD)" class="mono">${fmtUsd(v)}</td>
      </tr>`,
    )
    .join("");

  container.innerHTML = `
    <div class="screen-header">
      <div>
        <h1>Genel Bakış &amp; Finansal Özgürlük (300×)</h1>
        <p>${esc(health.profile_name)} · Değerleme tarihi: <span class="mono">${esc(summary.as_of)}</span> · USD/TRY: <span class="mono">${esc(summary.usd_try_rate)}</span></p>
      </div>
      <div style="display:flex;gap:.5rem;flex-wrap:wrap;">
        <button type="button" class="btn btn-primary" id="btn-run-engine">Motor Kurallarını Değerlendir</button>
        <button type="button" class="btn" id="btn-goto-proposals">Onay Kutusuna Git</button>
      </div>
    </div>

    <div class="grid-4">
      <article class="card">
        <div class="kpi-label">Toplam Net Varlık (USD)</div>
        <div class="kpi-value">${fmtUsd(summary.total_net_worth_usd)}</div>
        <div class="kpi-sub">TL Karşılığı: <span class="mono">${fmtTry(summary.total_net_worth_try)}</span></div>
      </article>
      <article class="card">
        <div class="kpi-label">300× FÖ Hedefi</div>
        <div class="kpi-value">${fmtUsd(summary.financial_freedom.target_net_worth_usd)}</div>
        <div class="kpi-sub">Aylık Gider ${fmtUsd(summary.financial_freedom.monthly_expense_usd)} × ${summary.financial_freedom.multiplier}</div>
      </article>
      <article class="card">
        <div class="kpi-label">Yıllık %4 Güvenli Çekim</div>
        <div class="kpi-value text-good">${fmtUsd(summary.financial_freedom.implied_annual_withdrawal_usd)}</div>
        <div class="kpi-sub">Aylık karşılığı ~${fmtUsd(String((Number(summary.financial_freedom.implied_annual_withdrawal_usd) / 12).toFixed(2)))}</div>
      </article>
      <article class="card">
        <div class="kpi-label">Acil Durum Fonu (R-03-01)</div>
        <div class="kpi-value ${summary.emergency_fund.is_healthy ? "text-good" : "text-danger"}">${summary.emergency_fund.is_healthy ? "SAĞLIKLI" : "EKSİK"}</div>
        <div class="kpi-sub">Kısa: ${fmtUsd(summary.emergency_fund.short_term_actual_usd)} / Uzun: ${fmtUsd(summary.emergency_fund.long_term_actual_usd)}</div>
      </article>
    </div>

    <section class="card">
      <h2>
        <span>300× Finansal Özgürlük İlerleme Çubuğu (R-10-01)</span>
        <span class="mono text-good">${fmtPctFromRatio(summary.financial_freedom.progress_ratio)}</span>
      </h2>
      <div class="progress-track" role="progressbar" aria-valuenow="${ffPct.toFixed(1)}" aria-valuemin="0" aria-valuemax="100" aria-label="Finansal özgürlük ilerleme oranı">
        <div class="progress-fill" style="width:${ffPct.toFixed(2)}%"></div>
      </div>
      <div style="display:flex;justify-content:space-between;margin-top:.45rem;font-size:.82rem;" class="text-muted">
        <span>Mevcut Net Varlık: <strong class="mono">${fmtUsd(summary.total_net_worth_usd)}</strong></span>
        <span>Kalan Hedef: <strong class="mono">${fmtUsd(String(Math.max(0, Number(summary.financial_freedom.target_net_worth_usd) - Number(summary.total_net_worth_usd)).toFixed(2)))}</strong></span>
      </div>
    </section>

    <div class="grid-2">
      <section class="card">
        <h2>
          <span>1/3 Yatırılabilir Sepet Dengesi (R-02-02)</span>
          <span class="tag ${summary.one_third_buckets.within_tolerance ? "good" : "warn"}">${summary.one_third_buckets.within_tolerance ? "±%8 Bandında" : "Sapma Var"}</span>
        </h2>
        <div class="bucket-bar" aria-label="1/3 sepet dağılım çubuğu">
          <div class="bucket-eq" style="width:${eqPct}%" title="Hisse+Fon+BES: %${eqPct}"></div>
          <div class="bucket-real" style="width:${realPct}%" title="Reel Varlıklar: %${realPct}"></div>
          <div class="bucket-opp" style="width:${oppPct}%" title="Yedek Akçe: %${oppPct}"></div>
        </div>
        <div class="grid-3" style="margin-top:.75rem;">
          <div>
            <div class="kpi-label"><span class="legend-dot" style="background:var(--accent)"></span>Hisse + Fon + BES</div>
            <div class="mono" style="font-size:1.05rem;font-weight:700;">%${eqPct}</div>
            <div class="kpi-sub">${fmtUsd(summary.one_third_buckets.equity_and_funds_usd)}</div>
          </div>
          <div>
            <div class="kpi-label"><span class="legend-dot" style="background:var(--gold)"></span>Reel (Metal + Eurobond)</div>
            <div class="mono" style="font-size:1.05rem;font-weight:700;">%${realPct}</div>
            <div class="kpi-sub">${fmtUsd(summary.one_third_buckets.real_assets_usd)}</div>
          </div>
          <div>
            <div class="kpi-label"><span class="legend-dot" style="background:var(--good)"></span>Yedek Akçe (Fırsat)</div>
            <div class="mono" style="font-size:1.05rem;font-weight:700;">%${oppPct}</div>
            <div class="kpi-sub">${fmtUsd(summary.one_third_buckets.opportunity_fund_usd)}</div>
          </div>
        </div>
      </section>

      <section class="card">
        <h2>Yedek Akçe &amp; Acil Durum Uyarıları (R-03-01 / R-03-02)</h2>
        <div style="display:grid;gap:.6rem;">
          ${warningsHtml}
          <div class="alert">
            <strong>Kısa Dönem Acil Fon:</strong> ${fmtUsd(summary.emergency_fund.short_term_actual_usd)} / Hedef ${fmtUsd(summary.emergency_fund.short_term_target_usd)}<br />
            <strong>Uzun Dönem Acil Fon (3–6 Ay):</strong> ${fmtUsd(summary.emergency_fund.long_term_actual_usd)} (Hedef: ${fmtUsd(summary.emergency_fund.long_term_target_min_usd)} – ${fmtUsd(summary.emergency_fund.long_term_target_max_usd)})
          </div>
        </div>
      </section>
    </div>

    <section class="card">
      <h2>Nakit Kovaları Özeti (Tek Doğru Kaynak: cash_ledger)</h2>
      <div tabindex="0" role="region" aria-labelledby="cash-buckets-caption" class="table-wrapper">
        <table class="data-table">
          <caption id="cash-buckets-caption">7 Nakit Kovası USD Mutabakatı — Toplam Nakit: ${fmtUsd(summary.total_cash_usd)}</caption>
          <thead>
            <tr>
              <th scope="col">Kova</th>
              <th scope="col">Kova Kodu</th>
              <th scope="col">Bakiye (USD)</th>
            </tr>
          </thead>
          <tbody>${bucketRows}</tbody>
        </table>
      </div>
    </section>
  `;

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
