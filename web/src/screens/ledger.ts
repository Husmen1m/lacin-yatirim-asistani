import { api, ASSET_LABELS, esc, fmtUsd } from "../api";
import { wireFormValidation } from "../ux";

export async function renderLedgerScreen(
  container: HTMLElement,
  onToast: (msg: string, kind: "good" | "danger") => void,
  onRefresh: () => void,
): Promise<void> {
  const [posData, fillsData, summary] = await Promise.all([
    api.positions(),
    api.fills(),
    api.summary(),
  ]);

  const today = new Date().toISOString().slice(0, 10);

  const posRows = posData.positions
    .map((p) => {
      const pnlNum = p.unrealized_real_pnl_usd ? Number(p.unrealized_real_pnl_usd) : 0;
      const pnlClass = pnlNum >= 0 ? "text-good" : "text-danger";
      const zcBadge = p.is_zero_cost
        ? `<span class="tag good">SIFIR MALİYET</span>`
        : `<span class="tag">${fmtUsd(p.remaining_capital_at_risk_usd)} riskte</span>`;
      return `<tr>
        <th scope="row">${esc(p.symbol)}</th>
        <td data-label="Sınıf">${esc(ASSET_LABELS[p.asset_class] ?? p.asset_class)}</td>
        <td data-label="Miktar" class="mono">${esc(p.quantity)}</td>
        <td data-label="Nominal Ort. USD" class="mono">${fmtUsd(p.avg_nominal_unit_cost_usd)}</td>
        <td data-label="%3 Reel Ort. USD" class="mono">${fmtUsd(p.avg_real_unit_cost_usd)}</td>
        <td data-label="Güncel Fiyat USD" class="mono">${fmtUsd(p.market_price_usd)}</td>
        <td data-label="Piyasa Değeri" class="mono">${fmtUsd(p.market_value_usd)}</td>
        <td data-label="Reel Kâr/Zarar" class="mono ${pnlClass}">${fmtUsd(p.unrealized_real_pnl_usd)}</td>
        <td data-label="Reel Çarpan" class="mono">${p.real_multiple ? `${esc(p.real_multiple)}×` : "—"}</td>
        <td data-label="Sıfır Maliyet">${zcBadge}</td>
      </tr>`;
    })
    .join("");

  const recentFills = [...fillsData.fills]
    .reverse()
    .slice(0, 20)
    .map(
      (f) => `<tr>
        <th scope="row" class="mono">${esc(f.trade_date)}</th>
        <td data-label="Sembol" class="mono">${esc(f.symbol)}</td>
        <td data-label="Yön"><span class="tag ${f.side === "BUY" ? "accent" : "warn"}">${f.side === "BUY" ? "ALIŞ" : "SATIŞ"}</span></td>
        <td data-label="Adet" class="mono">${esc(f.quantity)}</td>
        <td data-label="Birim Fiyat" class="mono">${esc(f.unit_price)} ${esc(f.currency)}</td>
        <td data-label="Kur" class="mono">${esc(f.usd_try_rate)}</td>
        <td data-label="Birim Maliyet USD" class="mono">${fmtUsd(f.unit_cost_usd)}</td>
        <td data-label="Hedef Çarpan" class="mono">${f.target_exit_mult ? `${esc(f.target_exit_mult)}×` : "—"}</td>
        <td data-label="Not">${esc(f.note)}</td>
      </tr>`,
    )
    .join("");

  container.innerHTML = `
    <div class="screen-header">
      <div>
        <h1>Dolar Bazlı Defter &amp; %3 Reel Maliyet (R-04-01 / R-04-02)</h1>
        <p>Tüm pozisyonlar <code>fills</code> tablosundan deterministik FIFO ve yıllık %${(Number(posData.annual_usd_inflation_rate) * 100).toFixed(0)} USD enflasyon düzeltmesiyle türetilir.</p>
      </div>
    </div>

    <div class="grid-2">
      <section class="card">
        <h2>Yeni Gerçekleşen İşlem (Fill) Ekle</h2>
        <form id="form-add-fill" class="form-grid" novalidate>
          <div class="field">
            <label for="fill-date">İşlem Tarihi</label>
            <span class="hint">YYYY-AA-GG (R-04-02)</span>
            <input id="fill-date" name="trade_date" type="date" value="${today}" required data-error="err-fill-date" />
            <div id="err-fill-date" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Geçerli bir işlem tarihi seçin.</div>
          </div>
          <div class="field">
            <label for="fill-symbol">Sembol</label>
            <span class="hint">Hisse, fon, altın veya varlık kodu</span>
            <input id="fill-symbol" name="symbol" type="text" required pattern="[A-Za-z0-9._\\-]{2,20}" placeholder="Varlık kodu..." data-error="err-fill-symbol" />
            <div id="err-fill-symbol" class="error-msg"><span role="img" aria-label="Hata">⚠</span> 2–20 karakter geçerli sembol girin.</div>
          </div>
          <div class="field">
            <label for="fill-class">Varlık Sınıfı</label>
            <span class="hint">Yol A çoklu varlık</span>
            <select id="fill-class" name="asset_class">
              <option value="BIST_EQUITY">BIST Hisse</option>
              <option value="FUND">TEFAS Fon</option>
              <option value="BES">BES</option>
              <option value="GOLD">Altın</option>
              <option value="SILVER">Gümüş</option>
              <option value="PLATINUM">Platin</option>
              <option value="EUROBOND">Eurobond</option>
            </select>
          </div>
          <div class="field">
            <label for="fill-side">İşlem Yönü</label>
            <span class="hint">Alış veya Satış</span>
            <select id="fill-side" name="side">
              <option value="BUY">ALIŞ (BUY)</option>
              <option value="SELL">SATIŞ (SELL)</option>
            </select>
          </div>
          <div class="field">
            <label for="fill-qty">Miktar (Adet/Gram)</label>
            <span class="hint">Pozitif ondalık</span>
            <input id="fill-qty" name="quantity" type="text" inputmode="decimal" required pattern="^[0-9]+(\\.[0-9]+)?$" placeholder="100" data-error="err-fill-qty" />
            <div id="err-fill-qty" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Pozitif bir miktar girin (örn. 100).</div>
          </div>
          <div class="field">
            <label for="fill-price">Birim Fiyat</label>
            <span class="hint">İşlem para biriminde</span>
            <input id="fill-price" name="unit_price" type="text" inputmode="decimal" required pattern="^[0-9]+(\\.[0-9]+)?$" placeholder="36.50" data-error="err-fill-price" />
            <div id="err-fill-price" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Pozitif birim fiyat girin (örn. 36.50).</div>
          </div>
          <div class="field">
            <label for="fill-curr">Para Birimi</label>
            <span class="hint">TRY otomatik USD'ye çevrilir</span>
            <select id="fill-curr" name="currency">
              <option value="TRY">TRY</option>
              <option value="USD">USD</option>
            </select>
          </div>
          <div class="field">
            <label for="fill-fx">USD/TRY Kuru</label>
            <span class="hint">Varsayılan güncel kur</span>
            <input id="fill-fx" name="usd_try_rate" type="text" inputmode="decimal" value="${esc(summary.usd_try_rate)}" required pattern="^[0-9]+(\\.[0-9]+)?$" data-error="err-fill-fx" />
            <div id="err-fill-fx" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Pozitif USD/TRY kuru girin.</div>
          </div>
          <div class="field">
            <label for="fill-mult">Hedef Çarpan (4. Kolon)</label>
            <span class="hint">Opsiyonel (örn. 3.0)</span>
            <input id="fill-mult" name="target_exit_mult" type="text" inputmode="decimal" placeholder="3.0" />
          </div>
          <div class="field">
            <label for="fill-note">Not</label>
            <span class="hint">Kademe / gerekçe</span>
            <input id="fill-note" name="note" type="text" placeholder="Kademeli toplama" />
          </div>
          <div class="field">
            <button type="submit" class="btn btn-primary">İşlemi Deftere Kaydet</button>
          </div>
        </form>
      </section>

      <section class="card">
        <h2>Nakit Hareketi Ekle (cash_ledger)</h2>
        <form id="form-add-cash" class="form-grid" novalidate>
          <div class="field">
            <label for="cash-bucket">Nakit Kovası</label>
            <span class="hint">Hangi sepete işlensin</span>
            <select id="cash-bucket" name="account_bucket">
              <option value="OPPORTUNITY_FUND">Yedek Akçe (Fırsat Fonu)</option>
              <option value="BROKER_CASH">Aracı Kurum Nakdi</option>
              <option value="EMERGENCY_SHORT">Acil Fon (Kısa)</option>
              <option value="EMERGENCY_LONG">Acil Fon (Uzun)</option>
              <option value="BES_CASH">BES Nakit</option>
              <option value="EUROBOND_COUPON">Eurobond Kupon</option>
              <option value="DAILY_CASH">Günlük Nakit</option>
            </select>
          </div>
          <div class="field">
            <label for="cash-type">Hareket Türü</label>
            <span class="hint">Yatırım / kupon / çekim</span>
            <select id="cash-type" name="entry_type">
              <option value="DEPOSIT">Para Yatırma (DEPOSIT)</option>
              <option value="WITHDRAWAL">Çekim (WITHDRAWAL)</option>
              <option value="COUPON_INCOME">Kupon Geliri (COUPON_INCOME)</option>
              <option value="DIVIDEND_INCOME">Temettü Geliri (DIVIDEND_INCOME)</option>
              <option value="TRANSFER_IN">Transfer Giriş</option>
            </select>
          </div>
          <div class="field">
            <label for="cash-amount">Tutar</label>
            <span class="hint">Çekim tutarı otomatik eksi (-) işlenir</span>
            <input id="cash-amount" name="amount" type="text" inputmode="decimal" required pattern="^-?[0-9]+(\\.[0-9]+)?$" placeholder="500.00" data-error="err-cash-amount" />
            <div id="err-cash-amount" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Geçerli sayısal tutar girin.</div>
          </div>
          <div class="field">
            <label for="cash-curr">Para Birimi</label>
            <span class="hint">USD veya TRY</span>
            <select id="cash-curr" name="currency">
              <option value="USD">USD</option>
              <option value="TRY">TRY</option>
            </select>
          </div>
          <div class="field">
            <label for="cash-note">Açıklama</label>
            <span class="hint">Denetim izi notu</span>
            <input id="cash-note" name="note" type="text" placeholder="Aylık tasarruf aktarımı" />
          </div>
          <div class="field">
            <button type="submit" class="btn btn-good">Nakit Hareketi Kaydet</button>
          </div>
        </form>
      </section>
    </div>

    <section class="card">
      <h2>Açık Pozisyonlar — Nominal &amp; %3 USD Enflasyonlu Reel Maliyet</h2>
      <div tabindex="0" role="region" aria-labelledby="positions-caption" class="table-wrapper">
        <table class="data-table">
          <caption id="positions-caption">Toplam ${posData.positions.length} pozisyon (Değerleme tarihi: ${esc(posData.as_of)})</caption>
          <thead>
            <tr>
              <th scope="col">Sembol</th>
              <th scope="col">Sınıf</th>
              <th scope="col">Miktar</th>
              <th scope="col">Nominal Ort. USD</th>
              <th scope="col">%3 Reel Ort. USD</th>
              <th scope="col">Güncel USD</th>
              <th scope="col">Piyasa Değeri</th>
              <th scope="col">Reel Kâr/Zarar</th>
              <th scope="col">Reel Çarpan</th>
              <th scope="col">Sıfır Maliyet</th>
            </tr>
          </thead>
          <tbody>${posRows}</tbody>
        </table>
      </div>
    </section>

    <section class="card">
      <h2>Son Gerçekleşen İşlemler (fills — append-only)</h2>
      <div tabindex="0" role="region" aria-labelledby="fills-caption" class="table-wrapper">
        <table class="data-table">
          <caption id="fills-caption">Toplam ${fillsData.fills.length} kayıt (son 20 gösteriliyor)</caption>
          <thead>
            <tr>
              <th scope="col">Tarih</th>
              <th scope="col">Sembol</th>
              <th scope="col">Yön</th>
              <th scope="col">Adet</th>
              <th scope="col">Birim Fiyat</th>
              <th scope="col">USD/TRY</th>
              <th scope="col">Birim USD</th>
              <th scope="col">Hedef Çarpan</th>
              <th scope="col">Not</th>
            </tr>
          </thead>
          <tbody>${recentFills}</tbody>
        </table>
      </div>
    </section>
  `;

  wireFormValidation(container);

  const fillForm = container.querySelector<HTMLFormElement>("#form-add-fill");
  fillForm?.addEventListener("submit", async (e) => {
    e.preventDefault();
    if (!fillForm.checkValidity()) {
      const firstInvalid = fillForm.querySelector<HTMLElement>(":invalid");
      firstInvalid?.focus();
      return;
    }
    const fd = new FormData(fillForm);
    try {
      await api.createFill({
        trade_date: fd.get("trade_date"),
        symbol: String(fd.get("symbol") ?? "").toUpperCase(),
        asset_class: fd.get("asset_class"),
        side: fd.get("side"),
        quantity: fd.get("quantity"),
        unit_price: fd.get("unit_price"),
        currency: fd.get("currency"),
        usd_try_rate: fd.get("usd_try_rate"),
        target_exit_mult: fd.get("target_exit_mult") || null,
        note: fd.get("note") || "",
      });
      onToast("İşlem deftere ve hash zincirli audit_log'a kaydedildi.", "good");
      onRefresh();
    } catch (err) {
      onToast(err instanceof Error ? err.message : "İşlem kaydedilemedi", "danger");
    }
  });

  const cashForm = container.querySelector<HTMLFormElement>("#form-add-cash");
  cashForm?.addEventListener("submit", async (e) => {
    e.preventDefault();
    if (!cashForm.checkValidity()) {
      const firstInvalid = cashForm.querySelector<HTMLElement>(":invalid");
      firstInvalid?.focus();
      return;
    }
    const fd = new FormData(cashForm);
    try {
      await api.createCash({
        account_bucket: fd.get("account_bucket"),
        entry_type: fd.get("entry_type"),
        currency: fd.get("currency"),
        amount: fd.get("amount"),
        note: fd.get("note") || "",
      });
      onToast("Nakit hareketi cash_ledger ve audit_log'a eklendi.", "good");
      onRefresh();
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Nakit kaydı başarısız", "danger");
    }
  });
}
