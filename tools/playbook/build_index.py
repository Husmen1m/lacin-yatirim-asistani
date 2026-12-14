"""
481 videoluk Laçin Arıkan transkript arşivini deterministik olarak tarar,
tematik sütunlara eşler, sayısal/terimsel geçişleri çıkarır ve
data/playbook/ altında yapısal indeks dosyaları üretir.
"""

from __future__ import annotations

import json
import re
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SRC_DIR = ROOT / "data" / "sources" / "lacin-arikan"
OUT_DIR = ROOT / "data" / "playbook"
OUT_DIR.mkdir(parents=True, exist_ok=True)

# 10 Ana Sütun + 2 Yardımcı Kategori (kitap/kaynak ve araba/harcama)
PILLAR_PATTERNS: dict[str, list[str]] = {
    "01_zihniyet_vade_karakter": [
        r"\bvade\w*", r"\byatırımcı karakter\w*", r"\bpsikoloji\w*", r"\bfomo\b",
        r"\bsidik yarış\w*", r"\bbaşarı kültür\w*", r"\bkıyasla\w*", r"\bbeklenti\w*",
        r"\besnek\w*", r"\bçelik gibi\b", r"\bpimpirik\w*", r"\bdöngü\w*", r"\bcycle\w*",
        r"\bmomentum\b", r"\bkartopu\b", r"\bkonfor alan\w*", r"\bsiyah kuğu\b",
        r"\badım adım yatırım\b", r"\btrader\w*",
    ],
    "02_butce_borc_gelir_silahi": [
        r"\bbütçe\w*", r"\bgelir silah\w*", r"\bborç\w*", r"\bkredi kart\w*",
        r"\bmortgage\b", r"\btüketim\b", r"\bharcama kalem\w*", r"\b1/3\b",
        r"\büçe böl\w*", r"\büçte bir\w*", r"\b%15\b", r"\byüzde 15\b",
        r"\boverbuying\b", r"\baraba\b.*\bharcama\b", r"\bDave Ramsey\b",
    ],
    "03_acil_durum_ve_yedek_akce": [
        r"\bacil durum fon\w*", r"\bemergency fund\b", r"\byedek akçe\w*",
        r"\bfırsat(?:lar)? sepet\w*", r"\bnakitte kal\w*", r"\bsiyah kuğu\b",
        r"\b1\.?000 dolar\b", r"\b3[- ]6 ay\b", r"\b3,? 6 ay\b",
    ],
    "04_dolar_bazli_degerleme_teknik": [
        r"\bdolar baz\w*", r"\breel getiri\b", r"\bnominal getiri\b",
        r"\bUSDTRY\b", r"\bTradingView\b", r"\bKAMA\b", r"\bEMA\b",
        r"\bhareketli ortalama\w*", r"\bteknik analiz\b", r"\b72 kural\w*",
        r"\bdolar(?:ın)? enflasyon\w*", r"\bbilanço\b", r"\bF/K\b", r"\bPD/DD\b",
        r"\bFAVÖK\b", r"\bRSI\b", r"\bMACD\b", r"\bFibonacci\b", r"\bçanak\b",
        r"\btemel analiz\b", r"\bKAP\b", r"\bFintables\b",
    ],
    "05_avci_toplayici_alis_cesitlendirme": [
        r"\bavcı toplayıcı\b", r"\bavlayıp topla\w*", r"\bkademeli alış\b",
        r"\bçeşitlendir\w*", r"\byayılma\b", r"\bdiversification\b",
        r"\b138\b", r"\b100'?den fazla\b", r"\bpazarlan\w*", r"\bstop[- ]?loss\b",
        r"\bkol kes\w*", r"\bbant aralığ\w*", r"\binterval\w*",
    ],
    "06_kademeli_satis_sifir_maliyet": [
        r"\bkademeli satış\b", r"\bsıfır maliyet\w*", r"\bsepetten sepete\b",
        r"\bolmuş meyve\w*", r"\bolmamış tohum\w*", r"\bkar realiz\w*",
        r"\bkâr realiz\w*", r"\b%10\b.*\b%15\b", r"\b3x\b", r"\b2x\b",
        r"\bmaliyeti(?:mi|ni|nizi)? çıkar\w*", r"\bkarda otur\w*",
    ],
    "07_fon_sepeti_ve_bes": [
        r"\bBES(?:'\w+)?\b", r"\bbireysel emeklilik\b", r"\bdevlet katkı\w*",
        r"\bTEFAS\b", r"\bBEFAS\b", r"\b9 (?:tane |farklı )?fon\b",
        r"\bfon sepet\w*", r"\bfon alım\w*", r"\byönetim ücret\w*",
        r"\b56 yaş\b", r"\bfon dağılım\w*", r"\byatırım fon\w*",
    ],
    "08_altin_gumus_platin_parite": [
        r"\baltın\b", r"\bgümüş\b", r"\bplatin\b", r"\bpaladyum\b",
        r"\brasyo\w*", r"\bparite\w*", r"\bALTIN\.S1\b", r"\bkesme altın\b",
        r"\bfiziki altın\b", r"\b40 dolar\b", r"\b104\b", r"\bXAU\b", r"\bXAG\b",
        r"\bgram altın\b", r"\bons\b",
    ],
    "09_eurobond_temettu_toprak_kripto": [
        r"\beurobond\b", r"\bkupon\b", r"\bCDS\b", r"\btahvil\b", r"\bbono\b",
        r"\btemettü\w*", r"\btoprak\b", r"\btarla\b", r"\barsa\b", r"\bdükkan\b",
        r"\bkiracı\b", r"\bgayrimenkul\b", r"\b5 yıl\b.*\bvergi\b",
        r"\bkripto\b", r"\bbitcoin\b", r"\baltcoin\w*", r"\bethereum\b",
        r"\bsolana\b", r"\btemettühisseleri\.com\b",
    ],
    "10_finansal_ozgurluk_matematigi": [
        r"\bfinansal özgürlük\b", r"\b300 kat\w*", r"\b200 kat\w*",
        r"\b300 kural\w*", r"\b%4\b", r"\byüzde dört\b", r"\byüzde 4\b",
        r"\bpasif gelir\w*", r"\bnet varlık\w*", r"\bkendimi emekli\b",
        r"\b49 yaş\w*", r"\bçekim oran\w*", r"\bfire\b",
    ],
}

RESOURCE_PATTERNS: dict[str, str] = {
    "Dave Ramsey": r"\bDave Ramsey\b",
    "Benjamin Graham / Akıllı Yatırımcı": r"\bBenjamin Graham\b|\bAkıllı Yatırımcı\b",
    "Warren Buffett": r"\bWarren Buffett\b|\bBuffett\b",
    "Peter Lynch": r"\bPeter Lynch\b",
    "Robert Kiyosaki / Zengin Baba Yoksul Baba": r"\bKiyosaki\b|\bZengin Baba\b",
    "Eckhart Tolle / Şimdinin Gücü": r"\bEckhart Tolle\b|\bŞimdinin Gücü\b",
    "Malcolm Gladwell / Blink": r"\bMalcolm Gladwell\b|\bBlink\b",
    "Napoleon Hill / Düşün ve Zengin Ol": r"\bNapoleon Hill\b|\bDüşün ve Zengin Ol\b",
    "Nassim Taleb / Siyah Kuğu": r"\bTaleb\b|\bSiyah Kuğu\b",
    "Morgan Housel / Paranın Psikolojisi": r"\bMorgan Housel\b|\bParanın Psikolojisi\b",
    "Charlie Munger": r"\bMunger\b",
    "Ray Dalio": r"\bRay Dalio\b",
    "Howard Marks": r"\bHoward Marks\b",
    "temettühisseleri.com": r"temettühisseleri\.com",
    "TradingView": r"\bTradingView\b",
    "Fintables": r"\bFintables\b",
    "TEFAS / BEFAS": r"\bTEFAS\b|\bBEFAS\b",
    "Metin Altın": r"\bMetin Altın\b",
    "Mert Başaran": r"\bMert Başaran\b",
    "And Mehmet Çetin": r"\bAnd Mehmet Çetin\b",
    "Şenay Akkurt": r"\bŞenay Akkurt\b",
    "Seinfeld / George Costanza": r"\bSeinfeld\b",
}

COMPILED_PILLARS = {
    k: [re.compile(p, re.IGNORECASE) for p in pats]
    for k, pats in PILLAR_PATTERNS.items()
}
COMPILED_RESOURCES = {
    k: re.compile(p, re.IGNORECASE) for k, p in RESOURCE_PATTERNS.items()
}


def main() -> None:
    catalog = json.loads((SRC_DIR / "catalog.json").read_text(encoding="utf-8"))["videos"]
    entries = []
    pillar_counts: Counter[str] = Counter()
    pillar_primary: Counter[str] = Counter()
    resource_hits: dict[str, list[dict]] = defaultdict(list)

    total_chars = 0
    total_sec = 0
    type_counts: Counter[str] = Counter()

    for idx, meta in enumerate(catalog, 1):
        vid = meta["video_id"]
        jp = SRC_DIR / f"{vid}.json"
        if not jp.exists():
            continue
        data = json.loads(jp.read_text(encoding="utf-8"))
        txt = data.get("transcript", "")
        title = data.get("title", meta.get("title", ""))
        dur = int(data.get("duration_seconds") or 0)
        sn = int(data.get("screen_note_count") or 0)
        pub = data.get("published_at") or meta.get("published_at") or ""

        total_chars += len(txt)
        total_sec += dur

        if sn > 0:
            vtype = "screen_tutorial"
        elif dur < 95:
            vtype = "short"
        else:
            vtype = "long_lesson"
        type_counts[vtype] += 1

        # Score each pillar (title matches count 3x, transcript matches count 1x capped at 10 per pattern)
        scores: dict[str, int] = {}
        matched_terms: dict[str, list[str]] = {}
        for pname, regs in COMPILED_PILLARS.items():
            sc = 0
            terms = []
            for rg in regs:
                th = len(rg.findall(title))
                bh = len(rg.findall(txt))
                if th or bh:
                    sc += th * 4 + min(bh, 12)
                    terms.append(rg.pattern)
            if sc > 0:
                scores[pname] = sc
                matched_terms[pname] = terms
                pillar_counts[pname] += 1

        sorted_pillars = sorted(scores.items(), key=lambda x: x[1], reverse=True)
        primary = sorted_pillars[0][0] if sorted_pillars else "00_genel_diger"
        pillar_primary[primary] += 1

        # Resource hits
        vid_resources = []
        for rname, rg in COMPILED_RESOURCES.items():
            if rg.search(txt) or rg.search(title):
                vid_resources.append(rname)
                resource_hits[rname].append({
                    "video_id": vid,
                    "published_at": pub,
                    "title": title,
                })

        entries.append({
            "catalog_rank": idx,
            "video_id": vid,
            "published_at": pub,
            "duration_seconds": dur,
            "title": title,
            "video_type": vtype,
            "screen_note_count": sn,
            "char_count": len(txt),
            "primary_pillar": primary,
            "pillar_scores": dict(sorted_pillars),
            "resources": vid_resources,
        })

    # Write rich video index
    (OUT_DIR / "video_index.json").write_text(
        json.dumps(entries, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )

    # Write per-pillar ranked video lists
    per_pillar: dict[str, list[dict]] = defaultdict(list)
    for e in entries:
        for pname, sc in e["pillar_scores"].items():
            if sc >= 4 or pname == e["primary_pillar"]:
                per_pillar[pname].append({
                    "video_id": e["video_id"],
                    "published_at": e["published_at"],
                    "duration_seconds": e["duration_seconds"],
                    "video_type": e["video_type"],
                    "screen_note_count": e["screen_note_count"],
                    "score": sc,
                    "is_primary": pname == e["primary_pillar"],
                    "title": e["title"],
                })
    for pname in per_pillar:
        per_pillar[pname].sort(key=lambda x: (x["is_primary"], x["score"], x["duration_seconds"]), reverse=True)

    (OUT_DIR / "pillar_map.json").write_text(
        json.dumps(per_pillar, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )

    (OUT_DIR / "resources_index.json").write_text(
        json.dumps(
            {k: sorted(v, key=lambda x: x["published_at"], reverse=True) for k, v in sorted(resource_hits.items(), key=lambda kv: len(kv[1]), reverse=True)},
            ensure_ascii=False,
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )

    stats = {
        "total_videos": len(entries),
        "total_hours": round(total_sec / 3600, 2),
        "total_chars": total_chars,
        "video_types": dict(type_counts),
        "pillar_primary_counts": dict(sorted(pillar_primary.items())),
        "pillar_mention_counts": dict(sorted(pillar_counts.items())),
        "pillar_high_relevance_counts": {k: len(v) for k, v in sorted(per_pillar.items())},
        "top_resources": {k: len(v) for k, v in sorted(resource_hits.items(), key=lambda kv: len(kv[1]), reverse=True)},
    }
    (OUT_DIR / "corpus_stats.json").write_text(
        json.dumps(stats, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )

    print(json.dumps(stats, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
