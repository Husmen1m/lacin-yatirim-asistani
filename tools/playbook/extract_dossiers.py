"""
481 videonun tamamından 10 sütun için kronolojik kanıt dosyaları (dossiers),
59 ekran eğitimi özeti ve kitap/kanal/site envanteri çıkarır.
Çıktılar data/playbook/dossiers/ altına yazılır.
"""

from __future__ import annotations

import json
import re
from pathlib import Path

ROOT = Path(r"c:\Users\husey\Desktop\Ai_Projeler\Laçin yol haritası")
SRC_DIR = ROOT / "data" / "sources" / "lacin-arikan"
INDEX_DIR = ROOT / "data" / "playbook"
DOSSIER_DIR = ROOT / "data" / "playbook" / "dossiers"
DOSSIER_DIR.mkdir(parents=True, exist_ok=True)

# Sütun başına yüksek kesinlikli kanıt yakalayıcı regex'ler
DOSSIER_QUERIES: dict[str, list[str]] = {
    "01_zihniyet_vade_karakter": [
        r"\b(?:1|2|3|5|10|15|20)\s*yıl\w*\b.*\bvade\w*|\bvade\w*.*\b(?:1|2|3|5|10|15|20)\s*yıl\w*\b",
        r"\bçelik gibi\b|\besnek\w*.*psikoloji|\bpsikoloji\w*.*%(?:80|90|95)",
        r"\b%9[056]\b.*duygusal|\bduygusal\b.*\b%9[056]\b",
        r"\bkarakter\b.*\bvade\b|\bvade\b.*\bstrateji\b.*\bkarakter\b",
        r"\bfomo\b|\bsidik yarış\w*|\bbaşarı kültür\w*",
        r"\bpimpirik\w*|\bkumarbaz\b|\btrader\b.*(?:tavsiye etm|zor|kaybed)",
        r"\bdöngü\w*.*(?:3|5|10|15|50)\s*(?:ay|yıl)|\bcycle\w*.*(?:yukarı|aşağı|pazarlan)",
        r"\bsiyah kuğu\b|\b10\.?000 saat\b|\b80/20\b|\bpareto\b",
    ],
    "02_butce_borc_gelir_silahi": [
        r"\bgelir silah\w*|\b%15\b|\byüzde 15\b",
        r"\büçe böl\w*|\büçte bir\w*|\b1/3\b|\brule of thumb\b",
        r"\bbütçe\w*.*(?:yapmak|kalem|zorunlu|birikim|hesap)",
        r"\bborç\w*.*(?:köle|kötü|ev kredisi|mortgage|istisna|sıfır)",
        r"\bkredi kart\w*.*(?:tek|masraf|%12|%18|12|18|borç kart)",
        r"\baraba\b.*(?:2 milyon|3 milyon|50\.?000|75\.?000|sıfır araba|harcama|overbuying|%25|%30)",
        r"\bparayı kazan\w*.*biriktir\w*",
    ],
    "03_acil_durum_ve_yedek_akce": [
        r"\bacil durum fon\w*|\bemergency fund\b",
        r"\byedek akçe\w*|\bfırsat(?:lar)? sepet\w*",
        r"\bnakitte kal\w*|\bnakit.*(?:%5|%10|%20|%25|%30|%40|oran)",
        r"\b1\.?000 dolar\b|\b2\.?000 dolar\b|\b3[-, ]+6 ay\b",
        r"\bT\+1\b|\bT\+2\b",
    ],
    "04_dolar_bazli_degerleme_teknik": [
        r"\bUSDTRY\b|\bTradingView\b|\bKAMA\b|\bEMA\b|\bhareketli ortalama\w*",
        r"\bdolar baz\w*.*(?:maliyet|getiri|grafik|kayıp|bak)",
        r"\b72 kural\w*|\bdolar(?:ın)? enflasyon\w*|\b%[234]\b.*dolar|\bdolar.*\b%[234]\b",
        r"\breel getiri\b|\bnominal getiri\b|\bbaz etki\w*",
        r"\b(?:F/K|PD/DD|FAVÖK|FD/FAVÖK|ROE|ROIC|peg|nakit akış|borçluluk|özsermaye|bilanço|Fintables|KAP)\b",
        r"\b(?:RSI|MACD|Fibonacci|destek|direnç|çanak|kulp|flama|hacim|mum|haftalık|aylık grafik|bollinger)\b",
        r"\b3 şey\w*.*tarih|\btarih.*miktar.*dolar",
    ],
    "05_avci_toplayici_alis_cesitlendirme": [
        r"\bavcı toplayıcı\b|\bavlayıp topla\w*",
        r"\bkademeli alış\b|\binterval\b|\bbant aralığ\w*|\b0\.95\b|\b1\.05\b",
        r"\bçeşitlendir\w*|\byayılma\b|\bdiversification\b",
        r"\b(?:20|25|30|50|100|120|138|150)\b.*hisse|\bhisse.*\b(?:20|25|30|50|100|120|138|150)\b",
        r"\bstop[- ]?loss\b|\bkol kes\w*",
        r"\bpazarlanmıyor\b|\bher mal her fiyattan\b|\bdüştükçe daha (?:çok|fazla)",
        r"\beşit ağırlık\w*|\bsektör.*çeşitlendir",
    ],
    "06_kademeli_satis_sifir_maliyet": [
        r"\bkademeli satış\b|\bsıfır maliyet\w*",
        r"\bsepetten sepete\b|\bolmuş meyve\w*|\bolmamış tohum\w*",
        r"\b%10\b.*%15|\b%20\b.*%25|\b%70\b.*%30",
        r"\b(?:2x|3x|4x|5x|10x)\b.*(?:sat|maliyet|çıkar|sıfır)",
        r"\bkarda otur\w*|\bzararda otur\w*|\bkardan zarar\b|\bkâr realiz\w*|\bkar realiz\w*",
        r"\b(?:üçte bir|yarısını) sat\w*",
    ],
    "07_fon_sepeti_ve_bes": [
        r"\bBES(?:'\w+)?\b|\bbireysel emeklilik\b",
        r"\bdevlet katkı\w*|\b56 yaş\b|\b3[- ]4\b.*hesap|\bdört hesap\b|\b4 BES\b",
        r"\b9 (?:tane |farklı )?fon\b|\bfon sepet\w*|\bfon alım\w*",
        r"\bTEFAS\b|\bBEFAS\b|\byönetim ücret\w*|\bfon dağılım\w*",
        r"\byılda.*(?:2|3|4|6|12).*değiş|\bfon değiş\w*",
        r"\bpara piyasası fon\w*|\bhisse senedi fon\w*|\baltın fon\w*|\btemettü fon\w*",
    ],
    "08_altin_gumus_platin_parite": [
        r"\baltın gümüş rasyo\w*|\bgold silver\b|\bparite\w*",
        r"\bplatin\b|\bpaladyum\b|\bbakır\b",
        r"\bALTIN\.S1\b|\bkesme altın\b|\bfiziki altın\b|\bdarphane sertifika\w*",
        r"\b40 dolar\b|\b104\b|\b100'?ün üst|\b(?:48|50|52|60|70|80|90|100)\b.*rasyo|\brasyo.*\b(?:48|50|52|60|70|80|90|100)\b",
        r"\b(?:4\.?500|4\.?700|4\.?800|4\.?900|5\.?000|6\.?000)\b.*(?:ons|dolar|altın)",
    ],
    "09_eurobond_temettu_toprak_kripto": [
        r"\beurobond\b|\bkupon\b|\bCDS\b|\bstopaj\b.*eurobond|\bgelir vergisi\b.*kupon",
        r"\btemettü\w*.*(?:verim|fon|şirket|bel bağla|sıfır maliyet|sonsuz|temettühisseleri)",
        r"\btoprak\b|\btarla\b|\barsa\b|\bdükkan\b|\b5 yıl\b.*vergi|\bvergi\b.*5 yıl",
        r"\bkiracı\b|\b%25 kural\w*|\bev kredisi\b|\bgayrimenkul\b",
        r"\bkripto\b|\bbitcoin\b|\baltcoin\w*|\bethereum\b|\bsolana\b|\bshitcoin\b",
    ],
    "10_finansal_ozgurluk_matematigi": [
        r"\b300 kat\w*|\b200 kat\w*|\b400 kat\w*|\b500\b.*çarp",
        r"\b%4\b|\byüzde dört\b|\byüzde 4\b|\b%96\b|\b25 yıl\b",
        r"\bnet varlık\w*|\bpasif gelir\w*.*(?:sadece|zorunlu|yeterli|çeşitlendir)",
        r"\bfinansal özgürlük\b.*(?:süre|49 yaş|tanım|emekli|çalışmak zorunda)",
        r"\b450\.?000\b|\b1\.?500 dolar\b|\b1\.?000 dolar\b.*300",
    ],
}

RESOURCE_EXTRA_RE = re.compile(
    r"(?:bugünkü bonus|bugünün bonusu|kitap|YouTube kanal|web sitesi|tavsiye ediyorum|öneriyorum|okumanızı|yazarı)",
    re.IGNORECASE,
)


def split_paragraphs(transcript: str) -> list[tuple[str, str]]:
    """Transcript'i (timestamp, text) bloklarına ayırır."""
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


def main() -> None:
    catalog = json.loads((SRC_DIR / "catalog.json").read_text(encoding="utf-8"))["videos"]
    video_index = json.loads((INDEX_DIR / "video_index.json").read_text(encoding="utf-8"))
    pillar_map = json.loads((INDEX_DIR / "pillar_map.json").read_text(encoding="utf-8"))

    # Load all 481 JSONs chronologically (oldest -> newest so evolution is crystal clear!)
    docs = []
    for meta in catalog:
        vid = meta["video_id"]
        jp = SRC_DIR / f"{vid}.json"
        if not jp.exists():
            continue
        d = json.loads(jp.read_text(encoding="utf-8"))
        docs.append(d)
    docs.sort(key=lambda x: (x.get("published_at") or "", x.get("video_id") or ""))

    # 1. Per-pillar chronological evidence dossiers
    for pname, patterns in DOSSIER_QUERIES.items():
        regs = [re.compile(p, re.IGNORECASE) for p in patterns]
        lines = [f"# Kanıt Dosyası: {pname}", ""]

        # Top 25 anchor videos for this pillar
        anchors = pillar_map.get(pname, [])[:25]
        lines.append("## En Yüksek İlgili Ana Videolar (Top 25)")
        for a in anchors:
            lines.append(
                f"- `{a['published_at']}` | `{a['video_id']}` | {a['duration_seconds']}s | "
                f"skor={a['score']} | ekran={a['screen_note_count']} | {a['title']}"
            )
        lines.append("")
        lines.append("## Kronolojik Kanıt Paragrafları (2025-12-25 → 2026-12-01)")
        lines.append("")

        hit_videos = 0
        hit_paras = 0
        for d in docs:
            vid = d["video_id"]
            pub = d.get("published_at", "")
            title = d.get("title", "")
            paras = split_paragraphs(d.get("transcript", ""))
            matched = []
            for ts, ptxt in paras:
                if any(rg.search(ptxt) for rg in regs):
                    matched.append((ts, ptxt))
            if matched:
                hit_videos += 1
                hit_paras += len(matched)
                lines.append(f"### {pub} | `{vid}` | {title}")
                for ts, ptxt in matched:
                    # Keep full verbatim paragraph (truncate only if absurdly long >1600 chars)
                    lines.append(f"- **[{ts}]** {ptxt}")
                lines.append("")

        out_path = DOSSIER_DIR / f"dossier_{pname}.md"
        out_path.write_text("\n".join(lines), encoding="utf-8")
        print(f"{pname}: {hit_videos} video, {hit_paras} paragraf ({out_path.stat().st_size // 1024} KB)")

    # 2. All 59 screen-share tutorials & their [EKRAN:] notes
    s_lines = ["# 59 Ekran Paylaşımlı Eğitim Videoları — Tam Envanter", ""]
    for d in docs:
        if (d.get("screen_note_count") or 0) > 0:
            vid = d["video_id"]
            pub = d.get("published_at", "")
            title = d.get("title", "")
            s_lines.append(f"## {pub} | `{vid}` | {d.get('duration_seconds')}s | {d.get('screen_note_count')} ekran notu | {title}")
            for ts, ptxt in split_paragraphs(d.get("transcript", "")):
                if "[EKRAN:" in ptxt:
                    s_lines.append(f"- **[{ts}]** {ptxt}")
            s_lines.append("")
    sp = DOSSIER_DIR / "dossier_screen_tutorials.md"
    sp.write_text("\n".join(s_lines), encoding="utf-8")
    print(f"screen_tutorials: {sp.stat().st_size // 1024} KB")

    # 3. Books / channels / websites / bonuses across all 481 videos
    r_lines = ["# Kitap, Kanal, Web Sitesi ve Bonus Önerileri (481 Video)", ""]
    r_count = 0
    for d in docs:
        vid = d["video_id"]
        pub = d.get("published_at", "")
        title = d.get("title", "")
        matched = []
        for ts, ptxt in split_paragraphs(d.get("transcript", "")):
            if RESOURCE_EXTRA_RE.search(ptxt):
                # Skip car-only sahibinden ads unless book/site/channel also mentioned
                low = ptxt.lower()
                if "ilan numaras" in low and not any(k in low for k in ["kitap", "kanal", "site", "yazar", "ramsey", "graham", "tolle", "kiyosaki"]):
                    continue
                matched.append((ts, ptxt))
        if matched:
            r_count += len(matched)
            r_lines.append(f"### {pub} | `{vid}` | {title}")
            for ts, ptxt in matched:
                r_lines.append(f"- **[{ts}]** {ptxt}")
            r_lines.append("")
    rp = DOSSIER_DIR / "dossier_resources.md"
    rp.write_text("\n".join(r_lines), encoding="utf-8")
    print(f"resources: {r_count} paragraf ({rp.stat().st_size // 1024} KB)")

    # 4. All 481 video titles chronologically + 18 "genel_diger" check
    t_lines = ["# 481 Video Tam Kronolojik Başlık Listesi", ""]
    for i, e in enumerate(sorted(video_index, key=lambda x: (x["published_at"], x["video_id"])), 1):
        t_lines.append(
            f"{i:3d}. `{e['published_at']}` | `{e['video_id']}` | {e['duration_seconds']:4d}s | "
            f"`{e['primary_pillar']}` | sn={e['screen_note_count']} | {e['title']}"
        )
    tp = DOSSIER_DIR / "all_481_titles.md"
    tp.write_text("\n".join(t_lines), encoding="utf-8")
    print(f"all_481_titles: {tp.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
