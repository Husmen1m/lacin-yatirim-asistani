#!/usr/bin/env python3
"""Playbook Diff & Sync Tool (Aşama 4 — İnsan Onaylı Kural Evrimi / Playbook Diff).

`tools/transkript/sync.py` ile `data/sources/lacin-arikan/*.json` altına yeni eklenen
videoları mevcut `rules/lacin-rules-v1.yaml` ve `data/playbook/video_index.json`
ile karşılaştırır; potansiyel yeni kural, parametre değişikliği veya görüş evrimi
tespit ederse **insan onaylı Playbook Diff raporu** üretir.

Kural: Bu araç `rules/lacin-rules-v1.yaml` dosyasını ASLA otomatik değiştirmez;
tüm bulgular birebir zaman damgalı alıntı ve YouTube `?t=` bağlantısıyla insan
onayına sunulur.
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")
if hasattr(sys.stderr, "reconfigure"):
    sys.stderr.reconfigure(encoding="utf-8")

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_TRANSCRIPTS_DIR = ROOT / "data" / "sources" / "lacin-arikan"
DEFAULT_RULES_PATH = ROOT / "rules" / "lacin-rules-v1.yaml"
DEFAULT_INDEX_PATH = ROOT / "data" / "playbook" / "video_index.json"
DEFAULT_REPORT_DIR = ROOT / "docs" / "playbook" / "diff-reports"

TR_MAP = str.maketrans("çÇğĞıİöÖşŞüÜ", "cCgGiIoOsSuU")
TS_HEAD_RE = re.compile(r"^\[(\d{1,2}:\d{2}(?::\d{2})?)\]\s*(.*)$", re.DOTALL)
NUM_TOKEN_RE = re.compile(r"(?:%\s*\d+(?:[.,]\d+)?|\d+(?:[.,]\d+)?\s*(?:%|x|kat|yil|yıl|ay|gun|gün|fon|hesap))", re.IGNORECASE)

EVOLUTION_CUES = [
    "artik", "degisti", "guncellendi", "guncelledim", "eskiden", "simdi",
    "vazgectim", "yeni kural", "revize", "dustu", "cikti", "yuzde 20", "yuzde 30",
    "devlet katkisi", "oran degisti", "dikkat artik",
]

NEW_RULE_CUES = [
    "kural", "kesinlikle", "asla", "olmazsa olmaz", "kirmizi cizgi",
    "minimum", "maksimum", "en az", "en fazla", "strateji", "disiplin",
]

PILLAR_KEYWORDS: dict[str, list[str]] = {
    "01_zihniyet_vade_karakter": ["vade", "karakter", "psikoloji", "kaldirac", "kredili", "stop loss", "stoploss", "fomo", "tuyo"],
    "02_butce_borc_gelir_silahi": ["butce", "tasarruf", "borc", "kredi karti", "1/3", "uc sepet", "gelir"],
    "03_acil_durum_ve_yedek_akce": ["acil durum", "yedek akce", "firsat fonu", "nakit", "para piyasasi"],
    "04_dolar_bazli_degerleme_teknik": ["dolar bazli", "usd", "enflasyon", "ema", "kama", "zirve", "dip", "maliyet"],
    "05_avci_toplayici_alis_cesitlendirme": ["avci toplayici", "kademeli alis", "cesitlendirme", "lot", "toplama"],
    "06_kademeli_satis_sifir_maliyet": ["kademeli satis", "sifir maliyet", "sepetten sepete", "yuzde 10", "yuzde 15", "yuzde 20", "yuzde 25"],
    "07_fon_sepeti_ve_bes": ["tefas", "befas", "bes", "fon sepeti", "dokuz fon", "9 fon", "devlet katkisi", "dagilim degisikligi"],
    "08_altin_gumus_platin_parite": ["altin", "gumus", "platin", "rasyo", "parite", "xau", "xag", "xpt", "ons"],
    "09_eurobond_temettu_toprak_kripto": ["eurobond", "kupon", "temettu", "toprak", "arsa", "kripto", "bitcoin"],
    "10_finansal_ozgurluk_matematigi": ["finansal ozgurluk", "300", "yuzde 4", "72 kurali", "bilesik"],
}


def norm_tr(text: str) -> str:
    return re.sub(r"\s+", " ", text.translate(TR_MAP).lower()).strip()


def parse_ts_seconds(ts: str) -> int:
    parts = [int(p) for p in ts.split(":")]
    if len(parts) == 2:
        return parts[0] * 60 + parts[1]
    if len(parts) == 3:
        return parts[0] * 3600 + parts[1] * 60 + parts[2]
    return 0


def split_paragraphs(transcript: str) -> list[dict[str, Any]]:
    blocks = re.split(r"\n\s*\n", transcript.strip())
    out: list[dict[str, Any]] = []
    last_ts = "00:00"
    for b in blocks:
        b = b.strip()
        if not b:
            continue
        m = TS_HEAD_RE.match(b)
        if m:
            last_ts = m.group(1)
            body = m.group(2).strip()
        else:
            body = b
        if body:
            sec = parse_ts_seconds(last_ts)
            out.append({
                "timestamp": f"[{last_ts}]",
                "start_seconds": sec,
                "verbatim_quote": body,
                "norm": norm_tr(body),
            })
    return out


def load_yaml_rules(path: Path) -> dict[str, Any]:
    try:
        import yaml  # type: ignore
    except ImportError as exc:
        raise RuntimeError("PyYAML gerekli (`pip install pyyaml`).") from exc
    return yaml.safe_load(path.read_text(encoding="utf-8"))


def load_indexed_video_ids(index_path: Path) -> set[str]:
    if not index_path.exists():
        return set()
    data = json.loads(index_path.read_text(encoding="utf-8"))
    return {item["video_id"] for item in data if isinstance(item, dict) and "video_id" in item}


def score_rule_match(para_norm: str, rule: dict[str, Any]) -> int:
    score = 0
    pillar = rule.get("pillar", "")
    for kw in PILLAR_KEYWORDS.get(pillar, []):
        if kw in para_norm:
            score += 3
    title_tokens = [t for t in re.findall(r"[a-z0-9]{4,}", norm_tr(rule.get("title", "")))]
    for tok in set(title_tokens):
        if tok in para_norm:
            score += 1
    return score


def analyze_video(doc: dict[str, Any], rules: list[dict[str, Any]]) -> list[dict[str, Any]]:
    vid = doc.get("video_id", "")
    title = doc.get("title", "")
    pub_at = doc.get("published_at", "")
    pub_date = doc.get("published_date") or (pub_at[:10] if len(pub_at) >= 10 else "")
    paragraphs = split_paragraphs(doc.get("transcript", ""))

    findings: list[dict[str, Any]] = []
    for p in paragraphs:
        pnorm = p["norm"]
        if len(pnorm) < 40:
            continue

        ranked: list[tuple[int, dict[str, Any]]] = []
        for rule in rules:
            sc = score_rule_match(pnorm, rule)
            if sc >= 5:
                ranked.append((sc, rule))
        ranked.sort(key=lambda x: x[0], reverse=True)

        nums = NUM_TOKEN_RE.findall(p["verbatim_quote"])
        evo_hits = [c for c in EVOLUTION_CUES if c in pnorm]
        new_hits = [c for c in NEW_RULE_CUES if c in pnorm]

        if ranked:
            top_score, top_rule = ranked[0]
            # Check if numbers or evolution language suggest a rule change / evolution
            if evo_hits and (nums or top_score >= 7):
                kind = "EVOLUTION_OR_CHANGE"
            elif top_score >= 8 and nums:
                kind = "PARAMETER_RECHECK"
            else:
                continue

            findings.append({
                "kind": kind,
                "video_id": vid,
                "video_title": title,
                "published_at": pub_at,
                "published_date": pub_date,
                "timestamp": p["timestamp"],
                "start_seconds": p["start_seconds"],
                "youtube_url": f"https://youtu.be/{vid}?t={p['start_seconds']}",
                "matched_rule_id": top_rule["id"],
                "matched_rule_title": top_rule["title"],
                "existing_parameters": top_rule.get("parameters", {}),
                "detected_numbers": nums[:6],
                "signal_cues": evo_hits[:5],
                "verbatim_quote": p["verbatim_quote"],
            })
        elif len(new_hits) >= 2 and nums:
            findings.append({
                "kind": "NEW_RULE_CANDIDATE",
                "video_id": vid,
                "video_title": title,
                "published_at": pub_at,
                "published_date": pub_date,
                "timestamp": p["timestamp"],
                "start_seconds": p["start_seconds"],
                "youtube_url": f"https://youtu.be/{vid}?t={p['start_seconds']}",
                "matched_rule_id": None,
                "matched_rule_title": None,
                "existing_parameters": {},
                "detected_numbers": nums[:6],
                "signal_cues": new_hits[:5],
                "verbatim_quote": p["verbatim_quote"],
            })

    # Deduplicate / cap noisy hits per video to top 8 strongest items
    return findings[:8]


def render_markdown_report(
    scanned_videos: list[dict[str, Any]],
    findings: list[dict[str, Any]],
    rules_meta: dict[str, Any],
    mode_desc: str,
) -> str:
    now_iso = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    lines = [
        "# Playbook Diff Raporu (İnsan Onaylı Kural Güncelleme İncelemesi)",
        "",
        f"- **Üretim Zamanı (UTC):** `{now_iso}`",
        f"- **Tarama Modu:** {mode_desc}",
        f"- **Mevcut Playbook Korpusu:** `{rules_meta.get('total_videos', '?')}` video (`{rules_meta.get('date_range', {}).get('from', '?')}` .. `{rules_meta.get('date_range', {}).get('to', '?')}`)",
        f"- **Taranan Yeni/Seçili Video Sayısı:** `{len(scanned_videos)}`",
        f"- **Tespit Edilen Diff / Aday Sayısı:** `{len(findings)}`",
        "",
        "> **Önemli İlke (ADR 0002):** Bu rapor `rules/lacin-rules-v1.yaml` dosyasını otomatik değiştirmez. Her maddeyi YouTube zaman damgalı bağlantısından doğrulayıp manuel onay/ret işaretleyin.",
        "",
    ]

    if not scanned_videos:
        lines.append("## Durum")
        lines.append("")
        lines.append("Mevcut korpus (`data/playbook/video_index.json` ve `rules/lacin-rules-v1.yaml`) ile karşılaştırıldığında yeni eklenmiş video bulunmadı. Playbook güncel.")
        lines.append("")
        return "\n".join(lines)

    lines.append("## Taranan Videolar")
    lines.append("")
    lines.append("| Tarih | Video ID | Başlık |")
    lines.append("| :--- | :--- | :--- |")
    for v in scanned_videos:
        vid = v["video_id"]
        lines.append(f"| `{v.get('published_date', '')}` | [`{vid}`](https://youtu.be/{vid}) | {v.get('title', '').replace('|', '/')} |")
    lines.append("")

    if not findings:
        lines.append("## Bulgular")
        lines.append("")
        lines.append("Taranan videolarda mevcut kurallarla çelişen yeni kural veya parametre değişikliği tespit edilmedi.")
        lines.append("")
        return "\n".join(lines)

    lines.append("## İnsan Onayı Bekleyen Playbook Diff Maddeleri")
    lines.append("")
    for idx, f in enumerate(findings, 1):
        kind_tr = {
            "EVOLUTION_OR_CHANGE": "GÖRÜŞ DEĞİŞİKLİĞİ / EVRİM ADAYI",
            "PARAMETER_RECHECK": "PARAMETRE KONTROLÜ",
            "NEW_RULE_CANDIDATE": "YENİ KURAL ADAYI",
        }.get(f["kind"], f["kind"])

        lines.append(f"### {idx}. [{kind_tr}] {f.get('matched_rule_id') or 'YENİ KURAL'} — `{f['video_id']}` {f['timestamp']}")
        lines.append("")
        lines.append(f"- **Video:** [{f['video_title']}]({f['youtube_url']}) (`{f['published_at']}`)")
        if f["matched_rule_id"]:
            lines.append(f"- **Eşleşen Mevcut Kural:** `{f['matched_rule_id']}` — {f['matched_rule_title']}")
            lines.append(f"- **Mevcut YAML Parametreleri:** `{json.dumps(f['existing_parameters'], ensure_ascii=False)}`")
        if f["detected_numbers"]:
            lines.append(f"- **Tespit Edilen Sayısal İfadeler:** `{', '.join(f['detected_numbers'])}`")
        if f["signal_cues"]:
            lines.append(f"- **Tetikleyici İpuçları:** `{', '.join(f['signal_cues'])}`")
        lines.append("")
        lines.append(f"> {f['timestamp']} {f['verbatim_quote']}")
        lines.append("")
        lines.append("- [ ] **Onayla:** `rules/lacin-rules-v1.yaml` içine yeni kural / `evolution` maddesi olarak ekle")
        lines.append("- [ ] **Reddet:** Mevcut kuralla uyumlu / ek değişiklik gerekmiyor")
        lines.append("")

    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Yeni transkript videolarını rules/lacin-rules-v1.yaml ile karşılaştırıp insan onaylı Playbook Diff raporu üretir."
    )
    parser.add_argument("--transcripts-dir", type=Path, default=DEFAULT_TRANSCRIPTS_DIR)
    parser.add_argument("--rules", type=Path, default=DEFAULT_RULES_PATH)
    parser.add_argument("--index", type=Path, default=DEFAULT_INDEX_PATH)
    parser.add_argument("--since", type=str, default=None, help="YYYY-MM-DD tarihinden sonraki videoları tara")
    parser.add_argument("--video-ids", type=str, default=None, help="Virgülle ayrılmış belirli video_id listesini tara")
    parser.add_argument("--latest", type=int, default=0, help="Test/önizleme için en güncel N videoyu tara")
    parser.add_argument("--output", type=Path, default=None, help="Çıktı Markdown rapor yolu")
    parser.add_argument("--json-out", type=Path, default=None, help="İsteğe bağlı JSON çıktı yolu")
    args = parser.parse_args()

    rules_doc = load_yaml_rules(args.rules)
    rules_list = rules_doc.get("rules", [])
    corpus_meta = rules_doc.get("source_corpus", {})
    corpus_end_date = corpus_meta.get("date_range", {}).get("to", "1970-01-01")
    indexed_ids = load_indexed_video_ids(args.index)

    all_docs: list[dict[str, Any]] = []
    for jp in sorted(args.transcripts_dir.glob("*.json")):
        try:
            doc = json.loads(jp.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            continue
        if isinstance(doc, dict) and doc.get("video_id"):
            all_docs.append(doc)

    all_docs.sort(key=lambda d: d.get("published_at", ""), reverse=True)

    if args.video_ids:
        wanted = {v.strip() for v in args.video_ids.split(",") if v.strip()}
        selected = [d for d in all_docs if d["video_id"] in wanted]
        mode_desc = f"Belirli video kimlikleri ({', '.join(sorted(wanted))})"
    elif args.latest > 0:
        selected = all_docs[: args.latest]
        mode_desc = f"En güncel {args.latest} video önizlemesi"
    elif args.since:
        selected = [d for d in all_docs if (d.get("published_date") or d.get("published_at", "")[:10]) > args.since]
        mode_desc = f"`{args.since}` tarihinden sonraki videolar"
    else:
        selected = [
            d
            for d in all_docs
            if d["video_id"] not in indexed_ids
            or (d.get("published_date") or d.get("published_at", "")[:10]) > corpus_end_date
        ]
        mode_desc = f"Yeni videolar (`video_index.json` dışı veya `{corpus_end_date}` sonrası)"

    findings: list[dict[str, Any]] = []
    for doc in selected:
        findings.extend(analyze_video(doc, rules_list))

    report_md = render_markdown_report(selected, findings, corpus_meta, mode_desc)

    out_path = args.output
    if out_path is None:
        DEFAULT_REPORT_DIR.mkdir(parents=True, exist_ok=True)
        stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S")
        out_path = DEFAULT_REPORT_DIR / f"playbook-diff-{stamp}.md"
    else:
        out_path.parent.mkdir(parents=True, exist_ok=True)

    out_path.write_text(report_md, encoding="utf-8")
    if args.json_out:
        args.json_out.parent.mkdir(parents=True, exist_ok=True)
        args.json_out.write_text(
            json.dumps(
                {
                    "mode": mode_desc,
                    "scanned_count": len(selected),
                    "findings_count": len(findings),
                    "findings": findings,
                },
                ensure_ascii=False,
                indent=2,
            ),
            encoding="utf-8",
        )

    print(f"Playbook Diff tamamlandı: {len(selected)} video tarandı, {len(findings)} bulgu.")
    print(f"Rapor: {out_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
