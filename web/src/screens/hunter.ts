import { api, esc, fmtPctFromRatio, fmtUsd } from "../api";
import { wireFormValidation } from "../ux";

export async function renderHunterScreen(
  container: HTMLElement,
  onToast: (msg: string, kind: "good" | "danger") => void,
): Promise<void> {
  const [watchlists, posData, radar] = await Promise.all([
    api.watchlists(),
    api.positions(),
    api.radar(false),
  ]);

  const bistWatch = watchlists.items.filter((w) => w.asset_class === "BIST_EQUITY");
  const priceBySym = new Map(radar.items.map((r) => [r.symbol, r.close_usd]));
  const equityPositions = posData.positions.filter(
    (p) => p.asset_class === "BIST_EQUITY" && Number(p.quantity) > 0,
  );

  const firstBist = bistWatch[0];
  const defaultSym = firstBist?.symbol ?? "";
  const defaultTarget = firstBist?.target_buy_usd ?? "";
  const defaultCurrent = defaultSym ? (priceBySym.get(defaultSym) ?? "") : "";
  const defaultBaseQty = firstBist?.base_monthly_qty ?? "";

  container.innerHTML = `
    <div class="screen-header">
      <div>
        <h1>Avcı-Toplayıcı &amp; Sıfır Maliyet Simülatörü (R-05-01 / R-06-01..03)</h1>
        <p>Hedef USD bandına göre kademeli alış lot ölçekleme, %10/%15/%20/%25 satış + Sıfır Maliyet hesabı ve Sepetten Sepete eşleştirme.</p>
      </div>
    </div>

    <div class="grid-2">
      <section class="card">
        <h2>1. Avcı-Toplayıcı Kademeli Alış Hesaplayıcı (R-05-01)</h2>
        <form id="form-hunter" class="form-grid" novalidate>
          <div class="field">
            <label for="hg-symbol">Hisse Sembolü</label>
            <span class="hint">Kendi hisse kodunuzu yazın veya listeden seçin</span>
            <input id="hg-symbol" name="symbol" type="text" list="hg-wl-list" value="${esc(defaultSym)}" required pattern="[A-Za-z0-9._\\-]{1,15}" placeholder="Hisse kodu..." data-error="err-hg-sym" />
            <datalist id="hg-wl-list">
              ${bistWatch.map((w) => `<option value="${esc(w.symbol)}"></option>`).join("")}
            </datalist>
            <div id="err-hg-sym" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Geçerli bir sembol girin.</div>
          </div>
          <div class="field">
            <label for="hg-curr">Güncel Fiyat (USD)</label>
            <span class="hint">Anlık veya test fiyatı</span>
            <input id="hg-curr" name="current_usd" type="text" inputmode="decimal" value="${esc(defaultCurrent)}" required pattern="^[0-9]+(\\.[0-9]+)?$" placeholder="Örn: 1.20" data-error="err-hg-curr" />
            <div id="err-hg-curr" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Pozitif USD fiyat girin.</div>
          </div>
          <div class="field">
            <label for="hg-target">Hedef Alım Bandı (USD)</label>
            <span class="hint">5Y dip / toplama hedefi</span>
            <input id="hg-target" name="target_buy_usd" type="text" inputmode="decimal" value="${esc(defaultTarget)}" required pattern="^[0-9]+(\\.[0-9]+)?$" placeholder="Örn: 1.50" data-error="err-hg-target" />
            <div id="err-hg-target" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Pozitif hedef fiyat girin.</div>
          </div>
          <div class="field">
            <label for="hg-base">Taban Aylık Lot</label>
            <span class="hint">Bant içi 1.0× standart adet</span>
            <input id="hg-base" name="base_monthly_qty" type="text" inputmode="decimal" value="${esc(defaultBaseQty)}" required pattern="^[0-9]+(\\.[0-9]+)?$" placeholder="Örn: 100" data-error="err-hg-base" />
            <div id="err-hg-base" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Pozitif lot sayısı girin.</div>
          </div>
          <div class="field">
            <button type="submit" class="btn btn-primary">Lot Önerisini Hesapla</button>
          </div>
        </form>
        <div id="hunter-result" style="margin-top:1rem;"></div>
      </section>

      <section class="card">
        <h2>2. %10/%15/%20/%25 Satış, Sıfır Maliyet &amp; Sepetten Sepete</h2>
        ${
          equityPositions.length
            ? `<form id="form-staged-sell" class="form-grid" novalidate>
                <div class="field">
                  <label for="ss-symbol">Açık Pozisyon</label>
                  <span class="hint">Reel USD çarpanına göre</span>
                  <select id="ss-symbol" name="symbol">
                    ${equityPositions
                      .map(
                        (p) =>
                          `<option value="${esc(p.symbol)}">${esc(p.symbol)} (${p.real_multiple ? `${esc(p.real_multiple)}×` : "—"})</option>`,
                      )
                      .join("")}
                  </select>
                </div>
                <div class="field">
                  <label for="ss-tranche">Sıradaki Satış Kademesi</label>
                  <span class="hint">R-06-01: %10 → %15 → %20 → %25</span>
                  <select id="ss-tranche" name="completed_tranches">
                    <option value="0">1. Kademe (%10)</option>
                    <option value="1">2. Kademe (%15)</option>
                    <option value="2">3. Kademe (%20)</option>
                    <option value="3">4. Kademe (%25 — %30 sıfır maliyet kalır)</option>
                  </select>
                </div>
                <div class="field">
                  <label for="ss-price">Test Satış Fiyatı USD (Opsiyonel)</label>
                  <span class="hint">Boş bırakılırsa güncel piyasa fiyatı</span>
                  <input id="ss-price" name="override_price_usd" type="text" inputmode="decimal" placeholder="Opsiyonel test fiyatı" pattern="^([0-9]+(\\.[0-9]+)?)?$" data-error="err-ss-price" />
                  <div id="err-ss-price" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Geçerli ondalık USD fiyat girin.</div>
                </div>
                <div class="field">
                  <button type="submit" class="btn btn-good">Satış &amp; Sıfır Maliyet Simüle Et</button>
                </div>
              </form>
              <div id="staged-sell-result" style="margin-top:1rem;"></div>`
            : `<div class="alert">Defterinizde henüz açık hisse pozisyonu yok. <strong>USD Defter</strong> sekmesinden alış işlemi eklediğinizde burada kademeli satış &amp; Sıfır Maliyet simülasyonu aktif olur.</div>`
        }
      </section>
    </div>

    <section class="card">
      <h2>Avcı-Toplayıcı Ölçekleme Kuralları (R-05-01 Referans Tablosu)</h2>
      <div tabindex="0" role="region" aria-labelledby="hg-rules-caption" class="table-wrapper">
        <table class="data-table">
          <caption id="hg-rules-caption">Hedef USD bandından sapmaya göre deterministik lot çarpanları</caption>
          <thead>
            <tr>
              <th scope="col">Hedef Bandına Göre Sapma</th>
              <th scope="col">Lot Çarpanı</th>
              <th scope="col">Aksiyon</th>
            </tr>
          </thead>
          <tbody>
            <tr><th scope="row">&gt; +%30 (Pahalı / Hype Bölgesi)</th><td data-label="Çarpan" class="mono text-danger">0.00×</td><td data-label="Aksiyon">Kati Engel (FOMO Alışı Durdurulur)</td></tr>
            <tr><th scope="row">+%10 .. +%30</th><td data-label="Çarpan" class="mono">0.90× / 0.75× / 0.50×</td><td data-label="Aksiyon">Kademeli Lot Azaltma</td></tr>
            <tr><th scope="row">-%2 .. +%2 (Hedef Bandı)</th><td data-label="Çarpan" class="mono">1.00×</td><td data-label="Aksiyon">Standart Aylık Toplama</td></tr>
            <tr><th scope="row">-%20 İskonto</th><td data-label="Çarpan" class="mono text-good">1.25×</td><td data-label="Aksiyon">Avcı-Toplayıcı Lot Artırımı</td></tr>
            <tr><th scope="row">-%30 İskonto</th><td data-label="Çarpan" class="mono text-good">1.40×</td><td data-label="Aksiyon">Güçlü İskonto Toplama</td></tr>
            <tr><th scope="row">&lt;= -%50 Derin İskonto</th><td data-label="Çarpan" class="mono text-good">1.60×</td><td data-label="Aksiyon">Maksimum Kademeli Toplama</td></tr>
          </tbody>
        </table>
      </div>
    </section>
  `;

  wireFormValidation(container);

  const hgSymInput = container.querySelector<HTMLInputElement>("#hg-symbol");
  const hgCurrInput = container.querySelector<HTMLInputElement>("#hg-curr");
  const hgTargetInput = container.querySelector<HTMLInputElement>("#hg-target");
  const hgBaseInput = container.querySelector<HTMLInputElement>("#hg-base");

  const runHunter = async () => {
    const outEl = container.querySelector("#hunter-result");
    if (!outEl || !hgSymInput || !hgCurrInput || !hgTargetInput || !hgBaseInput) return;
    if (!hgSymInput.value.trim() || !hgCurrInput.value.trim() || !hgTargetInput.value.trim() || !hgBaseInput.value.trim()) {
      return;
    }
    try {
      const res = await api.hunterPreview({
        symbol: hgSymInput.value.trim().toUpperCase(),
        current_usd: hgCurrInput.value,
        target_buy_usd: hgTargetInput.value,
        base_monthly_qty: hgBaseInput.value,
      });
      if (res.blocked_overpriced) {
        outEl.innerHTML = `<div class="alert danger">
          <strong>ALIŞ ENGELLENDİ (+%30 Üst Sınır):</strong> Sapma <span class="mono">${fmtPctFromRatio(res.deviation_ratio)}</span>. Önerilen lot: <strong class="mono">0</strong>. Pazarlanan tepelerden alış yasaktır (R-05-01).
        </div>`;
      } else {
        outEl.innerHTML = `<div class="alert good">
          <strong>Önerilen Lot: <span class="mono">${esc(res.suggested_qty)}</span> adet</strong> (Çarpan: <span class="mono">${esc(res.lot_multiplier)}×</span>, Sapma: <span class="mono">${fmtPctFromRatio(res.deviation_ratio)}</span>)<br />
          ${res.proposal ? `<span>${esc(res.proposal.rationale)}</span>` : ""}
        </div>`;
      }
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Hesaplama hatası", "danger");
    }
  };

  hgSymInput?.addEventListener("change", () => {
    const sym = hgSymInput.value.trim().toUpperCase();
    const found = bistWatch.find((w) => w.symbol === sym);
    if (found && hgCurrInput && hgTargetInput && hgBaseInput) {
      hgCurrInput.value = priceBySym.get(found.symbol) ?? hgCurrInput.value;
      hgTargetInput.value = found.target_buy_usd ?? hgTargetInput.value;
      hgBaseInput.value = found.base_monthly_qty ?? hgBaseInput.value;
    }
  });

  container.querySelector<HTMLFormElement>("#form-hunter")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const form = e.currentTarget as HTMLFormElement;
    if (!form.checkValidity()) {
      form.querySelector<HTMLElement>(":invalid")?.focus();
      return;
    }
    void runHunter();
  });

  const runStagedSell = async () => {
    const outEl = container.querySelector("#staged-sell-result");
    const symSel = container.querySelector<HTMLSelectElement>("#ss-symbol");
    const trSel = container.querySelector<HTMLSelectElement>("#ss-tranche");
    const pxInp = container.querySelector<HTMLInputElement>("#ss-price");
    if (!outEl || !symSel || !trSel || !pxInp) return;
    try {
      const res = await api.stagedSellPreview({
        symbol: symSel.value,
        completed_tranches: Number(trSel.value),
        override_price_usd: pxInp.value.trim() ? pxInp.value.trim() : null,
      });
      if (!res.eligible || !res.plan) {
        outEl.innerHTML = `<div class="alert warn">
          <strong>${esc(res.symbol)}</strong> (Reel Çarpan: <span class="mono">${res.real_multiple ?? "—"}×</span>): ${esc(res.reason)}
        </div>`;
        return;
      }
      const sim = res.plan.simulation;
      const xfer = res.plan.transfer_proposal;
      outEl.innerHTML = `<div style="display:grid;gap:.65rem;">
        <div class="alert ${sim.achieves_zero_cost ? "good" : "warn"}">
          <strong>Kademe #${sim.tranche_index} (%${(Number(sim.tranche_ratio) * 100).toFixed(0)}):</strong>
          Satılacak: <strong class="mono">${esc(sim.sell_qty)}</strong> adet · Kalan: <strong class="mono">${esc(sim.remaining_qty_after_sell)}</strong> adet<br />
          Tahmini Net Tahsilat: <strong class="mono">${fmtUsd(sim.estimated_net_proceeds_usd)}</strong> · Kümülatif Tahsilat: <strong class="mono">${fmtUsd(sim.cumulative_proceeds_after_usd)}</strong> / Reel Maliyet: <span class="mono">${fmtUsd(sim.total_invested_real_usd)}</span><br />
          <strong>Sıfır Maliyet Durumu:</strong> ${sim.achieves_zero_cost ? `<span class="tag good">ULAŞILDI — Kalan Paylar Bedava!</span>` : `Riskteki Anapara: <span class="mono">${fmtUsd(sim.remaining_capital_at_risk_after_usd)}</span>`}
        </div>
        ${
          xfer
            ? `<div class="alert">
                <strong>Sepetten Sepete Eşleştirme (R-06-03):</strong><br />
                ${esc(xfer.rationale)} (Önerilen: <strong class="mono">${esc(xfer.symbol)}</strong> · ~${esc(xfer.suggested_qty ?? "—")} adet)
              </div>`
            : ""
        }
      </div>`;
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Simülasyon hatası", "danger");
    }
  };

  container
    .querySelector<HTMLFormElement>("#form-staged-sell")
    ?.addEventListener("submit", (e) => {
      e.preventDefault();
      void runStagedSell();
    });

  if (defaultSym && defaultCurrent && defaultTarget && defaultBaseQty) {
    await runHunter();
  }
  if (equityPositions.length > 0) {
    await runStagedSell();
  }
}
