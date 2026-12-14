#!/usr/bin/env python3
"""YouTube kanalı video kataloglama ve Gemini API ile Türkçe transkript aracı.

- Video listesini resmî YouTube Data API v3 ile çeker (video indirmez).
- Transkripti Gemini Interactions API üzerinden ses + düşük FPS görüntü (fps: 0.2)
  ile 30-60 sn'lik anlamlı paragraflar ve tıklanabilir zaman damgalarıyla çıkarır.
- Ekranda grafik, tablo, Excel veya rakam paylaşıldığında [EKRAN: ...] notu ekler.
- Kanal ve finans terimlerini tools/transkript/terimler.txt dosyasından yükler.
- Çıktıları iki yerde saklar:
  1) data/sources/<kanal>/<video_id>.json  (Faz 4 / docs/05-strateji-ve-llm.md uyumlu)
  2) kaynaklar/<kanal>/00-liste.md ve her video için ayrı okunabilir .md dosyası
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import requests
from dotenv import load_dotenv

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")
if hasattr(sys.stderr, "reconfigure"):
    sys.stderr.reconfigure(encoding="utf-8")

ROOT_DIR = Path(__file__).resolve().parents[2]
SCRIPT_DIR = Path(__file__).resolve().parent
GLOSSARY_PATH = SCRIPT_DIR / "terimler.txt"
DEFAULT_CHANNEL = "@LaçinArıkan"
DEFAULT_MODEL = "gemini-3.5-flash-lite"
DEFAULT_DAILY_LIMIT = 40
DEFAULT_FPS = 0.2  # Her 5 saniyede 1 kare — ekran paylaşımlarını yakalar, günlük saat kotasını etkilemez
CHUNK_SECONDS = 360  # 6 dakika — zaman damgası kayması ve atlama olmaması için ideal pencere
INTERACTIONS_URL = "https://generativelanguage.googleapis.com/v1beta/interactions"
YT_API_BASE = "https://www.googleapis.com/youtube/v3"

TS_REGEX = re.compile(r"\[(\d{1,2}:\d{1,2}(?::\d{1,2})?)\]")
SCREEN_LINE_REGEX = re.compile(r"^\[EKRAN:\s*(.+?)\]\s*$", re.MULTILINE)

TURKISH_CHAR_MAP = str.maketrans(
    "çÇğĞıİöÖşŞüÜ",
    "cCgGiIoOsSuU",
)


def load_glossary(path: Path = GLOSSARY_PATH) -> list[str]:
    if not path.exists():
        return []
    terms: list[str] = []
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        terms.append(line)
    return terms


def slugify(text: str, max_len: int = 55) -> str:
    s = text.translate(TURKISH_CHAR_MAP).lower()
    s = re.sub(r"[^a-z0-9]+", "-", s).strip("-")
    if len(s) > max_len:
        s = s[:max_len].rstrip("-")
    return s or "video"


def parse_iso_duration(duration: str | None) -> int:
    if not duration:
        return 0
    m = re.match(r"^PT(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?$", duration)
    if not m:
        return 0
    h = int(m.group(1) or 0)
    mi = int(m.group(2) or 0)
    s = int(m.group(3) or 0)
    return h * 3600 + mi * 60 + s


def format_duration(seconds: int) -> str:
    h, rem = divmod(max(0, int(seconds)), 3600)
    m, s = divmod(rem, 60)
    if h:
        return f"{h:d}:{m:02d}:{s:02d}"
    return f"{m:02d}:{s:02d}"


def format_ts_seconds(total_seconds: int) -> str:
    return format_duration(total_seconds)


def parse_ts_to_seconds(ts: str) -> int | None:
    parts = ts.strip().split(":")
    try:
        nums = [int(p) for p in parts]
    except ValueError:
        return None
    if len(nums) == 2:
        return nums[0] * 60 + nums[1]
    if len(nums) == 3:
        return nums[0] * 3600 + nums[1] * 60 + nums[2]
    return None


def fetch_channel_info(yt_key: str, handle: str) -> dict[str, Any]:
    clean_handle = handle.strip()
    if "youtube.com/" in clean_handle:
        m = re.search(r"youtube\.com/(@[^/?#]+)", clean_handle)
        if m:
            clean_handle = m.group(1)
    if not clean_handle.startswith("@"):
        clean_handle = "@" + clean_handle

    r = requests.get(
        f"{YT_API_BASE}/channels",
        params={
            "part": "snippet,contentDetails,statistics",
            "forHandle": clean_handle,
            "key": yt_key,
        },
        timeout=20,
    )
    r.raise_for_status()
    data = r.json()
    items = data.get("items", [])
    if not items:
        raise RuntimeError(f"Kanal bulunamadı: {clean_handle}")
    ch = items[0]
    return {
        "channel_id": ch["id"],
        "handle": clean_handle,
        "title": ch["snippet"]["title"],
        "uploads_playlist_id": ch["contentDetails"]["relatedPlaylists"]["uploads"],
        "reported_video_count": int(ch.get("statistics", {}).get("videoCount", 0)),
    }


def fetch_all_videos(yt_key: str, uploads_playlist_id: str) -> list[dict[str, Any]]:
    video_ids: list[str] = []
    page_token: str | None = None
    while True:
        params: dict[str, Any] = {
            "part": "contentDetails",
            "playlistId": uploads_playlist_id,
            "maxResults": 50,
            "key": yt_key,
        }
        if page_token:
            params["pageToken"] = page_token
        r = requests.get(f"{YT_API_BASE}/playlistItems", params=params, timeout=25)
        r.raise_for_status()
        data = r.json()
        for it in data.get("items", []):
            vid = it.get("contentDetails", {}).get("videoId")
            if vid:
                video_ids.append(vid)
        page_token = data.get("nextPageToken")
        if not page_token:
            break

    videos: list[dict[str, Any]] = []
    for i in range(0, len(video_ids), 50):
        batch = video_ids[i : i + 50]
        r = requests.get(
            f"{YT_API_BASE}/videos",
            params={
                "part": "snippet,contentDetails,status",
                "id": ",".join(batch),
                "key": yt_key,
            },
            timeout=25,
        )
        r.raise_for_status()
        for it in r.json().get("items", []):
            status = it.get("status", {})
            if status.get("privacyStatus") != "public":
                continue
            sn = it.get("snippet", {})
            dur_s = parse_iso_duration(it.get("contentDetails", {}).get("duration"))
            pub = sn.get("publishedAt", "")
            videos.append(
                {
                    "video_id": it["id"],
                    "title": sn.get("title", "").strip(),
                    "published_at": pub,
                    "published_date": pub[:10] if len(pub) >= 10 else "0000-00-00",
                    "duration_seconds": dur_s,
                    "duration_label": format_duration(dur_s),
                    "url": f"https://www.youtube.com/watch?v={it['id']}",
                    "description": sn.get("description", ""),
                    "is_live_upcoming": sn.get("liveBroadcastContent") in ("live", "upcoming"),
                }
            )

    videos.sort(key=lambda v: (v["published_at"], v["video_id"]), reverse=True)
    return videos


def extract_interaction_text(resp_json: dict[str, Any]) -> str:
    parts: list[str] = []
    for step in resp_json.get("steps", []):
        if step.get("type") == "model_output":
            for c in step.get("content", []):
                if c.get("type") == "text":
                    parts.append(c.get("text", ""))
    if not parts:
        for out in resp_json.get("outputs", []):
            if out.get("type") == "text":
                parts.append(out.get("text", ""))
    return "".join(parts).strip()


class QuotaExceededError(RuntimeError):
    """Gemini günlük/dakikalık kota aşıldı."""


def call_gemini_video(
    gemini_key: str,
    model: str,
    video_url: str,
    processing: dict[str, Any],
    prompt: str,
    max_retries: int = 4,
) -> tuple[str, dict[str, Any]]:
    payload: dict[str, Any] = {
        "model": model,
        "store": False,
        "input": [
            {
                "type": "video",
                "uri": video_url,
                "processing": processing,
            },
            {"type": "text", "text": prompt},
        ],
    }

    last_err: Exception | None = None
    for attempt in range(1, max_retries + 1):
        try:
            r = requests.post(
                INTERACTIONS_URL,
                headers={
                    "x-goog-api-key": gemini_key,
                    "Content-Type": "application/json",
                },
                json=payload,
                timeout=180,
            )
        except requests.RequestException as exc:
            last_err = exc
            wait = min(30, 3 * attempt)
            print(f"    [uyarı] ağ/zaman aşımı ({exc}); {wait}s bekleniyor...", flush=True)
            time.sleep(wait)
            continue

        if r.status_code == 200:
            data = r.json()
            text = extract_interaction_text(data)
            usage = data.get("usage", {})
            return text, usage

        body = r.text[:400]
        if r.status_code == 429:
            lower = body.lower()
            if "daily" in lower or "quota" in lower or "limit" in lower:
                if attempt >= 2:
                    raise QuotaExceededError(f"HTTP 429 kota limiti: {body}")
            wait = min(60, 10 * attempt)
            print(f"    [429] hız/kota uyarısı; {wait}s bekleniyor...", flush=True)
            time.sleep(wait)
            last_err = RuntimeError(f"HTTP 429: {body}")
            continue

        if r.status_code in (500, 502, 503, 504):
            wait = min(45, 5 * attempt)
            print(f"    [{r.status_code}] geçici sunucu hatası; {wait}s bekleniyor...", flush=True)
            time.sleep(wait)
            last_err = RuntimeError(f"HTTP {r.status_code}: {body}")
            continue

        raise RuntimeError(f"Gemini API HTTP {r.status_code}: {body}")

    raise RuntimeError(f"Gemini video isteği başarısız: {last_err}")


def transcribe_chunk(
    gemini_key: str,
    model: str,
    video_url: str,
    start_s: int,
    end_s: int,
    is_chunked: bool,
    glossary: list[str],
    include_frames: bool = True,
    fps: float = DEFAULT_FPS,
) -> tuple[str, dict[str, Any]]:
    start_lbl = format_ts_seconds(start_s)
    end_lbl = format_ts_seconds(end_s)
    chunk_note = (
        f"Bu kesit videonun {start_lbl} - {end_lbl} aralığıdır. "
        f"Zaman damgalarını videonun başlangıcına göre (yani {start_lbl} ile {end_lbl} arasında) yaz. "
        if is_chunked
        else "Zaman damgalarını videonun başlangıcına göre yaz. "
    )
    visual_note = (
        "Ekranda grafik, tablo, Excel, hesaplama, indikatör, fiyat seviyesi, hisse/fon kodu veya yazılı slayt "
        "paylaşılıyorsa, ilgili paragrafın hemen altına ayrı satırda `[EKRAN: ...]` biçiminde ekranda görünen "
        "somut bilgileri (grafik türü, para birimi, zaman aralığı, okunabilen rakamlar/seviyeler) kısaca yaz. "
        "Aynı statik ekran görüntüsü sonraki paragraflarda değişmeden kalıyorsa tekrar `[EKRAN: ...]` yazma; "
        "yalnızca ekran ilk kez açıldığında veya anlamlı biçimde değiştiğinde ekle. "
        "Sadece konuşmacının yüzü veya sıradan arka plan görünüyorsa KESİNLİKLE `[EKRAN: ...]` satırı ekleme. "
        if include_frames
        else ""
    )
    glossary_line = (
        f"Konuşmacı ve alan terimleri (telaffuzda bunlara dikkat et, doğru yaz): {', '.join(glossary)}."
        if glossary
        else ""
    )
    prompt = (
        "Bu Türkçe YouTube videosunun konuşmalarını birebir, eksiksiz metne dök. "
        "Ön söz, giriş cümlesi ('İşte döküm' vb.), özet, yorum veya başlık yazma; doğrudan ilk [dd:ss] zaman damgasıyla başla. "
        "Konuşmacının söylediklerini kelime atlamadan olduğu gibi yaz. "
        "Cümleleri tek tek satırlara bölme: konuşmayı yaklaşık 30-60 saniyelik, anlam bütünlüğü olan akıcı paragraflar hâlinde grupla. "
        "Her paragrafın başına yalnızca tek bir [dd:ss] (1 saatten uzun yerlerde [s:dd:ss]) zaman damgası koy ve paragraflar arasına bir boş satır bırak. "
        "Düzgün Türkçe yazım ve noktalama kullan. "
        + chunk_note
        + visual_note
        + glossary_line
    )

    processing: dict[str, Any] = {
        "type": "static",
        "start_offset": f"{start_s}s",
        "end_offset": f"{end_s}s",
        "content_layers": ["frames", "audio"] if include_frames else ["audio"],
    }
    if include_frames:
        processing["fps"] = fps

    return call_gemini_video(gemini_key, model, video_url, processing, prompt)


def zoom_visual_segment(
    gemini_key: str,
    model: str,
    video_url: str,
    start_s: int,
    end_s: int,
    fps: float = 0.5,
) -> tuple[str, dict[str, Any]]:
    start_lbl = format_ts_seconds(start_s)
    end_lbl = format_ts_seconds(end_s)
    prompt = (
        f"Videonun {start_lbl} - {end_lbl} aralığındaki ekran paylaşımlarını ayrıntılı olarak oku ve raporla. "
        "Türkçe yaz. Varsa her grafik/tablo/slayt için şunları madde madde belirt:\n"
        "- Zaman aralığı ([dd:ss])\n"
        "- Enstrüman / endeks / fon adı veya kodu (ekranda okunabiliyorsa)\n"
        "- Grafik türü, zaman dilimi (günlük/haftalık/aylık) ve para birimi (TL/USD)\n"
        "- Eksendeki önemli fiyat/tarih seviyeleri, destek/direnç/yatay bantlar, indikatörler veya tablo rakamları\n"
        "- Konuşmacının ekranda işaret ettiği kilit nokta\n"
        "Ekranda okunamayan bir rakam varsa tahmin etme, 'okunamıyor' diye belirt."
    )
    processing: dict[str, Any] = {
        "type": "static",
        "start_offset": f"{start_s}s",
        "end_offset": f"{end_s}s",
        "fps": fps,
        "content_layers": ["frames", "audio"],
    }
    return call_gemini_video(gemini_key, model, video_url, processing, prompt)


def strip_model_preamble(text: str) -> str:
    """Model yanlışlıkla 'İşte transkript:' gibi ön söz eklerse ilk zaman damgasından başlatır."""
    m = TS_REGEX.search(text)
    if m and m.start() > 0:
        before = text[: m.start()].strip()
        if len(before) < 160 and "\n" in text[: m.start() + 1]:
            return text[m.start() :].strip()
    return text.strip()


def normalize_chunk_timestamps(text: str, start_s: int, end_s: int) -> str:
    """Zaman damgalarını [dd:ss] biçimine tek tipleştirir, göreceli olanlara start_s ekler ve paragrafları ayırır."""
    text = strip_model_preamble(text)
    # Kapanmamış satır başı '[12:35 ', baştaki fazla sıfırlı '010:11 ' ve parantezsiz '02:07 ' damgalarını '[12:35] ' biçimine çevir
    text = re.sub(r"(?m)^\[?0(\d{2}:\d{2})\]?\s+", r"[\1] ", text)
    text = re.sub(r"(?m)^\[(\d{1,2}:\d{1,2}(?::\d{1,2})?)\s+", r"[\1] ", text)
    text = re.sub(r"(?m)^(\d{1,2}:\d{2}(?::\d{2})?)\s+", r"[\1] ", text)
    text = re.sub(r"(\[\d{1,2}:\d{1,2}(?::\d{1,2})?\])(?=\S)", r"\1 ", text)

    ts_matches = list(TS_REGEX.finditer(text))
    if not ts_matches:
        return f"[{format_ts_seconds(start_s)}] {text.strip()}"

    secs = [parse_ts_to_seconds(m.group(1)) for m in ts_matches]
    valid = [s for s in secs if s is not None]
    offset = start_s if (start_s > 0 and valid and max(valid) < start_s) else 0

    def norm(m: re.Match[str]) -> str:
        s = parse_ts_to_seconds(m.group(1))
        if s is None:
            return m.group(0)
        adjusted = min(end_s, s + offset) if offset else s
        return f"[{format_ts_seconds(adjusted)}]"

    cleaned = TS_REGEX.sub(norm, text).strip()
    # Model bazen `[EKRAN: ...]` satırını ters tırnak içine alabiliyor; temizle
    cleaned = re.sub(r"`(\[EKRAN:[^\n`]+\])`", r"\1", cleaned)
    # Model bazen "değişmediği için EKRAN satırı eklenmemiştir" veya sadece konuşmacı yüzü/arkası anlatan meta satır yazıyor; temizle
    cleaned = re.sub(
        r"(?im)^\[EKRAN:[^\n]*(?:eklenmemiştir|değişmediği için|sadece konuşmacı|konuşmacı konuşuyor|yakın plan yüzü|arkasında resimler)[^\n]*\]\s*$",
        "",
        cleaned,
    )
    # [EKRAN: ...] satırları kendi ayrı paragrafında kalsın (satır içi bitişikse de ayır)
    cleaned = re.sub(r"(\[EKRAN:[^\]]+\])[ \t]+(?=\S)", r"\1\n\n", cleaned)
    cleaned = re.sub(r"\n*(?=\[EKRAN:)", "\n\n", cleaned)
    # Her zaman damgalı paragraf arasında tek boş satır
    cleaned = re.sub(r"\n+(?=\[\d{1,2}:\d{2}(?::\d{2})?\])", "\n\n", cleaned)
    # Ardışık birebir aynı [EKRAN: ...] satırlarını tekilleştir
    dedup_lines: list[str] = []
    last_screen: str | None = None
    for ln in cleaned.splitlines():
        st = ln.strip()
        if st.startswith("[EKRAN:"):
            if st == last_screen:
                continue
            last_screen = st
        dedup_lines.append(ln)
    cleaned = "\n".join(dedup_lines)
    cleaned = re.sub(r"\n{3,}", "\n\n", cleaned)
    return cleaned.strip()


def validate_chunk_output(text: str, start_s: int, end_s: int) -> str | None:
    """Parça çıktısında zaman damgası kayması veya konuşma atlama şüphesi varsa sebep döner."""
    dur = max(1, end_s - start_s)
    if not text.strip():
        return "boş çıktı"

    # Karakter yoğunluğu kontrolü (ekran notları hariç konuşma metni)
    speech_only = SCREEN_LINE_REGEX.sub("", text)
    plain = TS_REGEX.sub("", speech_only).strip()
    if dur >= 60 and (len(plain) / dur) < 6.0:
        return f"eksik metin şüphesi ({len(plain)} karakter / {dur} sn)"

    ts_secs = [parse_ts_to_seconds(m.group(1)) for m in TS_REGEX.finditer(text)]
    valid = [s for s in ts_secs if s is not None]
    if valid:
        if max(valid) > end_s + 20:
            return f"zaman damgası taştı ({format_ts_seconds(max(valid))} > {format_ts_seconds(end_s)})"
        if min(valid) < max(0, start_s - 20):
            return f"zaman damgası geri kaydı ({format_ts_seconds(min(valid))} < {format_ts_seconds(start_s)})"
    return None


def transcribe_video(
    gemini_key: str,
    model: str,
    video: dict[str, Any],
    glossary: list[str],
    include_frames: bool = True,
    fps: float = DEFAULT_FPS,
    chunk_seconds: int = CHUNK_SECONDS,
) -> tuple[str, list[dict[str, Any]]]:
    dur = max(1, int(video["duration_seconds"]))
    if dur <= chunk_seconds:
        ranges = [(0, dur)]
    else:
        ranges = []
        cur = 0
        while cur < dur:
            nxt = min(dur, cur + chunk_seconds)
            if dur - nxt > 0 and (dur - nxt) < 45:
                nxt = dur
            ranges.append((cur, nxt))
            cur = nxt

    is_chunked = len(ranges) > 1
    parts: list[str] = []
    chunk_meta: list[dict[str, Any]] = []

    for idx, (s, e) in enumerate(ranges, 1):
        if is_chunked:
            print(
                f"    parça {idx}/{len(ranges)} ({format_ts_seconds(s)}-{format_ts_seconds(e)})...",
                flush=True,
            )
        best_text = ""
        best_usage: dict[str, Any] = {}
        for quality_try in range(1, 4):
            raw_text, usage = transcribe_chunk(
                gemini_key=gemini_key,
                model=model,
                video_url=video["url"],
                start_s=s,
                end_s=e,
                is_chunked=is_chunked,
                glossary=glossary,
                include_frames=include_frames,
                fps=fps,
            )
            norm_text = normalize_chunk_timestamps(raw_text, s, e)
            issue = validate_chunk_output(norm_text, s, e)
            best_text, best_usage = norm_text, usage
            if issue is None:
                break
            print(f"    [kalite kontrol {quality_try}/3] {issue} — yeniden deneniyor...", flush=True)
            time.sleep(1.5)

        parts.append(best_text)
        chunk_meta.append(
            {
                "start_seconds": s,
                "end_seconds": e,
                "input_tokens": best_usage.get("total_input_tokens"),
                "output_tokens": best_usage.get("total_output_tokens"),
            }
        )

    full_transcript = "\n\n".join(p.strip() for p in parts if p.strip())
    return full_transcript, chunk_meta


def render_transcript_markdown(transcript: str, video_url: str) -> str:
    def repl_ts(m: re.Match[str]) -> str:
        ts_str = m.group(1)
        sec = parse_ts_to_seconds(ts_str)
        if sec is None:
            return m.group(0)
        return f"**[{format_ts_seconds(sec)}]({video_url}&t={sec}s)**"

    rendered = TS_REGEX.sub(repl_ts, transcript)
    rendered = SCREEN_LINE_REGEX.sub(lambda m: f"> **🖥️ Ekran:** {m.group(1).strip()}", rendered)
    rendered = re.sub(r"\n+(?=\*\*\[\d{1,2}:\d{2}(?::\d{2})?\]\()", "\n\n", rendered)
    rendered = re.sub(r"\n+(?=> \*\*🖥️ Ekran:\*\*)", "\n\n", rendered)
    return rendered.strip()


def video_md_filename(video: dict[str, Any]) -> str:
    return f"{video['published_date']}_{video['video_id']}_{slugify(video['title'])}.md"


def extract_existing_notes(md_path: Path) -> str | None:
    if not md_path.exists():
        return None
    content = md_path.read_text(encoding="utf-8")
    marker = "## Kapsam ve Strateji Notlarım"
    idx = content.find(marker)
    if idx == -1:
        return None
    return content[idx:].rstrip()


def write_video_markdown(record: dict[str, Any], md_path: Path) -> None:
    existing_notes = extract_existing_notes(md_path)
    default_notes = (
        "## Kapsam ve Strateji Notlarım\n\n"
        "- **Ana konu / iddia edilen strateji:** \n"
        "- **Somut kurallar (varsa, zaman damgalı):** \n"
        "- **Kapsama etkisi (`docs/00-kapsam.md`):** \n"
        "- **Doğrulama / güven notu:** "
    )
    notes_block = existing_notes if existing_notes is not None else default_notes
    linked_transcript = render_transcript_markdown(record["transcript"], record["url"])
    screen_count = len(SCREEN_LINE_REGEX.findall(record["transcript"]))
    screen_row = f"| **Ekran paylaşımı** | {screen_count} not yakalandı |\n" if screen_count else ""

    md = (
        f"# {record['title']}\n\n"
        f"| Alan | Değer |\n"
        f"|------|-------|\n"
        f"| **Kanal** | {record['channel']} (`{record['channel_handle']}`) |\n"
        f"| **Yayın tarihi** | {record['published_date']} |\n"
        f"| **Süre** | {record['duration_label']} ({record['duration_seconds']} sn) |\n"
        f"| **Video** | [{record['url']}]({record['url']}) |\n"
        f"| **Yöntem / Model** | `{record['extraction_method']}` / `{record['extraction_model']}` |\n"
        f"{screen_row}"
        f"| **Çıkarım zamanı** | {record['extracted_at']} |\n"
        f"| **SHA-256** | `{record['transcript_sha256'][:16]}…` |\n\n"
        f"← [Tüm videolar listesi](00-liste.md)\n\n"
        f"---\n\n"
        f"## Transkript\n\n"
        f"{linked_transcript}\n\n"
        f"---\n\n"
        f"{notes_block}\n"
    )
    md_path.parent.mkdir(parents=True, exist_ok=True)
    md_path.write_text(md, encoding="utf-8")


def read_checked_video_ids(index_path: Path) -> set[str]:
    checked: set[str] = set()
    if not index_path.exists():
        return checked
    for line in index_path.read_text(encoding="utf-8").splitlines():
        if "| [x] |" in line.lower():
            m = re.search(r"watch\?v=([A-Za-z0-9_-]{11})", line)
            if m:
                checked.add(m.group(1))
    return checked


def write_index_markdown(
    channel_info: dict[str, Any],
    videos: list[dict[str, Any]],
    json_dir: Path,
    md_dir: Path,
) -> None:
    index_path = md_dir / "00-liste.md"
    checked_ids = read_checked_video_ids(index_path)

    done_count = 0
    done_seconds = 0
    screen_video_count = 0
    total_seconds = sum(v["duration_seconds"] for v in videos)
    rows: list[str] = []

    for i, v in enumerate(videos, 1):
        vid = v["video_id"]
        json_path = json_dir / f"{vid}.json"
        md_name = video_md_filename(v)
        if json_path.exists():
            done_count += 1
            done_seconds += v["duration_seconds"]
            has_screen = False
            try:
                rec = json.loads(json_path.read_text(encoding="utf-8"))
                has_screen = bool(rec.get("screen_note_count", 0)) or bool(
                    SCREEN_LINE_REGEX.search(rec.get("transcript", ""))
                )
            except Exception:
                pass
            if has_screen:
                screen_video_count += 1
                tr_cell = f"[Metin 🖥️]({md_name})"
            else:
                tr_cell = f"[Metin]({md_name})"
        else:
            tr_cell = "⏳ Bekliyor"

        safe_title = v["title"].replace("|", "\\|")
        okundu = "[x]" if vid in checked_ids else "[ ]"
        rows.append(
            f"| {i} | {v['published_date']} | {v['duration_label']} | {safe_title} "
            f"| [İzle]({v['url']}) | {tr_cell} | {okundu} |"
        )

    now_str = datetime.now(timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    header = (
        f"# {channel_info['title']} — Video Transkript Listesi\n\n"
        f"- **Kanal:** [{channel_info['handle']}](https://www.youtube.com/{channel_info['handle']}/videos) (`{channel_info['channel_id']}`)\n"
        f"- **Herkese açık video:** {len(videos)} (toplam {total_seconds / 3600:.1f} saat)\n"
        f"- **Transkripti hazır:** {done_count} / {len(videos)} ({done_seconds / 3600:.1f} saat; ekran paylaşımı yakalanan: {screen_video_count})\n"
        f"- **Son güncelleme:** {now_str}\n\n"
        f"> Okuduğun videoların son sütunundaki `[ ]` işaretini `[x]` yapabilirsin; "
        f"yeni videolar eklendiğinde script bu işaretleri korur. `🖥️` simgesi ekranda grafik/tablo yakalandığını gösterir.\n\n"
        f"| # | Tarih | Süre | Başlık | Video | Transkript | Okundu |\n"
        f"|---|-------|------|--------|-------|------------|--------|\n"
    )
    md_dir.mkdir(parents=True, exist_ok=True)
    index_path.write_text(header + "\n".join(rows) + "\n", encoding="utf-8")


def sync_markdown_from_json(videos: list[dict[str, Any]], json_dir: Path, md_dir: Path) -> int:
    """Düzenlenmiş JSON kayıtlarının sha256 özetini yeniler ve Markdown dosyalarını yeniden üretir."""
    updated = 0
    for v in videos:
        json_path = json_dir / f"{v['video_id']}.json"
        if not json_path.exists():
            continue
        rec = json.loads(json_path.read_text(encoding="utf-8"))
        sha = hashlib.sha256(rec["transcript"].encode("utf-8")).hexdigest()
        new_hash = f"sha256:{sha}"
        screen_count = len(SCREEN_LINE_REGEX.findall(rec["transcript"]))
        changed = False
        if rec.get("transcript_sha256") != new_hash:
            rec["transcript_sha256"] = new_hash
            changed = True
        if rec.get("screen_note_count") != screen_count:
            rec["screen_note_count"] = screen_count
            changed = True
        if changed:
            json_path.write_text(json.dumps(rec, ensure_ascii=False, indent=2), encoding="utf-8")
        write_video_markdown(rec, md_dir / video_md_filename(v))
        updated += 1
    return updated


def find_local_catalog(handle_arg: str) -> tuple[Path, Path, Path] | None:
    sources_root = ROOT_DIR / "data" / "sources"
    if not sources_root.exists():
        return None
    target = handle_arg.strip().lstrip("@").lower()
    for cat in sources_root.glob("*/catalog.json"):
        try:
            ch = json.loads(cat.read_text(encoding="utf-8")).get("channel", {})
            h = ch.get("handle", "").lstrip("@").lower()
            if h == target or cat.parent.name == slugify(target, max_len=40):
                slug = cat.parent.name
                return cat.parent, ROOT_DIR / "kaynaklar" / slug, cat
        except Exception:
            continue
    return None


def main() -> int:
    parser = argparse.ArgumentParser(
        description="YouTube kanalındaki videoları listeler ve Gemini API ile Türkçe transkript + ekran notu çıkarır."
    )
    parser.add_argument("--channel", default=DEFAULT_CHANNEL, help="Kanal handle veya URL'si")
    parser.add_argument("--model", default=DEFAULT_MODEL, help=f"Gemini modeli (varsayılan: {DEFAULT_MODEL})")
    parser.add_argument(
        "--limit",
        type=int,
        default=DEFAULT_DAILY_LIMIT,
        help=f"Bu çalıştırmada en fazla kaç video işlensin (varsayılan: {DEFAULT_DAILY_LIMIT}, 0 = sınırsız)",
    )
    parser.add_argument(
        "--max-hours",
        type=float,
        default=7.5,
        help="Bu çalıştırmada en fazla kaç saatlik video işlensin (ücretsiz katman limiti 8 saat; 0 = sınırsız)",
    )
    parser.add_argument("--order", choices=["newest", "oldest"], default="newest", help="İşleme sırası")
    parser.add_argument("--min-seconds", type=int, default=0, help="Bu süreden kısa videoları (örn. Shorts) atla")
    parser.add_argument("--video-id", help="Sadece tek bir video ID'sini işle")
    parser.add_argument(
        "--zoom",
        help="Tek bir videoda belirli aralığı ayrıntılı ekran okumasıyla incele (örn. --video-id ID --zoom 02:00-03:00)",
    )
    parser.add_argument("--fps", type=float, default=DEFAULT_FPS, help=f"Görüntü örnekleme hızı (varsayılan: {DEFAULT_FPS})")
    parser.add_argument("--audio-only", action="store_true", help="Görüntü katmanını kapat, yalnızca sesi işle")
    parser.add_argument("--catalog-only", action="store_true", help="Sadece video listesini güncelle, transkript çıkarma")
    parser.add_argument("--sync-md", action="store_true", help="Mevcut JSON kayıtlarından Markdown ve hash'leri yeniden üret")
    parser.add_argument("--no-refresh", action="store_true", help="Mevcut catalog.json dosyasını kullan, YouTube API'ye sorma")
    parser.add_argument("--force", action="store_true", help="Mevcut transkriptleri yeniden oluştur")
    parser.add_argument("--delay", type=float, default=1.0, help="İstekler arası bekleme süresi (saniye)")
    args = parser.parse_args()

    load_dotenv(ROOT_DIR / ".env")
    yt_key = os.getenv("YOUTUBE_API_KEY", "").strip()
    gemini_key = os.getenv("GEMINI_API_KEY", "").strip()

    if args.zoom:
        if not args.video_id:
            print("HATA: --zoom ile birlikte --video-id verilmelidir.", file=sys.stderr)
            return 2
        if not gemini_key:
            print("HATA: .env içinde GEMINI_API_KEY eksik.", file=sys.stderr)
            return 2
        if "-" not in args.zoom:
            print("HATA: --zoom biçimi BASLANGIC-BITIS olmalıdır (örn. 02:00-03:00).", file=sys.stderr)
            return 2
        a_str, b_str = args.zoom.split("-", 1)
        start_s, end_s = parse_ts_to_seconds(a_str), parse_ts_to_seconds(b_str)
        if start_s is None or end_s is None or end_s <= start_s:
            print(f"HATA: Geçersiz zaman aralığı: {args.zoom}", file=sys.stderr)
            return 2
        zoom_fps = max(0.5, args.fps)
        url = f"https://www.youtube.com/watch?v={args.video_id}"
        print(f"Ayrıntılı ekran okuma ({args.video_id}, {a_str}-{b_str}, fps={zoom_fps})...", flush=True)
        txt, usage = zoom_visual_segment(gemini_key, args.model, url, start_s, end_s, fps=zoom_fps)
        print(f"\n{txt}\n")
        print(f"(tokens: in={usage.get('total_input_tokens')}, out={usage.get('total_output_tokens')})")
        return 0

    if not args.no_refresh and not args.sync_md and not yt_key:
        print("HATA: .env içinde YOUTUBE_API_KEY eksik.", file=sys.stderr)
        return 2
    if not args.catalog_only and not args.sync_md and not gemini_key:
        print("HATA: .env içinde GEMINI_API_KEY eksik.", file=sys.stderr)
        return 2

    local_hit = find_local_catalog(args.channel)
    if (args.no_refresh or args.sync_md) and local_hit is not None:
        json_dir, md_dir, catalog_path = local_hit
        catalog = json.loads(catalog_path.read_text(encoding="utf-8"))
        channel_info = catalog["channel"]
        videos = catalog["videos"]
        print(f"Katalog yerelden yüklendi: {len(videos)} video ({catalog_path.relative_to(ROOT_DIR)})")
    else:
        print(f"YouTube kanalı sorgulanıyor: {args.channel} ...", flush=True)
        channel_info = fetch_channel_info(yt_key, args.channel)
        channel_slug = slugify(channel_info["title"], max_len=40)
        json_dir = ROOT_DIR / "data" / "sources" / channel_slug
        md_dir = ROOT_DIR / "kaynaklar" / channel_slug
        catalog_path = json_dir / "catalog.json"

        videos = fetch_all_videos(yt_key, channel_info["uploads_playlist_id"])
        json_dir.mkdir(parents=True, exist_ok=True)
        catalog_payload = {
            "channel": channel_info,
            "fetched_at": datetime.now(timezone.utc).isoformat(),
            "video_count": len(videos),
            "total_duration_seconds": sum(v["duration_seconds"] for v in videos),
            "videos": videos,
        }
        catalog_path.write_text(json.dumps(catalog_payload, ensure_ascii=False, indent=2), encoding="utf-8")
        print(
            f"Katalog güncellendi: {channel_info['title']} — {len(videos)} video, "
            f"{catalog_payload['total_duration_seconds'] / 3600:.1f} saat.",
            flush=True,
        )

    if args.sync_md:
        n = sync_markdown_from_json(videos, json_dir, md_dir)
        write_index_markdown(channel_info, videos, json_dir, md_dir)
        print(f"{n} Markdown dosyası ve 00-liste.md güncellendi.")
        return 0

    write_index_markdown(channel_info, videos, json_dir, md_dir)
    if args.catalog_only:
        print(f"Liste güncellendi: {(md_dir / '00-liste.md').relative_to(ROOT_DIR)}")
        return 0

    include_frames = not args.audio_only
    method_label = f"gemini_youtube_audio_frames_{args.fps:g}fps" if include_frames else "gemini_youtube_audio"
    glossary = load_glossary()
    print(
        f"Mod: {method_label} | Terim sözlüğü: {len(glossary)} terim ({GLOSSARY_PATH.relative_to(ROOT_DIR)})",
        flush=True,
    )

    candidates = list(videos)
    if args.order == "oldest":
        candidates.reverse()

    if args.video_id:
        candidates = [v for v in candidates if v["video_id"] == args.video_id]
        if not candidates:
            print(f"HATA: Video katalogda bulunamadı: {args.video_id}", file=sys.stderr)
            return 2

    processed = 0
    processed_seconds = 0
    errors = 0
    max_seconds = int(args.max_hours * 3600) if args.max_hours > 0 else 0

    for v in candidates:
        if v.get("is_live_upcoming") or v["duration_seconds"] <= 0:
            continue
        if v["duration_seconds"] < args.min_seconds:
            continue

        vid = v["video_id"]
        json_path = json_dir / f"{vid}.json"
        md_path = md_dir / video_md_filename(v)

        if json_path.exists() and not args.force:
            if not md_path.exists():
                rec = json.loads(json_path.read_text(encoding="utf-8"))
                write_video_markdown(rec, md_path)
            continue

        if args.limit > 0 and processed >= args.limit:
            print(f"Limit doldu ({args.limit} video). Duruluyor.")
            break
        if max_seconds > 0 and processed > 0 and (processed_seconds + v["duration_seconds"]) > max_seconds:
            print(
                f"Süre limiti ({args.max_hours} saat) eşiğine ulaşıldı "
                f"({processed_seconds / 3600:.2f} saat işlendi). Yarın kaldığı yerden devam edebilirsin."
            )
            break

        print(
            f"[{processed + 1}] {v['published_date']} | {v['duration_label']} | {v['title']} ({vid})",
            flush=True,
        )
        t0 = time.time()
        try:
            transcript, chunks = transcribe_video(
                gemini_key,
                args.model,
                v,
                glossary,
                include_frames=include_frames,
                fps=args.fps,
            )
            if not transcript:
                raise RuntimeError("Boş transkript döndü")
            sha = hashlib.sha256(transcript.encode("utf-8")).hexdigest()
            screen_count = len(SCREEN_LINE_REGEX.findall(transcript))
            record = {
                "channel": channel_info["title"],
                "channel_id": channel_info["channel_id"],
                "channel_handle": channel_info["handle"],
                "video_id": vid,
                "title": v["title"],
                "published_at": v["published_at"],
                "published_date": v["published_date"],
                "duration_seconds": v["duration_seconds"],
                "duration_label": v["duration_label"],
                "url": v["url"],
                "language": "tr",
                "extraction_method": method_label,
                "extraction_model": args.model,
                "extracted_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
                "transcript_sha256": f"sha256:{sha}",
                "screen_note_count": screen_count,
                "chunks": chunks,
                "transcript": transcript,
            }
            json_path.write_text(json.dumps(record, ensure_ascii=False, indent=2), encoding="utf-8")
            write_video_markdown(record, md_path)
            processed += 1
            processed_seconds += v["duration_seconds"]
            write_index_markdown(channel_info, videos, json_dir, md_dir)
            screen_tag = f", {screen_count} ekran notu" if screen_count else ""
            print(
                f"    ✓ kaydedildi ({time.time() - t0:.1f}s, {len(transcript)} karakter{screen_tag}) -> {md_path.name}",
                flush=True,
            )
            if args.delay > 0:
                time.sleep(args.delay)
        except QuotaExceededError as qe:
            print(f"    ! KOTA DOLDU: {qe}", file=sys.stderr)
            print("    İlerleme kaydedildi. Yarın aynı komutu tekrar çalıştırarak devam edebilirsin.")
            break
        except Exception as exc:
            errors += 1
            print(f"    ✗ HATA ({vid}): {exc}", file=sys.stderr)

    write_index_markdown(channel_info, videos, json_dir, md_dir)
    print(
        f"\nÖzet: {processed} video çevrildi ({processed_seconds / 60:.1f} dk), "
        f"{errors} hata. Liste: {(md_dir / '00-liste.md').relative_to(ROOT_DIR)}"
    )
    return 1 if errors and processed == 0 else 0


if __name__ == "__main__":
    raise SystemExit(main())
