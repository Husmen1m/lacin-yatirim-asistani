"""
Verifies every rule in rules/lacin-rules-v1.yaml against raw transcripts in
data/sources/lacin-arikan/<video_id>.json:
  - video_id exists
  - published_at matches exactly
  - video_title matches exactly
  - verbatim_quote is an exact substring of the transcript
  - timestamp [MM:SS] matches the paragraph containing verbatim_quote
  - sadelestirme_notu is non-empty on every rule
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(r"c:\Users\husey\Desktop\Ai_Projeler\Laçin yol haritası")
SRC_DIR = ROOT / "data" / "sources" / "lacin-arikan"
RULES_PATH = ROOT / "rules" / "lacin-rules-v1.yaml"


def split_paragraphs(transcript: str) -> list[tuple[str, str]]:
    blocks = re.split(r"\n\s*\n", transcript.strip())
    out = []
    last_ts = "00:00"
    for b in blocks:
        b = b.strip()
        if not b:
            continue
        m = re.match(r"^\[(\d{2}:\d{2})\]\s*(.*)$", b, re.DOTALL)
        if m:
            last_ts = m.group(1)
            out.append((last_ts, m.group(2).strip()))
        else:
            out.append((last_ts, b))
    return out


def main() -> int:
    try:
        import yaml  # type: ignore
    except ImportError:
        print("PyYAML not installed; falling back to minimal YAML check? Installing or parsing...")
        return 2

    data = yaml.safe_load(RULES_PATH.read_text(encoding="utf-8"))
    rules = data.get("rules", [])
    errors: list[str] = []
    total_ev = 0

    for r in rules:
        rid = r.get("id", "<missing>")
        if not r.get("sadelestirme_notu", "").strip():
            errors.append(f"{rid}: missing sadelestirme_notu")
        evs = r.get("evidence", [])
        if not evs:
            errors.append(f"{rid}: no evidence entries")
        for idx, ev in enumerate(evs):
            total_ev += 1
            vid = ev["video_id"]
            jp = SRC_DIR / f"{vid}.json"
            if not jp.exists():
                errors.append(f"{rid}[{idx}]: video_id {vid} JSON not found")
                continue
            doc = json.loads(jp.read_text(encoding="utf-8"))
            if doc.get("published_at") != ev["published_at"]:
                errors.append(
                    f"{rid}[{idx}] {vid}: published_at mismatch yaml={ev['published_at']} json={doc.get('published_at')}"
                )
            if doc.get("title") != ev["video_title"]:
                errors.append(
                    f"{rid}[{idx}] {vid}: title mismatch yaml={ev['video_title']!r} json={doc.get('title')!r}"
                )
            quote = ev["verbatim_quote"]
            paras = split_paragraphs(doc.get("transcript", ""))
            matched_ts = [ts for ts, ptxt in paras if quote in ptxt]
            if not matched_ts:
                # Try whitespace-normalized check to give helpful diagnostic
                norm_q = " ".join(quote.split())
                norm_ts = [ts for ts, ptxt in paras if norm_q in " ".join(ptxt.split())]
                if norm_ts:
                    errors.append(f"{rid}[{idx}] {vid}: quote whitespace mismatch (found at {norm_ts})")
                else:
                    errors.append(f"{rid}[{idx}] {vid}: verbatim_quote NOT FOUND in transcript: {quote[:80]!r}")
            else:
                if ev["timestamp"] not in matched_ts:
                    errors.append(
                        f"{rid}[{idx}] {vid}: timestamp mismatch yaml={ev['timestamp']} actual={matched_ts}"
                    )

    print(f"Checked {len(rules)} rules, {total_ev} evidence citations.")
    if errors:
        print(f"ERRORS ({len(errors)}):")
        for e in errors:
            print("  -", e)
        return 1
    print("ALL VERBATIM QUOTES, TIMESTAMPS, TITLES, AND DATES VERIFIED 100%!")
    return 0


if __name__ == "__main__":
    sys.exit(main())
