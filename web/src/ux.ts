// Modern Web Guidance UX primitives:
// 1. Two-state dark mode toggle synced with <meta name="color-scheme"> + localStorage + storage event
// 2. After-interaction validation (:user-invalid + aria-invalid + dynamic aria-describedby + live region)
// 3. Native <dialog> fallback (reset returnValue + closedby="any" pointer-position fallback)
// 4. Crisp zero-dependency SVG charts

const STORAGE_KEY = "color-scheme";

function getSystemScheme(): "light" | "dark" {
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

function getMetaEl(): HTMLMetaElement | null {
  return document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
}

function applySchemeMeta(stored: string | null): void {
  const meta = getMetaEl();
  if (!meta) return;
  meta.content = stored === "light" || stored === "dark" ? stored : "light dark";
}

export function initThemeToggle(button: HTMLButtonElement): void {
  const readStored = (): string | null => {
    try {
      return localStorage.getItem(STORAGE_KEY);
    } catch {
      return null;
    }
  };

  applySchemeMeta(readStored());

  button.addEventListener("click", () => {
    const stored = readStored();
    const system = getSystemScheme();
    const currentlyRendered = stored === "light" || stored === "dark" ? stored : system;
    const target = currentlyRendered === "dark" ? "light" : "dark";

    if (target === system) {
      try {
        localStorage.removeItem(STORAGE_KEY);
      } catch {
        // ignore storage errors
      }
      applySchemeMeta(null);
    } else {
      try {
        localStorage.setItem(STORAGE_KEY, target);
      } catch {
        // ignore storage errors
      }
      applySchemeMeta(target);
    }
  });

  window.addEventListener("storage", (e) => {
    if (e.key === STORAGE_KEY) {
      applySchemeMeta(e.newValue);
    }
  });
}

// Single polite live region for accessible error announcements (validate-input-after-interaction)
let announcerEl: HTMLDivElement | null = null;
let announceTimer: number | undefined;
let announcedField: Element | null = null;
const flaggedFields = new WeakSet<Element>();
const announcedFields = new WeakSet<Element>();

function ensureAnnouncer(): HTMLDivElement {
  if (!announcerEl) {
    announcerEl = document.createElement("div");
    announcerEl.setAttribute("aria-live", "polite");
    announcerEl.className = "visually-hidden";
    document.body.append(announcerEl);
  }
  return announcerEl;
}

function linkError(el: HTMLElement, shown: boolean): void {
  const errorId = el.dataset.error;
  if (!errorId) return;
  const ids = (el.getAttribute("aria-describedby") ?? "")
    .split(/\s+/)
    .filter((id) => id && id !== errorId);
  if (shown) ids.push(errorId);
  if (ids.length) el.setAttribute("aria-describedby", ids.join(" "));
  else el.removeAttribute("aria-describedby");
}

function announceError(el: HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement): void {
  const errorId = el.dataset.error;
  if (!errorId) return;
  const errNode = document.getElementById(errorId);
  if (!errNode) return;
  const label = el.labels?.[0]?.textContent?.trim();
  const announcer = ensureAnnouncer();
  window.clearTimeout(announceTimer);
  announcer.textContent = "";
  announcedField = el;
  announceTimer = window.setTimeout(() => {
    announcer.textContent = `${label ? `${label}: ` : ""}${errNode.textContent?.trim() ?? ""}`;
  }, 450);
}

export function wireFormValidation(root: ParentNode): void {
  const supportsUserInvalid =
    typeof CSS !== "undefined" && CSS.supports("selector(:user-invalid)");
  const dirtyMap = new WeakMap<Element, { interacted: boolean; blurred: boolean }>();

  const syncControl = (target: EventTarget | null, announce = false): void => {
    if (
      !(
        target instanceof HTMLInputElement ||
        target instanceof HTMLSelectElement ||
        target instanceof HTMLTextAreaElement
      )
    ) {
      return;
    }
    const invalid = supportsUserInvalid
      ? target.matches(":user-invalid")
      : target.classList.contains("user-invalid-fallback");
    if (invalid) {
      if (announce && !announcedFields.has(target)) {
        announceError(target);
        announcedFields.add(target);
      }
      target.setAttribute("aria-invalid", "true");
      linkError(target, true);
      flaggedFields.add(target);
    } else if (flaggedFields.has(target) || target.getAttribute("aria-invalid") !== "true") {
      target.setAttribute("aria-invalid", "false");
      linkError(target, false);
      flaggedFields.delete(target);
      announcedFields.delete(target);
      if (announcedField === target) {
        window.clearTimeout(announceTimer);
        ensureAnnouncer().textContent = "";
      }
    }
  };

  root.querySelectorAll("input, select, textarea").forEach((el) => {
    if (!el.hasAttribute("aria-invalid")) {
      el.setAttribute("aria-invalid", "false");
    }
  });

  root.addEventListener(
    "blur",
    (e) => {
      const t = e.target;
      if (
        !supportsUserInvalid &&
        (t instanceof HTMLInputElement ||
          t instanceof HTMLSelectElement ||
          t instanceof HTMLTextAreaElement)
      ) {
        const st = dirtyMap.get(t) ?? { interacted: false, blurred: false };
        st.blurred = true;
        dirtyMap.set(t, st);
        if (st.interacted) {
          t.classList.toggle("user-invalid-fallback", !t.validity.valid);
        }
      }
      syncControl(t, true);
    },
    true,
  );

  root.addEventListener("input", (e) => {
    const t = e.target;
    if (
      !supportsUserInvalid &&
      (t instanceof HTMLInputElement ||
        t instanceof HTMLSelectElement ||
        t instanceof HTMLTextAreaElement)
    ) {
      const st = dirtyMap.get(t) ?? { interacted: false, blurred: false };
      st.interacted = true;
      dirtyMap.set(t, st);
      if (st.blurred) {
        t.classList.toggle("user-invalid-fallback", !t.validity.valid);
      }
    }
    syncControl(t, false);
  });

  root.addEventListener(
    "change",
    (e) => {
      syncControl(e.target, true);
    },
    true,
  );

  root.addEventListener(
    "invalid",
    (e) => {
      const t = e.target;
      if (t instanceof HTMLElement) {
        if (!supportsUserInvalid) t.classList.add("user-invalid-fallback");
        announcedFields.add(t);
        syncControl(t, false);
      }
    },
    true,
  );
}

// Native <dialog> helper (modern-web-guidance: dialog)
export function setupDialog(dialog: HTMLDialogElement): void {
  if (dialog.dataset.wired === "1") return;
  dialog.dataset.wired = "1";

  dialog.addEventListener("close", () => {
    // Always reset returnValue so stale values never leak on Esc dismissal
    dialog.returnValue = "";
  });

  if (!("closedBy" in HTMLDialogElement.prototype) && dialog.getAttribute("closedby") === "any") {
    const outside = (e: PointerEvent) => {
      const r = dialog.getBoundingClientRect();
      return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
    };
    let pressedOutside = false;
    dialog.addEventListener("pointerdown", (e) => {
      pressedOutside = outside(e);
    });
    dialog.addEventListener("pointerup", (e) => {
      if (pressedOutside && outside(e)) dialog.close();
    });
  }
}

export function renderSparklineSvg(values: string[], inAcc: boolean): string {
  const nums = values.map(Number).filter((n) => Number.isFinite(n));
  if (nums.length < 2) return `<span class="text-muted">—</span>`;
  const w = 112;
  const h = 30;
  const min = Math.min(...nums);
  const max = Math.max(...nums);
  const span = max - min || 1;
  const pts = nums
    .map((v, i) => {
      const x = ((i / (nums.length - 1)) * (w - 4) + 2).toFixed(1);
      const y = (h - 3 - ((v - min) / span) * (h - 6)).toFixed(1);
      return `${x},${y}`;
    })
    .join(" ");
  const color = inAcc ? "var(--good)" : "var(--accent)";
  return `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" role="img" aria-label="USD fiyat trendi">
    <polyline fill="none" stroke="${color}" stroke-width="2" points="${pts}" />
  </svg>`;
}

export function renderSimulatorChartSvg(
  curve: Array<{ date: string; lump_sum_usd: string; lacin_yol_a_usd: string }>,
): string {
  if (curve.length < 2) return "";
  const w = 780;
  const h = 280;
  const padL = 66;
  const padR = 46;
  const padT = 18;
  const padB = 34;

  const lsVals = curve.map((c) => Number(c.lump_sum_usd));
  const laVals = curve.map((c) => Number(c.lacin_yol_a_usd));
  const all = [...lsVals, ...laVals];
  const minVal = Math.min(...all) * 0.94;
  const maxVal = Math.max(...all) * 1.04;
  const span = maxVal - minVal || 1;

  const xPos = (i: number) => padL + (i / (curve.length - 1)) * (w - padL - padR);
  const yPos = (v: number) => h - padB - ((v - minVal) / span) * (h - padT - padB);

  const lsPts = lsVals.map((v, i) => `${xPos(i).toFixed(1)},${yPos(v).toFixed(1)}`).join(" ");
  const laPts = laVals.map((v, i) => `${xPos(i).toFixed(1)},${yPos(v).toFixed(1)}`).join(" ");

  const gridLines: string[] = [];
  for (let s = 0; s <= 4; s++) {
    const val = minVal + (span * s) / 4;
    const y = yPos(val).toFixed(1);
    gridLines.push(
      `<line x1="${padL}" y1="${y}" x2="${w - padR}" y2="${y}" stroke="var(--border)" stroke-dasharray="3 3" />`,
      `<text x="${padL - 8}" y="${Number(y) + 4}" text-anchor="end" font-size="11" fill="var(--muted)">$${Math.round(val).toLocaleString("tr-TR")}</text>`,
    );
  }

  const labelIndices = [0, Math.floor(curve.length / 2), curve.length - 1];
  const xLabels = labelIndices
    .map((idx) => {
      const x = xPos(idx).toFixed(1);
      return `<text x="${x}" y="${h - 10}" text-anchor="middle" font-size="11" fill="var(--muted)">${curve[idx].date}</text>`;
    })
    .join("");

  return `<svg class="chart-svg" viewBox="0 0 ${w} ${h}" role="img" aria-label="Tek Seferde Alım ile Laçin Yol A tarihsel portföy değeri kıyaslaması">
    ${gridLines.join("")}
    ${xLabels}
    <polyline fill="none" stroke="var(--muted)" stroke-width="2.5" stroke-dasharray="6 4" points="${lsPts}" />
    <polyline fill="none" stroke="var(--good)" stroke-width="3" points="${laPts}" />
    ${laVals
      .map(
        (v, i) =>
          `<circle cx="${xPos(i).toFixed(1)}" cy="${yPos(v).toFixed(1)}" r="3.5" fill="var(--good)" />`,
      )
      .join("")}
  </svg>`;
}
