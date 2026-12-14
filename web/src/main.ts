import { api, esc, fmtPctDirect, MarketPulse } from "./api";
import { renderApprovalsScreen } from "./screens/approvals";
import { renderCouncilScreen } from "./screens/council";
import { renderFundsScreen } from "./screens/funds";
import { renderHunterScreen } from "./screens/hunter";
import { renderLedgerScreen } from "./screens/ledger";
import { renderOverviewScreen } from "./screens/overview";
import { renderRadarScreen } from "./screens/radar";
import { renderSimulatorAndRagScreen } from "./screens/simulator";
import { initThemeToggle } from "./ux";

interface ScreenDef {
  id: string;
  label: string;
}

const SCREENS: ScreenDef[] = [
  { id: "council", label: "Asistan (Laçin+Dexter)" },
  { id: "overview", label: "Genel Bakış" },
  { id: "ledger", label: "USD Defter" },
  { id: "radar", label: "Fırsat Radarı" },
  { id: "hunter", label: "Avcı & Sıfır Maliyet" },
  { id: "funds", label: "Fon, BES & Rasyo" },
  { id: "approvals", label: "Onay & Audit" },
  { id: "simulator", label: "Simülatör & RAG" },
];

let currentScreen = "council";
let toastTimer: number | undefined;

function showToast(msg: string, kind: "good" | "danger"): void {
  let el = document.querySelector<HTMLDivElement>(".toast");
  if (!el) {
    el = document.createElement("div");
    el.setAttribute("role", "status");
    el.setAttribute("aria-live", "polite");
    document.body.append(el);
  }
  el.className = `toast ${kind}`;
  el.textContent = msg;
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    el?.remove();
  }, 4500);
}

function formatPulsePrice(price: string, unit: string): string {
  const n = Number(price);
  if (!Number.isFinite(n)) return `${price} ${unit}`;
  const digits = unit === "₺" && n < 100 ? 4 : n >= 1000 ? 0 : 2;
  const formatted = new Intl.NumberFormat("tr-TR", {
    maximumFractionDigits: digits,
    minimumFractionDigits: digits === 0 ? 0 : Math.min(2, digits),
  }).format(n);
  return unit === "$" ? `$${formatted}` : unit === "₺" ? `${formatted} ₺` : `${formatted} ${unit}`;
}

function renderMarketPulseBar(pulse: MarketPulse): void {
  const strip = document.querySelector<HTMLDivElement>("#market-pulse-items");
  const stamp = document.querySelector<HTMLSpanElement>("#market-pulse-stamp");
  if (!strip) return;

  const chips = pulse.items
    .map((item) => {
      const chg = item.change_1d_pct ? Number(item.change_1d_pct) : null;
      const chgCls = chg === null ? "" : chg > 0 ? "text-good" : chg < 0 ? "text-danger" : "";
      const chgHtml = item.change_1d_pct
        ? `<span class="pulse-chg mono ${chgCls}">${esc(fmtPctDirect(item.change_1d_pct))}</span>`
        : "";
      return `<div class="pulse-chip" title="Kaynak: ${esc(item.source)}">
        <span class="pulse-label">${esc(item.label)}</span>
        <span class="pulse-val mono">${esc(formatPulsePrice(item.price, item.unit))}</span>
        ${chgHtml}
      </div>`;
    })
    .join("");

  const ratios = `
    <div class="pulse-chip" title="Altın / Gümüş Paritesi">
      <span class="pulse-label">XAU/XAG</span>
      <span class="pulse-val mono">${esc(pulse.xau_xag_ratio)}×</span>
    </div>
    <div class="pulse-chip" title="Platin / Altın Paritesi">
      <span class="pulse-label">XPT/XAU</span>
      <span class="pulse-val mono">${esc(pulse.xpt_xau_ratio)}</span>
    </div>
  `;

  strip.innerHTML = chips + ratios;
  if (stamp) {
    const dt = new Date(pulse.fetched_at_utc);
    const localTime = Number.isNaN(dt.getTime())
      ? pulse.fetched_at_utc
      : dt.toLocaleTimeString("tr-TR", { hour: "2-digit", minute: "2-digit", second: "2-digit" });
    stamp.textContent = `Canlı · ${localTime}`;
  }
}

async function refreshMarketPulse(notify = false): Promise<void> {
  const btn = document.querySelector<HTMLButtonElement>("#btn-pulse-refresh");
  if (btn) btn.disabled = true;
  try {
    const pulse = await api.marketPulse();
    renderMarketPulseBar(pulse);
    if (notify) showToast("Canlı piyasa verileri güncellendi.", "good");
  } catch {
    const strip = document.querySelector<HTMLDivElement>("#market-pulse-items");
    if (strip && !strip.children.length) {
      strip.innerHTML = `<span class="kpi-sub">Canlı piyasa verisi alınamadı (önbellek/çevrimdışı mod).</span>`;
    }
  } finally {
    if (btn) btn.disabled = false;
  }
}

async function refreshBadges(): Promise<void> {
  try {
    const [health, pending] = await Promise.all([api.health(), api.proposals("PENDING")]);
    const pill = document.querySelector<HTMLSpanElement>("#health-pill");
    if (pill) {
      pill.className = `status-pill ${health.audit_chain.chain_valid ? "ok" : "danger"}`;
      pill.textContent = health.audit_chain.chain_valid
        ? `✓ Audit Geçerli (${health.audit_chain.total_events}) · ${health.rag_index.indexed_videos} Video`
        : "✗ Audit Zincir Hatası";
    }
    const badge = document.querySelector<HTMLSpanElement>("#pending-badge");
    if (badge) {
      const cnt = pending.proposals.length;
      badge.textContent = String(cnt);
      badge.hidden = cnt === 0;
    }
  } catch {
    const pill = document.querySelector<HTMLSpanElement>("#health-pill");
    if (pill) {
      pill.className = "status-pill danger";
      pill.textContent = "Sunucu Bağlantısı Yok";
    }
  }
}

async function renderCurrentScreen(): Promise<void> {
  const main = document.querySelector<HTMLElement>("#main-view");
  if (!main) return;

  document.querySelectorAll<HTMLButtonElement>(".nav-item").forEach((btn) => {
    const isCurrent = btn.dataset.screen === currentScreen;
    if (isCurrent) {
      btn.setAttribute("aria-current", "page");
      btn.scrollIntoView({ block: "nearest", inline: "nearest" });
    } else {
      btn.removeAttribute("aria-current");
    }
  });

  main.innerHTML = `<div class="card text-muted">Veriler yükleniyor...</div>`;

  try {
    const navigate = (id: string) => {
      currentScreen = id;
      window.location.hash = id;
      void renderCurrentScreen();
    };
    const refresh = () => {
      void refreshBadges();
      void renderCurrentScreen();
    };

    switch (currentScreen) {
      case "council":
        await renderCouncilScreen(main, showToast, navigate, () => void refreshBadges());
        break;
      case "overview":
        await renderOverviewScreen(main, showToast, navigate);
        break;
      case "ledger":
        await renderLedgerScreen(main, showToast, refresh);
        break;
      case "radar":
        await renderRadarScreen(main, showToast);
        break;
      case "hunter":
        await renderHunterScreen(main, showToast);
        break;
      case "funds":
        await renderFundsScreen(main, showToast);
        break;
      case "approvals":
        await renderApprovalsScreen(main, showToast, () => void refreshBadges());
        break;
      case "simulator":
        await renderSimulatorAndRagScreen(main, showToast);
        break;
      default:
        currentScreen = "overview";
        await renderOverviewScreen(main, showToast, navigate);
    }
  } catch (err) {
    const message = err instanceof Error ? err.message : "Beklenmeyen hata";
    main.innerHTML = `<div class="alert danger"><strong>Ekran yüklenemedi:</strong> ${esc(message)}</div>`;
  }
}

function bootstrap(): void {
  const root = document.querySelector<HTMLDivElement>("#app");
  if (!root) return;

  const hash = window.location.hash.replace(/^#/, "");
  if (SCREENS.some((s) => s.id === hash)) {
    currentScreen = hash;
  }

  root.innerHTML = `
    <header class="topbar">
      <div class="topbar-inner">
        <div class="brand">
          <div class="brand-mark" aria-hidden="true">LY</div>
          <div>
            <p class="brand-title">Laçin Yol A — Portföy Karar Destek Kokpiti</p>
            <p class="brand-sub">Tek Binary Rust + SQLite · %100 Deterministik · Sıfır Otomatik Emir</p>
          </div>
        </div>
        <div class="topbar-actions">
          <span id="health-pill" class="status-pill">Bağlanıyor...</span>
          <button type="button" class="btn btn-sm theme-toggle" id="btn-theme-toggle" aria-label="Tema değiştir">
            <span class="icon-to-dark">🌙 <span>Karanlık Tema</span></span>
            <span class="icon-to-light">☀️ <span>Aydınlık Tema</span></span>
          </button>
        </div>
      </div>
      <div class="main-nav-wrap">
        <nav class="main-nav" aria-label="Ana ekranlar">
          ${SCREENS.map(
            (s) => `<button type="button" class="nav-item" data-screen="${s.id}" ${s.id === currentScreen ? 'aria-current="page"' : ""}>
              <span>${esc(s.label)}</span>
              ${s.id === "approvals" ? `<span id="pending-badge" class="nav-badge" hidden>0</span>` : ""}
            </button>`,
          ).join("")}
        </nav>
      </div>
    </header>
    <section class="pulse-bar" aria-label="Canlı piyasa özeti">
      <div class="pulse-bar-inner">
        <div id="market-pulse-items" class="pulse-items">
          <span class="kpi-sub">Canlı piyasa verileri (USD/TRY, BIST 100, S&amp;P 500, Altın/Gümüş/Platin) çekiliyor...</span>
        </div>
        <div class="pulse-meta">
          <span id="market-pulse-stamp" class="kpi-sub mono"></span>
          <button type="button" class="btn btn-sm" id="btn-pulse-refresh" title="Canlı piyasa verilerini yenile">↻ Piyasa</button>
        </div>
      </div>
    </section>
    <main id="main-view" class="main-container" tabindex="-1"></main>
    <footer class="app-footer">
      <div class="app-footer-inner">
        <span>Bağımsız kişisel karar destek aracıdır (resmi bir Laçin Arıkan ürünü değildir) · Yatırım tavsiyesi değildir · Otomatik emir göndermez.</span>
        <span>Canlı piyasa verileri (Yahoo Finance / Google News) kişisel eğitim amaçlıdır · Dexter (<code>DEXTER_DIR</code>) opsiyonel harici kurulumdur.</span>
      </div>
    </footer>
  `;

  const themeBtn = document.querySelector<HTMLButtonElement>("#btn-theme-toggle");
  if (themeBtn) initThemeToggle(themeBtn);

  document.querySelector<HTMLButtonElement>("#btn-pulse-refresh")?.addEventListener("click", () => {
    void refreshMarketPulse(true);
  });

  document.querySelectorAll<HTMLButtonElement>(".nav-item").forEach((btn) => {
    btn.addEventListener("click", () => {
      const target = btn.dataset.screen;
      if (target && target !== currentScreen) {
        currentScreen = target;
        window.location.hash = target;
        void renderCurrentScreen();
      }
    });
  });

  window.addEventListener("hashchange", () => {
    const h = window.location.hash.replace(/^#/, "");
    if (SCREENS.some((s) => s.id === h) && h !== currentScreen) {
      currentScreen = h;
      void renderCurrentScreen();
    }
  });

  void refreshBadges();
  void refreshMarketPulse(false);
  void renderCurrentScreen();
}

bootstrap();
