import { api, esc, fmtPctFromRatio, fmtUsd } from "../api";
import { wireFormValidation } from "../ux";

export async function renderFundsScreen(
  container: HTMLElement,
  onToast: (msg: string, kind: "good" | "danger") => void,
): Promise<void> {
  const [alloc, bes, metals, eurobond] = await Promise.all([
    api.fundAllocator({ monthly_budget_usd: "450.00" }),
    api.besStatus(),
    api.metals(),
    api.eurobondSplit("1000.00"),
  ]);

  const renderAllocRows = (slices: typeof alloc.slices) =>
    slices.length
      ? slices
          .map(
            (s) => `<tr>
          <th scope="row" class="mono">${esc(s.symbol)}</th>
          <td data-label="Kategori">${esc(s.category)}</td>
          <td data-label="Aylık Getiri" class="mono ${Number(s.monthly_return) < 0 ? "text-danger" : "text-good"}">${fmtPctFromRatio(s.monthly_return)}</td>
          <td data-label="Ağırlık" class="mono">${fmtPctFromRatio(s.weight)}</td>
          <td data-label="Aylık Tutar (USD)" class="mono"><strong>${fmtUsd(s.amount_usd)}</strong></td>
        </tr>`,
          )
          .join("")
      : `<tr><td colspan="5" class="text-muted">Kayıtlı fon bulunmuyor. Kendi fon listenizi eklediğinizde burada dağılım hesaplanır.</td></tr>`;

  const besRows = bes.events
    .map(
      (ev) => `<tr>
        <th scope="row">${esc(ev.account_name)}</th>
        <td data-label="Tarih" class="mono">${esc(ev.occurred_at.slice(0, 10))}</td>
        <td data-label="Eski Dağılım" class="mono">${esc(ev.from_allocation)}</td>
        <td data-label="Yeni Dağılım" class="mono">${esc(ev.to_allocation)}</td>
        <td data-label="Not">${esc(ev.note)}</td>
      </tr>`,
    )
    .join("");

  container.innerHTML = `
    <div class="screen-header">
      <div>
        <h1>Fon, BES, Eurobond &amp; Metal Rasyoları (R-07 / R-08 / R-09)</h1>
        <p>9 fonluk düşene ağırlıklı aylık dağıtıcı, BES yıllık maks. 3 değişiklik sayacı, Eurobond %50 yeniden yatırım kuralı ve XAU/XAG · XPT/XAU pariteleri.</p>
      </div>
    </div>

    <div class="grid-2">
      <section class="card">
        <h2>
          <span>XAU/XAG (Altın / Gümüş) Paritesi (R-08-01)</span>
          <span class="mono" style="font-size:1.2rem;">${esc(metals.xau_xag_ratio)}</span>
        </h2>
        <div class="alert ${Number(metals.xau_xag_ratio) >= 90 || Number(metals.xau_xag_ratio) <= 60 ? "warn" : "good"}">
          <strong>${esc(metals.xau_xag_zone)}</strong>
        </div>
        <p class="kpi-sub" style="margin-top:.6rem;">
          XAU: <span class="mono">${fmtUsd(metals.xau_usd)}</span> · XAG: <span class="mono">${fmtUsd(metals.xag_usd)}</span><br />
          Eşikler: &gt;=90 izleme, &gt;=100 Altın→Gümüş, &lt;=60 sağlamcı / &lt;=50 agresif Gümüş→Altın (doğrudan banka paritesi).
        </p>
      </section>

      <section class="card">
        <h2>
          <span>XPT/XAU (Platin / Altın) Rasyosu (R-08-02)</span>
          <span class="mono" style="font-size:1.2rem;">${esc(metals.xpt_xau_ratio)}</span>
        </h2>
        <div class="alert ${Number(metals.xpt_xau_ratio) <= 0.45 ? "good" : "warn"}">
          <strong>${esc(metals.xpt_xau_zone)}</strong>
        </div>
        <p class="kpi-sub" style="margin-top:.6rem;">
          XPT: <span class="mono">${fmtUsd(metals.xpt_usd)}</span> · XAU: <span class="mono">${fmtUsd(metals.xau_usd)}</span><br />
          Eşikler: &lt;=0.45 kademeli toplama, &gt;=0.75 kademeli kâr realizasyonu.
        </p>
      </section>
    </div>

    <section class="card">
      <h2>9 Fon Aylık Tersine-Düşüş Ağırlıklı Dağıtıcı (R-07-01)</h2>
      <form id="form-fund-alloc" class="form-grid" style="margin-bottom:.9rem;" novalidate>
        <div class="field">
          <label for="fund-budget">Aylık Fon Bütçesi (USD)</label>
          <span class="hint">Düşen fonlara daha fazla, yükselenlere daha az ağırlık</span>
          <input id="fund-budget" name="monthly_budget_usd" type="text" inputmode="decimal" value="${esc(alloc.monthly_budget_usd)}" required pattern="^[0-9]+(\\.[0-9]+)?$" data-error="err-fund-budget" />
          <div id="err-fund-budget" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Pozitif USD bütçe girin.</div>
        </div>
        <div class="field">
          <button type="submit" class="btn btn-primary">Dağılımı Yeniden Hesapla</button>
        </div>
      </form>
      <div tabindex="0" role="region" aria-labelledby="fund-alloc-caption" class="table-wrapper">
        <table class="data-table">
          <caption id="fund-alloc-caption">Toplam Dağıtılan: <span id="fund-total-label" class="mono">${fmtUsd(alloc.total_allocated_usd)}</span> (kuruşuna kadar mutabık)</caption>
          <thead>
            <tr>
              <th scope="col">Fon Kodu</th>
              <th scope="col">Kategori</th>
              <th scope="col">Aylık Getiri</th>
              <th scope="col">Hesaplanan Ağırlık</th>
              <th scope="col">Alım Tutarı (USD)</th>
            </tr>
          </thead>
          <tbody id="fund-alloc-body">${renderAllocRows(alloc.slices)}</tbody>
        </table>
      </div>
    </section>

    <div class="grid-2">
      <section class="card">
        <h2>
          <span>BES Yönetişimi (${bes.calendar_year}) — R-07-02</span>
          <span class="tag ${bes.governance.can_rebalance ? "good" : "danger"}">${bes.governance.rebalances_used_this_year} / ${bes.governance.max_rebalances_per_year} Kullanıldı</span>
        </h2>
        <p class="kpi-sub">
          Hesap Sayısı: <strong>${bes.governance.account_count}</strong> (Önerilen: 3–4) · Devlet Katkısı: <strong class="mono">${fmtPctFromRatio(bes.governance.current_state_contribution_rate)}</strong> · Aylık Hedef Katkı: <strong class="mono">${fmtUsd(bes.monthly_contribution_usd)}</strong>
        </p>
        ${bes.governance.warning ? `<div class="alert warn" style="margin:.6rem 0;">${esc(bes.governance.warning)}</div>` : ""}

        <form id="form-bes-reb" class="form-grid" style="margin:.8rem 0;" novalidate>
          <div class="field">
            <label for="bes-acc">BES Hesabı</label>
            <input id="bes-acc" name="account_name" type="text" required value="BES-Hesap-3" data-error="err-bes-acc" />
            <div id="err-bes-acc" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Hesap adı gerekli.</div>
          </div>
          <div class="field">
            <label for="bes-from">Eski Dağılım</label>
            <input id="bes-from" name="from_allocation" type="text" required value='{"altin":50,"hisse":50}' />
          </div>
          <div class="field">
            <label for="bes-to">Yeni Dağılım</label>
            <input id="bes-to" name="to_allocation" type="text" required value='{"altin":35,"hisse":65}' />
          </div>
          <div class="field">
            <label for="bes-note">Gerekçe</label>
            <input id="bes-note" name="note" type="text" placeholder="Döngüsel ağırlık değişimi" />
          </div>
          <div class="field">
            <button type="submit" class="btn btn-primary" ${bes.governance.can_rebalance ? "" : "disabled"}>Değişiklik Kaydet</button>
          </div>
        </form>

        <div tabindex="0" role="region" aria-labelledby="bes-events-caption" class="table-wrapper">
          <table class="data-table">
            <caption id="bes-events-caption">${bes.calendar_year} Yılı BES Fon Dağılım Değişiklikleri</caption>
            <thead>
              <tr>
                <th scope="col">Hesap</th>
                <th scope="col">Tarih</th>
                <th scope="col">Eski</th>
                <th scope="col">Yeni</th>
                <th scope="col">Not</th>
              </tr>
            </thead>
            <tbody>${besRows || `<tr><td colspan="5" class="text-muted">Bu yıl kayıtlı değişiklik yok.</td></tr>`}</tbody>
          </table>
        </div>
      </section>

      <section class="card">
        <h2>Eurobond Kupon Bölüşümü (R-09-01)</h2>
        <p class="kpi-sub">Anapara erimesini önlemek için gelen USD kuponun en az <strong>%50'si</strong> yeniden yatırıma, en fazla <strong>%50'si</strong> harcamaya ayrılır.</p>
        <form id="form-eurobond" class="form-grid" style="margin:.8rem 0;" novalidate>
          <div class="field">
            <label for="eb-coupon">Gelen Kupon Tutarı (USD)</label>
            <span class="hint">Örn: 840.00 veya 1000.00</span>
            <input id="eb-coupon" name="coupon_usd" type="text" inputmode="decimal" value="${esc(eurobond.coupon_usd)}" required pattern="^[0-9]+(\\.[0-9]+)?$" data-error="err-eb" />
            <div id="err-eb" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Pozitif USD kupon tutarı girin.</div>
          </div>
          <div class="field">
            <button type="submit" class="btn btn-good">Kuponu Bölüştür</button>
          </div>
        </form>
        <div id="eurobond-result">
          <div class="grid-2">
            <div class="alert good">
              <div class="kpi-label">Zorunlu Yeniden Yatırım (%50)</div>
              <div class="kpi-value">${fmtUsd(eurobond.mandatory_reinvest_usd)}</div>
            </div>
            <div class="alert">
              <div class="kpi-label">Maks. Harcanabilir (%50)</div>
              <div class="kpi-value">${fmtUsd(eurobond.max_spendable_usd)}</div>
            </div>
          </div>
        </div>
      </section>
    </div>
  `;

  wireFormValidation(container);

  container.querySelector<HTMLFormElement>("#form-fund-alloc")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const form = e.currentTarget as HTMLFormElement;
    if (!form.checkValidity()) return;
    const budget = (new FormData(form).get("monthly_budget_usd") ?? "450").toString();
    try {
      const next = await api.fundAllocator({ monthly_budget_usd: budget });
      const bodyEl = container.querySelector("#fund-alloc-body");
      const totEl = container.querySelector("#fund-total-label");
      if (bodyEl) bodyEl.innerHTML = renderAllocRows(next.slices);
      if (totEl) totEl.textContent = fmtUsd(next.total_allocated_usd);
      onToast(`9 fon dağıtımı ${fmtUsd(next.total_allocated_usd)} için güncellendi.`, "good");
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Dağıtım hatası", "danger");
    }
  });

  container.querySelector<HTMLFormElement>("#form-eurobond")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const form = e.currentTarget as HTMLFormElement;
    if (!form.checkValidity()) return;
    const coupon = (new FormData(form).get("coupon_usd") ?? "1000").toString();
    try {
      const res = await api.eurobondSplit(coupon);
      const out = container.querySelector("#eurobond-result");
      if (out) {
        out.innerHTML = `<div class="grid-2">
          <div class="alert good">
            <div class="kpi-label">Zorunlu Yeniden Yatırım (%50)</div>
            <div class="kpi-value">${fmtUsd(res.mandatory_reinvest_usd)}</div>
          </div>
          <div class="alert">
            <div class="kpi-label">Maks. Harcanabilir (%50)</div>
            <div class="kpi-value">${fmtUsd(res.max_spendable_usd)}</div>
          </div>
        </div>`;
      }
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Eurobond hesaplama hatası", "danger");
    }
  });

  container.querySelector<HTMLFormElement>("#form-bes-reb")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const form = e.currentTarget as HTMLFormElement;
    if (!form.checkValidity()) return;
    const fd = new FormData(form);
    try {
      await api.createBesRebalance({
        account_name: fd.get("account_name"),
        from_allocation: fd.get("from_allocation"),
        to_allocation: fd.get("to_allocation"),
        note: fd.get("note") || "",
      });
      onToast("BES fon dağılım değişikliği kaydedildi ve audit_log'a işlendi.", "good");
      await renderFundsScreen(container, onToast);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "BES kaydı reddedildi", "danger");
    }
  });
}
