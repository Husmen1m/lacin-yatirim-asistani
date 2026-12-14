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
  { id: "overview", label: "Kokpit" },
  { id: "council", label: "Asistan" },
  { id: "ledger", label: "USD Defter" },
  { id: "radar", label: "Fırsat Radarı" },
  { id: "hunter", label: "Avcı" },
  { id: "funds", label: "Fon & Rasyo" },
  { id: "approvals", label: "Onay & Audit" },
  { id: "simulator", label: "Simülatör" },
];

const LOGO_SVG = `
  <svg viewBox="0 0 36 36" fill="none" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
    <rect x="0.75" y="0.75" width="34.5" height="34.5" rx="7.25" fill="#0B0D10" stroke="#2B3340" stroke-width="1.5"/>
    <path d="M10.2 8.2H15.4V23.4H26V28H10.2V8.2Z" fill="#D4A853"/>
    <path d="M12.8 10.6V25.5H23.6" stroke="#0B0D10" stroke-width="1.35" stroke-linecap="square"/>
  </svg>
`;

const ICON_SUN = `
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <circle cx="12" cy="12" r="4"/>
    <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41"/>
  </svg>
`;

const ICON_MOON = `
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/>
  </svg>
`;

const ICON_REFRESH = `
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d="M21 12a9 9 0 1 1-2.64-6.36"/>
    <polyline points="21 3 21 9 15 9"/>
  </svg>
`;

let currentScreen = "overview";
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
  const digits = unit === "₺" && n < 100 ? 2 : n >= 1000 ? 0 : 2;
  const formatted = new Intl.NumberFormat("tr-TR", {
    maximumFractionDigits: digits,
    minimumFractionDigits: digits === 0 ? 0 : Math.min(2, digits),
  }).format(n);
  return unit === "$" ? `$${formatted}` : unit === "₺" ? `${formatted} ₺` : `${formatted} ${unit}`;
}

function renderMarketPulseBar(pulse: MarketPulse): void {
  const strip = document.querySelector<HTMLDivElement>("#market-pulse-items");
  const stamp = document.querySelector<HTMLSpanElement>("#market-pulse-stamp");

  if (strip) {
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
        <span class="pulse-val mono text-gold">${esc(pulse.xau_xag_ratio)}×</span>
      </div>
      <div class="pulse-chip" title="Platin / Altın Paritesi">
        <span class="pulse-label">XPT/XAU</span>
        <span class="pulse-val mono">${esc(pulse.xpt_xau_ratio)}</span>
      </div>
    `;

    strip.innerHTML = chips + ratios;
  }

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
      strip.innerHTML = `<span class="kpi-sub">Canlı piyasa verisi alınamadı (çevrimdışı mod).</span>`;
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
      pill.innerHTML = health.audit_chain.chain_valid
        ? `<span class="status-dot" aria-hidden="true"></span><span>Audit Geçerli · ${health.rag_index.indexed_videos} Video</span>`
        : `<span class="status-dot" aria-hidden="true"></span><span>Audit Zincir Hatası</span>`;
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
      pill.innerHTML = `<span class="status-dot" aria-hidden="true"></span><span>Bağlantı Yok</span>`;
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

  main.innerHTML = `<div class="card text-muted mono" style="font-size:.82rem;">Veriler yükleniyor...</div>`;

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
      case "overview":
        await renderOverviewScreen(main, showToast, navigate);
        break;
      case "council":
        await renderCouncilScreen(main, showToast, navigate, () => void refreshBadges());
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
        <button type="button" class="brand" id="btn-brand-home" aria-label="Laçin Yatırım Asistanı Ana Kokpit">
          <div class="brand-mark">${LOGO_SVG}</div>
          <div class="brand-text">
            <span class="brand-title">Laçin</span>
            <span class="brand-sub">Yatırım Asistanı</span>
          </div>
        </button>

        <nav class="main-nav" aria-label="Ana ekranlar">
          ${SCREENS.map(
            (s) => `<button type="button" class="nav-item" data-screen="${s.id}" ${s.id === currentScreen ? 'aria-current="page"' : ""}>
              <span>${esc(s.label)}</span>
              ${s.id === "approvals" ? `<span id="pending-badge" class="nav-badge" hidden>0</span>` : ""}
            </button>`,
          ).join("")}
        </nav>

        <div class="topbar-right">
          <span id="health-pill" class="status-pill"><span class="status-dot" aria-hidden="true"></span><span>Bağlanıyor</span></span>
          <button type="button" class="icon-btn theme-toggle" id="btn-theme-toggle" title="Açık / Koyu Tema Değiştir" aria-label="Açık / Koyu Tema Değiştir">
            <span class="icon-to-light">${ICON_SUN}</span>
            <span class="icon-to-dark">${ICON_MOON}</span>
          </button>
        </div>
      </div>
    </header>

    <section class="pulse-bar" aria-label="Canlı piyasa şeridi">
      <div class="pulse-bar-inner">
        <div id="market-pulse-items" class="pulse-items">
          <span class="kpi-sub mono">Canlı piyasa akışı bekleniyor...</span>
        </div>
        <div class="pulse-meta">
          <span id="market-pulse-stamp" class="kpi-sub mono"></span>
          <button type="button" class="icon-btn" id="btn-pulse-refresh" title="Canlı piyasa verilerini yenile" aria-label="Canlı piyasa verilerini yenile">
            ${ICON_REFRESH}
          </button>
        </div>
      </div>
    </section>

    <main id="main-view" class="main-container" tabindex="-1"></main>

    <footer class="app-footer">
      <div class="app-footer-inner">
        <span>Laçin Yatırım Asistanı · Bağımsız kişisel karar destek kokpiti · Yatırım tavsiyesi değildir · Sıfır otomatik emir.</span>
        <span>Tek Binary Rust + SQLite · Deterministik Kural Motoru · Canlı veri kaynakları eğitim amaçlıdır.</span>
      </div>
    </footer>
  `;

  const themeBtn = document.querySelector<HTMLButtonElement>("#btn-theme-toggle");
  if (themeBtn) initThemeToggle(themeBtn);

  document.querySelector<HTMLButtonElement>("#btn-brand-home")?.addEventListener("click", () => {
    if (currentScreen !== "overview") {
      currentScreen = "overview";
      window.location.hash = "overview";
      void renderCurrentScreen();
    }
  });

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
