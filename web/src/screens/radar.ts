import { api, esc, fmtPctDirect, fmtTry, fmtUsd } from "../api";
import { renderSparklineSvg, wireFormValidation } from "../ux";

let onlyAccumulation = false;

export async function renderRadarScreen(
  container: HTMLElement,
  onToast: (msg: string, kind: "good" | "danger") => void,
): Promise<void> {
  const radar = await api.radar(onlyAccumulation);

  const rows = radar.items
    .map((item) => {
      const statusBadge = item.quality.safe_halt
        ? `<span class="tag danger">GÜVENLİ DURUŞ</span>`
        : item.in_accumulation_zone
          ? `<span class="tag good">TOPLAMA BÖLGESİ</span>`
          : `<span class="tag">İZLEME</span>`;

      const r1 = item.range_1y ? fmtPctDirect(item.range_1y.distance_from_peak_pct) : "—";
      const r5 = item.range_5y ? fmtPctDirect(item.range_5y.distance_from_peak_pct) : "—";
      const rAll = item.range_all ? fmtPctDirect(item.range_all.distance_from_peak_pct) : "—";

      return `<tr>
        <th scope="row">${esc(item.symbol)}</th>
        <td data-label="Durum">${statusBadge}</td>
        <td data-label="USD Fiyat" class="mono">${fmtUsd(item.close_usd)}</td>
        <td data-label="TL Fiyat" class="mono">${fmtTry(item.close_try)}</td>
        <td data-label="Hedef Bandı" class="mono">${fmtUsd(item.target_buy_usd)}</td>
        <td data-label="1Y Zirveden" class="mono">${r1}</td>
        <td data-label="5Y Zirveden" class="mono ${Number(item.range_5y?.distance_from_peak_pct ?? 0) <= -35 ? "text-good" : ""}">${r5}</td>
        <td data-label="All Zirveden" class="mono">${rAll}</td>
        <td data-label="EMA 25 / 50" class="mono">${fmtUsd(item.ema_25)} / ${fmtUsd(item.ema_50)}</td>
        <td data-label="EMA 100 / 200" class="mono">${fmtUsd(item.ema_100)} / ${fmtUsd(item.ema_200)}</td>
        <td data-label="KAMA" class="mono">${fmtUsd(item.kama)}</td>
        <td data-label="52H Trend">${renderSparklineSvg(item.sparkline_usd, item.in_accumulation_zone)}</td>
        <td data-label="İşlem"><button type="button" class="btn btn-sm" data-remove-wl="${esc(item.symbol)}">Kaldır</button></td>
      </tr>`;
    })
    .join("");

  const reasonsCards = radar.items
    .filter((i) => i.in_accumulation_zone || i.quality.safe_halt)
    .map(
      (i) => `<article class="card">
        <h3>${esc(i.symbol)} ${i.quality.safe_halt ? `<span class="tag danger">GÜVENLİ DURUŞ</span>` : `<span class="tag good">TOPLAMA BÖLGESİ</span>`}</h3>
        <ul style="margin:.4rem 0 0;padding-left:1.15rem;font-size:.86rem;">
          ${(i.quality.safe_halt
            ? i.quality.issues.map((q) => `<li><strong>${esc(q.code)}:</strong> ${esc(q.message)}</li>`)
            : i.accumulation_reasons.map((r) => `<li>${esc(r)}</li>`)
          ).join("")}
        </ul>
      </article>`,
    )
    .join("");

  container.innerHTML = `
    <div class="screen-header">
      <div>
        <h1>Fırsat Radarı — Kendi İzleme Listeniz (R-04-03)</h1>
        <p>Eklediğiniz hisseler için dolar bazlı 1Y / 5Y / All zirve-dip uzaklığı, EMA 25/50/100/200, KAMA ve veri kalite kontrolü · Kur: <span class="mono">${esc(radar.usd_try_rate)}</span></p>
      </div>
      <div style="display:flex;gap:.6rem;align-items:center;flex-wrap:wrap;">
        <label style="display:inline-flex;align-items:center;gap:.45rem;font-size:.88rem;font-weight:600;cursor:pointer;">
          <input type="checkbox" id="chk-only-acc" ${onlyAccumulation ? "checked" : ""} />
          Yalnızca Toplama Bölgesi (${radar.accumulation_count})
        </label>
        <button type="button" class="btn btn-primary" id="btn-refresh-market">Verileri Yenile</button>
      </div>
    </div>

    <section class="card">
      <h2>Radara Hisse Ekle</h2>
      <form id="form-add-wl" class="form-grid" novalidate>
        <div class="field">
          <label for="wl-sym">Hisse Kodu</label>
          <span class="hint">BIST veya ABD kodu</span>
          <input id="wl-sym" name="symbol" type="text" required pattern="[A-Za-z0-9._\\-]{1,15}" placeholder="Hisse kodu..." data-error="err-wl-sym" />
          <div id="err-wl-sym" class="error-msg"><span role="img" aria-label="Hata">⚠</span> Geçerli bir hisse kodu girin.</div>
        </div>
        <div class="field">
          <label for="wl-mkt">Piyasa</label>
          <span class="hint">Otomatik algılar</span>
          <select id="wl-mkt" name="market">
            <option value="AUTO">Otomatik</option>
            <option value="BIST">BIST</option>
            <option value="US">ABD</option>
          </select>
        </div>
        <div class="field">
          <label for="wl-target">Hedef Alım Bandı USD (Opsiyonel)</label>
          <span class="hint">Avcı-Toplayıcı referansı</span>
          <input id="wl-target" name="target_buy_usd" type="text" inputmode="decimal" placeholder="Örn: 1.50" pattern="^([0-9]+(\\.[0-9]+)?)?$" />
        </div>
        <div class="field">
          <label for="wl-qty">Taban Aylık Lot (Opsiyonel)</label>
          <span class="hint">Standart kademe adedi</span>
          <input id="wl-qty" name="base_monthly_qty" type="text" inputmode="decimal" placeholder="Örn: 100" pattern="^([0-9]+(\\.[0-9]+)?)?$" />
        </div>
        <div class="field">
          <button type="submit" class="btn btn-good" id="btn-add-wl">Hisse Ekle &amp; Veriyi Çek</button>
        </div>
      </form>
    </section>

    <section class="card">
      <h2>Dolar Bazlı Teknik &amp; Döngü Tarama Tablosu</h2>
      ${
        radar.items.length
          ? `<div tabindex="0" role="region" aria-labelledby="radar-caption" class="table-wrapper">
              <table class="data-table">
                <caption id="radar-caption">${radar.total_count} hisse listeleniyor (${radar.accumulation_count} adet Toplama Bölgesinde)</caption>
                <thead>
                  <tr>
                    <th scope="col">Sembol</th>
                    <th scope="col">Durum</th>
                    <th scope="col">USD Fiyat</th>
                    <th scope="col">TL Fiyat</th>
                    <th scope="col">Hedef USD</th>
                    <th scope="col">1Y Zirveden</th>
                    <th scope="col">5Y Zirveden</th>
                    <th scope="col">All Zirveden</th>
                    <th scope="col">EMA 25 / 50</th>
                    <th scope="col">EMA 100 / 200</th>
                    <th scope="col">KAMA</th>
                    <th scope="col">52H Trend</th>
                    <th scope="col">İşlem</th>
                  </tr>
                </thead>
                <tbody>${rows}</tbody>
              </table>
            </div>`
          : `<div class="alert">İzleme listenizde henüz hisse yok. Yukarıdaki formdan takip etmek istediğiniz hisseleri ekleyebilirsiniz.</div>`
      }
    </section>

    ${reasonsCards ? `<div class="grid-3">${reasonsCards}</div>` : ""}
  `;

  wireFormValidation(container);

  container.querySelector<HTMLFormElement>("#form-add-wl")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const form = e.currentTarget as HTMLFormElement;
    if (!form.checkValidity()) {
      form.querySelector<HTMLElement>(":invalid")?.focus();
      return;
    }
    const btn = container.querySelector<HTMLButtonElement>("#btn-add-wl");
    const fd = new FormData(form);
    if (btn) {
      btn.disabled = true;
      btn.textContent = "Veri çekiliyor...";
    }
    try {
      await api.addWatchlist({
        symbol: String(fd.get("symbol") ?? "").toUpperCase(),
        market: fd.get("market") || "AUTO",
        target_buy_usd: String(fd.get("target_buy_usd") ?? "").trim() || null,
        base_monthly_qty: String(fd.get("base_monthly_qty") ?? "").trim() || null,
      });
      onToast("Hisse izleme listenize eklendi ve 5 yıllık USD verileri çekildi.", "good");
      await renderRadarScreen(container, onToast);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Hisse eklenemedi", "danger");
      if (btn) {
        btn.disabled = false;
        btn.textContent = "Hisse Ekle & Veriyi Çek";
      }
    }
  });

  container.querySelectorAll<HTMLButtonElement>("[data-remove-wl]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const sym = btn.dataset.removeWl ?? "";
      if (!sym) return;
      try {
        await api.removeWatchlist(sym);
        onToast(`${sym} izleme listenizden kaldırıldı.`, "good");
        await renderRadarScreen(container, onToast);
      } catch (err) {
        onToast(err instanceof Error ? err.message : "Kaldırılamadı", "danger");
      }
    });
  });

  container.querySelector<HTMLInputElement>("#chk-only-acc")?.addEventListener("change", (e) => {
    onlyAccumulation = (e.target as HTMLInputElement).checked;
    void renderRadarScreen(container, onToast);
  });

  container.querySelector("#btn-refresh-market")?.addEventListener("click", async () => {
    try {
      const r = await api.refreshMarket();
      onToast(
        `Veri kontrolü tamamlandı: ${r.updated_symbols.length} canlı, ${r.fallback_cache_symbols.length} yerel önbellek.`,
        r.safe_halt_symbols.length > 0 ? "danger" : "good",
      );
      await renderRadarScreen(container, onToast);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Yenileme hatası", "danger");
    }
  });
}
