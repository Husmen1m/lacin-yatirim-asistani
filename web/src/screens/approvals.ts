import { api, esc, fmtUsd, PROPOSAL_KIND_LABELS, ProposalRecord } from "../api";
import { setupDialog } from "../ux";

let statusFilter = "PENDING";

export async function renderApprovalsScreen(
  container: HTMLElement,
  onToast: (msg: string, kind: "good" | "danger") => void,
  onBadgeUpdate: () => void,
): Promise<void> {
  const [propData, auditData] = await Promise.all([
    api.proposals(statusFilter === "ALL" ? "" : statusFilter),
    api.auditLog(),
  ]);

  const cardsHtml = propData.proposals.length
    ? propData.proposals.map((p) => renderProposalCard(p)).join("")
    : `<div class="alert">Seçili filtrede (${esc(statusFilter)}) teklif kartı bulunmuyor.</div>`;

  const auditRows = [...auditData.events]
    .reverse()
    .slice(0, 30)
    .map(
      (ev) => `<tr>
        <th scope="row" class="mono">#${ev.seq}</th>
        <td data-label="Zaman (UTC)" class="mono">${esc(ev.occurred_at.slice(0, 19).replace("T", " "))}</td>
        <td data-label="Olay"><span class="tag">${esc(ev.event_type)}</span></td>
        <td data-label="Aktör">${esc(ev.actor)}</td>
        <td data-label="Varlık Ref" class="mono">${esc(ev.entity_ref)}</td>
        <td data-label="SHA-256 Hash" class="mono" title="${esc(ev.entry_hash)}">${esc(ev.entry_hash.slice(0, 16))}…</td>
      </tr>`,
    )
    .join("");

  container.innerHTML = `
    <div class="screen-header">
      <div>
        <h1>Onay Kutusu &amp; SHA-256 Denetim Defteri (<code>audit_log</code>)</h1>
        <p>Her teklif manuel onaylıdır; otomatik broker emri gönderilmez. Onay, ret ve gerçekleşen işlemler değiştirilemez SHA-256 hash zincirine işlenir.</p>
      </div>
      <div style="display:flex;gap:.5rem;flex-wrap:wrap;align-items:center;">
        <label for="prop-filter" class="visually-hidden">Durum filtresi</label>
        <select id="prop-filter" class="btn">
          <option value="PENDING" ${statusFilter === "PENDING" ? "selected" : ""}>Bekleyenler (PENDING)</option>
          <option value="APPROVED" ${statusFilter === "APPROVED" ? "selected" : ""}>Onaylananlar (APPROVED)</option>
          <option value="REJECTED" ${statusFilter === "REJECTED" ? "selected" : ""}>Reddedilenler (REJECTED)</option>
          <option value="EXECUTED" ${statusFilter === "EXECUTED" ? "selected" : ""}>Gerçekleşenler (EXECUTED)</option>
          <option value="ALL" ${statusFilter === "ALL" ? "selected" : ""}>Tümü</option>
        </select>
        <button type="button" class="btn btn-primary" id="btn-eval-now">Yeni Teklif Üret</button>
      </div>
    </div>

    <div style="display:grid;gap:.9rem;" id="proposals-list">${cardsHtml}</div>

    <section class="card">
      <h2>
        <span>SHA-256 Hash Zincirli Denetim Kaydı (<code>audit_log</code>)</span>
        <span class="status-pill ${auditData.chain_valid ? "ok" : "danger"}"><span class="status-dot" aria-hidden="true"></span><span>${auditData.chain_valid ? `ZİNCİR GEÇERLİ (${auditData.total_events} olay)` : "BÜTÜNLÜK HATASI"}</span></span>
      </h2>
      <p class="kpi-sub" style="margin-bottom:.7rem;">Son Hash: <code class="mono hash-code">${esc(auditData.latest_hash)}</code></p>
      <div tabindex="0" role="region" aria-labelledby="audit-caption" class="table-wrapper">
        <table class="data-table">
          <caption id="audit-caption">Değiştirilemez append-only SHA-256 denetim zinciri (son 30 olay)</caption>
          <thead>
            <tr>
              <th scope="col">Sıra</th>
              <th scope="col">Zaman (UTC)</th>
              <th scope="col">Olay Türü</th>
              <th scope="col">Aktör</th>
              <th scope="col">Referans</th>
              <th scope="col">Entry Hash</th>
            </tr>
          </thead>
          <tbody>${auditRows}</tbody>
        </table>
      </div>
    </section>

    <!-- Native Modal <dialog> for Reject Reason (modern-web-guidance: dialog) -->
    <dialog id="dlg-reject" aria-labelledby="dlg-reject-title" closedby="any">
      <h1 id="dlg-reject-title">Teklifi Reddet</h1>
      <p class="text-muted" id="dlg-reject-desc" style="margin:0;font-size:.88rem;"></p>
      <form id="form-reject-dialog" method="dialog" style="display:grid;gap:.75rem;">
        <div class="field">
          <label for="reject-reason">Reddetme Gerekçesi (Zorunlu — audit_log'a yazılır)</label>
          <textarea id="reject-reason" rows="3" required placeholder="Örn: Bu ay yedek akçe oranını korumayı tercih ediyorum."></textarea>
        </div>
        <div class="dialog-actions">
          <button type="button" class="btn" id="btn-reject-cancel" autofocus>Vazgeç</button>
          <button type="submit" class="btn btn-danger" value="confirm">Reddet ve Kaydet</button>
        </div>
      </form>
    </dialog>
  `;

  const rejectDialog = container.querySelector<HTMLDialogElement>("#dlg-reject");
  if (rejectDialog) setupDialog(rejectDialog);
  let activeRejectUuid = "";

  container.querySelector<HTMLSelectElement>("#prop-filter")?.addEventListener("change", (e) => {
    statusFilter = (e.target as HTMLSelectElement).value;
    void renderApprovalsScreen(container, onToast, onBadgeUpdate);
  });

  container.querySelector("#btn-eval-now")?.addEventListener("click", async () => {
    try {
      const r = await api.evaluateEngine();
      onToast(`${r.generated_count} yeni teklif kartı oluşturuldu.`, "good");
      statusFilter = "PENDING";
      onBadgeUpdate();
      await renderApprovalsScreen(container, onToast, onBadgeUpdate);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Değerlendirme hatası", "danger");
    }
  });

  // Wire approve & reject actions on cards
  container.querySelectorAll<HTMLButtonElement>("[data-approve-uuid]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const uuid = btn.dataset.approveUuid ?? "";
      const card = btn.closest(".proposal-card");
      if (!card || !uuid) return;
      const checkboxes = Array.from(
        card.querySelectorAll<HTMLInputElement>('input[type="checkbox"][data-psych-q]'),
      );
      if (checkboxes.some((cb) => !cb.checked)) {
        onToast("Onaylamadan önce tüm psikoloji kontrol sorularını işaretlemelisiniz.", "danger");
        return;
      }
      const noteInput = card.querySelector<HTMLInputElement>("[data-decision-note]");
      const acks = checkboxes.map((cb) => ({
        question: cb.dataset.psychQ ?? "",
        acknowledged: cb.checked,
      }));
      try {
        await api.approveProposal(
          uuid,
          acks,
          noteInput?.value.trim() || "Manuel psikoloji kontrolü ile onaylandı.",
        );
        onToast(`Teklif (${uuid}) ONAYLANDI ve audit_log'a işlendi (otomatik emir gönderilmedi).`, "good");
        onBadgeUpdate();
        await renderApprovalsScreen(container, onToast, onBadgeUpdate);
      } catch (err) {
        onToast(err instanceof Error ? err.message : "Onay hatası", "danger");
      }
    });
  });

  container.querySelectorAll<HTMLButtonElement>("[data-reject-uuid]").forEach((btn) => {
    btn.addEventListener("click", () => {
      activeRejectUuid = btn.dataset.rejectUuid ?? "";
      const sym = btn.dataset.rejectSym ?? "";
      const desc = container.querySelector("#dlg-reject-desc");
      const reasonEl = container.querySelector<HTMLTextAreaElement>("#reject-reason");
      if (desc) desc.textContent = `${sym} (${activeRejectUuid}) teklifini reddetmek üzeresiniz.`;
      if (reasonEl) reasonEl.value = "";
      rejectDialog?.showModal();
    });
  });

  container.querySelector("#btn-reject-cancel")?.addEventListener("click", () => {
    rejectDialog?.close();
  });

  container.querySelector<HTMLFormElement>("#form-reject-dialog")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const reasonEl = container.querySelector<HTMLTextAreaElement>("#reject-reason");
    const note = reasonEl?.value.trim() ?? "";
    if (!note || !activeRejectUuid) {
      onToast("Lütfen reddetme gerekçesini yazın.", "danger");
      return;
    }
    try {
      await api.rejectProposal(activeRejectUuid, note);
      rejectDialog?.close();
      onToast(`Teklif (${activeRejectUuid}) reddedildi ve audit_log'a kaydedildi.`, "good");
      onBadgeUpdate();
      await renderApprovalsScreen(container, onToast, onBadgeUpdate);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Reddetme hatası", "danger");
    }
  });
}

function renderProposalCard(p: ProposalRecord): string {
  const statusTagClass =
    p.status === "APPROVED" || p.status === "EXECUTED"
      ? "good"
      : p.status === "REJECTED"
        ? "danger"
        : "warn";

  const firstEv = p.evidence[0];
  const evHtml = firstEv
    ? `<blockquote class="quote-box">
        <strong>${esc(firstEv.rule_id)}</strong> · <code>${esc(firstEv.video_id)}</code> [${esc(firstEv.timestamp)}]:
        “${esc(firstEv.verbatim_quote)}”
      </blockquote>`
    : "";

  const psychHtml = p.psychology_checks
    .map(
      (c, idx) => `<label class="psych-item">
        <input type="checkbox" data-psych-q="${esc(c.question)}" ${c.acknowledged ? "checked" : ""} ${p.status !== "PENDING" ? "disabled" : ""} id="chk-${esc(p.proposal_uuid)}-${idx}" />
        <span>${esc(c.question)}</span>
      </label>`,
    )
    .join("");

  const actionsHtml =
    p.status === "PENDING"
      ? `<div style="display:flex;gap:.6rem;flex-wrap:wrap;align-items:center;">
          <input type="text" data-decision-note placeholder="Karar notu (opsiyonel)" style="flex:1;min-width:200px;padding:.45rem .65rem;border:1px solid var(--border);border-radius:8px;background:var(--surface);color:var(--text);" />
          <button type="button" class="btn btn-good" data-approve-uuid="${esc(p.proposal_uuid)}">Manuel Onayla</button>
          <button type="button" class="btn btn-danger" data-reject-uuid="${esc(p.proposal_uuid)}" data-reject-sym="${esc(p.symbol)}">Reddet</button>
        </div>`
      : `<div class="kpi-sub">Karar zamanı: <span class="mono">${esc(p.decided_at?.slice(0, 19).replace("T", " ") ?? "—")}</span> · Not: ${esc(p.decision_note ?? "—")}</div>`;

  return `<article class="proposal-card">
    <div class="proposal-header">
      <div style="display:flex;align-items:center;gap:.5rem;flex-wrap:wrap;">
        <strong style="font-size:1.05rem;">${esc(p.symbol)}</strong>
        <span class="tag accent">${esc(PROPOSAL_KIND_LABELS[p.proposal_kind] ?? p.proposal_kind)}</span>
        ${p.triggered_rule_ids.map((r) => `<span class="tag">${esc(r)}</span>`).join("")}
      </div>
      <span class="tag ${statusTagClass}">${esc(p.status)}</span>
    </div>
    <p style="margin:0;font-size:.92rem;">${esc(p.rationale)}</p>
    ${
      p.suggested_qty || p.suggested_amount_usd
        ? `<div class="kpi-sub">Önerilen Miktar: <strong class="mono">${esc(p.suggested_qty ?? "—")}</strong> · Tahmini Tutar: <strong class="mono">${fmtUsd(p.suggested_amount_usd)}</strong></div>`
        : ""
    }
    ${evHtml}
    <div class="psych-list">
      <div class="kpi-label">Zorunlu Psikoloji Kontrol Listesi</div>
      ${psychHtml}
    </div>
    ${actionsHtml}
  </article>`;
}
