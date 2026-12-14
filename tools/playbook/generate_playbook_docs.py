"""
Generates docs/playbook/00-master-playbook.md through 11-sadelestirme-ve-evrim-defteri.md
directly from the verified rules/lacin-rules-v1.yaml and data/playbook/* indexes
so that 100% of quotes, timestamps, video IDs, and simplification notes stay
in strict single-source-of-truth sync.
"""
from __future__ import annotations

import json
from pathlib import Path
import yaml

ROOT = Path(r"c:\Users\husey\Desktop\Ai_Projeler\Laçin yol haritası")
OUT_DIR = ROOT / "docs" / "playbook"
OUT_DIR.mkdir(parents=True, exist_ok=True)

PILLARS: list[tuple[str, str, str, str, list[str]]] = [
    (
        "01_zihniyet_vade_karakter",
        "01-zihniyet-vade-karakter.md",
        "Sütun 01 — Zihniyet, Vade ve Yatırımcı Karakteri",
        (
            "Laçin Arıkan sisteminin temel direği teknik indikatörler değil **yatırımcı psikolojisi**dir. "
            "Tüm 481 videoda tekrarlanan ana eksen üç faktörün tutarlılığıdır: **Vade**, **Portföy Stratejisi** "
            "ve **Yatırımcı Karakteri**. Kısa vadeli al-sat (day trade) %97 kaybetme oranıyla reddedilir; "
            "kredili/kaldıraçlı işlemler ve tek seviyeden büyük sermaye girişi 'kaybetmenin kuralı' sayılır."
        ),
        [
            "Bu işlem benim belirlediğim 5+ yıllık vademe ve portföy stratejime gerçekten uyuyor mu?",
            "Fiyat %30–%50 düştüğünde uykumu kaçırmayacak, kumarbaz psikolojisine sokmayacak büyüklükte mi?",
            "FOMO veya sosyal medya gürültüsüyle mi hareket ediyorum, yoksa önceden yazdığım plana mı uyuyorum?",
        ],
    ),
    (
        "02_butce_borc_gelir_silahi",
        "02-butce-borc-gelir-silahi.md",
        "Sütun 02 — Bütçe, Borç Disiplini ve Gelir Silahı",
        (
            "Yatırım yapabilmek için önce sürdürülebilir nakit akışı (**Gelir Silahı**) inşa edilir. "
            "Tüketici borçları sıfırlanır (tek istisna oturulacak ilk ev için maks. 15 yıl sabit mortgage), "
            "kredi kartının ortalama %12–%18 fazla harcatan bir 'borç kartı' olduğu kabul edilir ve araba gibi "
            "değer kaybeden tüketim malları net varlığın çok küçük bir oranında (%1 altı ideal, %1–%5 normal) tutulur. "
            "Net gelirin en az **%15'i** yatırıma ayrılır ve yatırımlık sermaye yaklaşık **1/3** kuralıyla dağıtılır."
        ),
        [
            "Yatırıma ayırdığım bu tutar net gelirin en az %15 hedefiyle ve aylık bütçemle uyumlu mu?",
            "Tüketici borcu veya kredi kartı borcu taşırken riskli varlığa giriş yapmıyor muyum?",
            "Portföy dağılımım 1/3 (Hisse+Fon+BES / Toprak+Altın / Fırsat Fonu) dengesinden aşırı saptı mı?",
        ],
    ),
    (
        "03_acil_durum_ve_yedek_akce",
        "03-acil-durum-ve-yedek-akce.md",
        "Sütun 03 — Acil Durum Fonu ve Yedek Akçe (Fırsat Fonu)",
        (
            "Laçin nakdi üçe ayırır: **Günlük Nakit**, **Acil Durum Fonu** ve **Fırsat Fonu (Yedek Akçe)**. "
            "İki katmanlı acil durum fonu (anında erişilebilir **$2.500** kısa dönem + **3–6 aylık** gider) kurulmadan "
            "hisse/BES biriktirmek, ilk krizde zararına satışa zorlar. Ayrıca portföy asla %100 malda bırakılmaz; "
            "**%25–%33** bandındaki Fırsat Fonu büyük düşüşlerde tek kurşun yerine %5'lik dilimlerle kademeli kullanılır."
        ),
        [
            "Kısa dönem ($2.500) ve 3–6 aylık acil durum fonum dokunulmaz şekilde hazır mı?",
            "Bu alım sonrasında Fırsat Fonum (Yedek Akçe) %25 alt sınırının altına düşüyor mu?",
            "Fırsat fonunu tek seferde mi harcıyorum, yoksa kademeli dilimlerle mi devreye alıyorum?",
        ],
    ),
    (
        "04_dolar_bazli_degerleme_teknik",
        "04-dolar-bazli-degerleme-teknik.md",
        "Sütun 04 — Dolar Bazlı Değerleme, %3 USD Enflasyonu ve Sade Teknik Analiz",
        (
            "TL nominal grafikler yüksek enflasyon nedeniyle yanıltıcıdır; tüm varlıklar **`SEMBOL/USDTRY`** ile "
            "dolar bazlı ve **yıllık %3 USD enflasyonu** düzeltmesiyle (72 kuralı: 24 yılda 2×) reel olarak ölçülür. "
            "Her alış lotu için **3 zorunlu veri** (tarih, miktar, birim USD maliyet) kaydedilir, 4. kolon çıkış hedefi "
            "için boş bırakılır. 5 yıllık USD grafikte **ciddi yükseliş → ciddi düşüş → yatay/testere** üçlüsü ve "
            "EMA (25/50/100/200) + KAMA altında kalış aranır."
        ),
        [
            "Bu varlığın 5 yıllık dolar bazlı (`SEMBOL/USDTRY`) grafiğinde yükseliş–düşüş–yatay döngüsünü gördüm mü?",
            "Nominal TL kârı yerine yıllık %3 USD enflasyonu düşülmüş reel USD maliyetime baktım mı?",
            "Tarih, miktar ve birim USD maliyet kaydını deftere işliyor muyum?",
        ],
    ),
    (
        "05_avci_toplayici_alis_cesitlendirme",
        "05-avci-toplayici-alis-cesitlendirme.md",
        "Sütun 05 — Avcı-Toplayıcı Kademeli Alış ve Geniş Çeşitlendirme",
        (
            "**Avcı-Toplayıcı Strateji**, kimsenin konuşmadığı ('pazarlanmayan') varlıkları yatay bantta küçük "
            "adımlarla toplamaktır. Hedef USD seviyesi belirlendikten sonra fiyat yukarı çıktıkça lot azaltılır, "
            "aşağı indikçe ağırlık merkezini düşürmek için lot artırılır. Tek hisse/tek sektör riskinden kaçınılır "
            "(Laçin'de 138 hisse; standart bireysel portföyde 20–30+ hisse veya fon sepeti) ve otomatik stop-loss "
            "kurumsal algoritmalarca avlandığı için uzun vadeli toplama stratejisinde kullanılmaz."
        ),
        [
            "Bu varlık şu anda herkese pazarlanan bir zirvede mi, yoksa kimsenin bakmadığı bir yatay/dip bölgesinde mi?",
            "Fiyat hedef USD bandının üstündeyse lotumu azalttım mı, altındaysa kademeli artırdım mı?",
            "Tek bir hisseye veya sektöre aşırı yoğunlaşıyor muyum?",
        ],
    ),
    (
        "06_kademeli_satis_sifir_maliyet",
        "06-kademeli-satis-sifir-maliyet.md",
        "Sütun 06 — Kademeli Satış, Sıfır Maliyet ve Sepetten Sepete Transfer",
        (
            "Almak kadar **olmuş meyveyi toplamak** da disipline bağlıdır. Reel USD hedef bölgesine (2x–3x–4x+) "
            "yaklaşıldığında tek seferde satıp 'sattım uçtu' veya 'satmadım düştü' stresi yaşamak yerine 4 yükselen "
            "kademede **%10, %15, %20 ve %25** (toplam **%70**) çıkış yapılır. Kalan **%30** hisse artık **sıfır "
            "maliyet + kâr ('hediyenin hediyesinin hediyesi')** olarak kalır. Satıştan gelen nakit harcanmaz, "
            "**Sepetten Sepete** ilkesiyle portföydeki en iskontolu/olmamış varlıklara aktarılır."
        ),
        [
            "Bu satış işlemi beni reel USD bazlı sıfır maliyet eşiğine yaklaştırıyor veya geçiriyor mu?",
            "4 kademeli (%10/%15/%20/%25) planı bozup panikle tamamını mı satıyorum?",
            "Satıştan elde edilen nakdi tüketim harcaması yerine en iskontolu sepete/fırsat fonuna mı aktarıyorum?",
        ],
    ),
    (
        "07_fon_sepeti_ve_bes",
        "07-fon-sepeti-ve-bes.md",
        "Sütun 07 — Fon Sepeti (9 Fon) ve BES Stratejisi",
        (
            "Bireysel hisse seçimine zaman ayıramayan veya psikolojisini korumak isteyen yatırımcılar için "
            "çeşitlendirilmiş **fon sepeti** (Laçin'de farklı kategorilerden **9 fon**, 2'si temettü fonu) güçlü bir "
            "omurgadır. Her ay düzenli fonlama yapılırken eşit oran şart değildir; **o ay en çok düşen fonlara daha "
            "yüksek pay** verilir. **BES**'te ise devlet katkısı %30'dan %20'ye inse de 5–10+ yıl vade, **3–4 ayrı "
            "hesap** ve döngü takibiyle **yılda maksimum 2–3 fon dağılım değişikliği** esas alınır."
        ),
        [
            "Bu ayki düzenli fon alımında o ay en çok düşen fonlara daha yüksek ağırlık verdim mi?",
            "BES fon dağılım değişikliği hakkımı bu yıl 2–3 değişikliğin üzerine çıkararak kısa vadeli telaşa mı kapılıyorum?",
            "Aynı hisseleri taşıyan fonları tekrarlamak yerine gerçek kategori çeşitlendirmesi yaptım mı?",
        ],
    ),
    (
        "08_altin_gumus_platin_parite",
        "08-altin-gumus-platin-parite.md",
        "Sütun 08 — Altın, Gümüş, Platin ve Parite (Rasyo) Stratejisi",
        (
            "Değerli madenler 'her fiyattan alınır' mantığıyla değil, döngü ve **parite (rasyo)** disipliniyle "
            "yönetilir. TL/USD'ye dönmeden doğrudan banka paritesiyle makas azaltılır. **Altın/Gümüş rasyosu "
            "(XAU/XAG)** 90–100+ (tarihsel uç 104) seviyelerine çıktığında altından gümüşe geçiş, **60 (sağlamcı)** "
            "veya **50** altına indiğinde gümüşten altına dönüş yapılarak altın gramı artırılır. **Platin (XPT)** "
            "ayrı bir döngü olarak kimsenin bakmadığı dönemlerde takip edilir."
        ),
        [
            "Altın veya gümüşü herkesin konuştuğu bir coşku zirvesinde mi alıyorum, yoksa döngü dibinde/rasyo ucunda mı?",
            "Dönüşümü TL/USD üzerinden çift makas ödeyerek mi, yoksa doğrudan banka paritesiyle mi yapıyorum?",
            "XPT/XAU eşiğinin Laçin'in birebir rakamı değil yapılandırılabilir mühendislik eşiği olduğunun farkında mıyım?",
        ],
    ),
    (
        "09_eurobond_temettu_toprak_kripto",
        "09-eurobond-temettu-toprak-kripto.md",
        "Sütun 09 — Eurobond, Temettü, Toprak/Gayrimenkul ve Kripto",
        (
            "Çoklu varlık sepetinin nakit akışı ve reel koruma ayakları bu sütunda toplanır: **Eurobond** kupon "
            "gelirlerinin tamamı harcanırsa USD enflasyonu anaparayı eritir; en az **%50'si yeniden yatırılır**. "
            "**Temettü** tek hisseye bağlanmaz, iyi yönetilen temettü fonlarıyla desteklenir. **Toprak/gayrimenkul** "
            "5 yıl elde tutma sonrası sıfır değer artış vergisi avantajıyla uzun vadeli nüfus/gelişim analizine "
            "dayanır. **Kripto** yüksek risklidir; yalnızca küçük bir portföy payı, kademeli giriş ve sıfır maliyetle yönetilir."
        ),
        [
            "Eurobond/temettü nakit akışının en az %50'sini anaparayı korumak için yeniden yatırıma ayırdım mı?",
            "Eurobond kupon beyan sınırını ve gayrimenkul 5 yıl vergi kuralını güncel mevzuata göre kontrol ettim mi?",
            "Kripto ağırlığım belirlediğim küçük risk sınırını (varsayılan %5) aşıyor mu?",
        ],
    ),
    (
        "10_finansal_ozgurluk_matematigi",
        "10-finansal-ozgurluk-matematigi.md",
        "Sütun 10 — Finansal Özgürlük Matematiği (300× ve %4 Kuralı)",
        (
            "Finansal özgürlük çok zengin olmak değil, **başkası için çalışmak zorunda olmamaktır**. Temel hedef "
            "formülü: **Hedef Net Yatırım Varlığı = Aylık Gider (USD) × 300** (ör. $1.500 × 300 = $450.000; "
            "$2.000 × 300 = $600.000). Bu tutarın yılda **%4'ü** çekilirken kalan anaparanın USD enflasyonu üzerinde "
            "büyütülmesi hedeflenir. İlk yıllardaki art arda kriz riskine (**sequence-of-returns**) karşı "
            "çeşitlendirme ve nakit/pasif gelir tamponu korunur."
        ),
        [
            "Aylık gerçek giderimi USD cinsinden dürüstçe hesaplayıp 300× hedefimi güncelledim mi?",
            "Net varlık hesabımda değer kaybeden tüketim mallarını (araba vb.) yatırım varlığından ayırdım mı?",
            "Emeklilik başlangıcında art arda 2–3 kötü yıl riskine karşı nakit/pasif gelir yastığım hazır mı?",
        ],
    ),
]


def main() -> None:
    rules_doc = yaml.safe_load((ROOT / "rules" / "lacin-rules-v1.yaml").read_text(encoding="utf-8"))
    rules = rules_doc["rules"]
    corpus_stats = json.loads((ROOT / "data" / "playbook" / "corpus_stats.json").read_text(encoding="utf-8"))
    pillar_map = json.loads((ROOT / "data" / "playbook" / "pillar_map.json").read_text(encoding="utf-8"))

    by_pillar: dict[str, list[dict]] = {}
    for r in rules:
        by_pillar.setdefault(r["pillar"], []).append(r)

    # 1. Generate 01..10 pillar docs
    for pkey, fname, title, intro, psych_qs in PILLARS:
        prules = by_pillar.get(pkey, [])
        anchors = pillar_map.get(pkey, [])[:10]
        lines = [
            f"# {title}",
            "",
            f"> **Kapsam:** 481 video (86,80 saat, `2025-12-25` → `2026-12-01`) | "
            f"**Doğrudan Eşleşen Kural Sayısı:** {len(prules)} | "
            f"**Kanıt Kaynağı:** [`rules/lacin-rules-v1.yaml`](../../rules/lacin-rules-v1.yaml)",
            "",
            "## Özet ve İlke Çerçevesi",
            "",
            intro,
            "",
            "## Kanıtlı Kurallar",
            "",
        ]
        for r in prules:
            lines.append(f"### `{r['id']}` — {r['title']}")
            lines.append(f"- **Kategori / Uygulama Tipi:** `{r['category']}` / `{r['enforcement']}` | **Durum:** `{r['status']}`")
            lines.append(f"- **Özet:** {r['summary']}")
            if r.get("parameters"):
                params_str = ", ".join(f"`{k}={v}`" for k, v in r["parameters"].items())
                lines.append(f"- **Parametreler:** {params_str}")
            if r.get("exceptions"):
                lines.append("- **İstisnalar ve Bağlam:**")
                for ex in r["exceptions"]:
                    lines.append(f"  - {ex}")
            lines.append(f"- **Sadeleştirme / Normalleştirme Notu:** {r['sadelestirme_notu']}")
            lines.append("- **Birebir Transkript Kanıtları:**")
            for ev in r["evidence"]:
                lines.append(
                    f"  - `{ev['published_at'][:10]}` | `{ev['video_id']}` | `[{ev['timestamp']}]` | *{ev['video_title']}*  \n"
                    f"    > \"{ev['verbatim_quote']}\""
                )
            if r.get("evolution"):
                lines.append("- **Kronolojik Evrim:**")
                for evo in r["evolution"]:
                    lines.append(f"  - `{evo['date']}` (`{evo['video_id']}`): {evo['note']}")
            lines.append("")

        lines.append("## Karar Öncesi Psikoloji ve Disiplin Kontrol Soruları")
        lines.append("")
        for i, q in enumerate(psych_qs, 1):
            lines.append(f"{i}. {q}")
        lines.append("")

        lines.append("## Bu Sütundaki En Yüksek İlgili Ana Videolar (Top 10)")
        lines.append("")
        lines.append("| Tarih | Video ID | Süre | Ekran Notu | Başlık |")
        lines.append("| :--- | :--- | ---: | ---: | :--- |")
        for a in anchors:
            lines.append(
                f"| `{a['published_at'][:10]}` | `{a['video_id']}` | {a['duration_seconds']}s | "
                f"{a['screen_note_count']} | {a['title']} |"
            )
        lines.append("")
        (OUT_DIR / fname).write_text("\n".join(lines), encoding="utf-8")

    # 2. Generate 00-master-playbook.md
    m_lines = [
        "# Laçin Arıkan — Master Yatırım Playbook'u (v1.0)",
        "",
        "> **Veri Tabanı:** `@LaçinArıkan` kanalının **481 / 481** halka açık videosu (**86,80 saat**, `2025-12-25` → `2026-12-01`, 4.103.619 karakter, 59 ekran paylaşımlı eğitim).  ",
        "> **Makine Okunur Tek Doğru Kaynak:** [`rules/lacin-rules-v1.yaml`](../../rules/lacin-rules-v1.yaml) (**26 kural, 67 birebir doğrulanmış alıntı**).  ",
        "> **Şeffaflık İlkesi:** Her türlü aralık/normalleştirme/evrim [`11-sadelestirme-ve-evrim-defteri.md`](11-sadelestirme-ve-evrim-defteri.md) içinde eksiksiz listelenmiştir.",
        "",
        "## 1. Sistemin Ana Omurgası: 5 Adım Stratejisi ve 3 Temel Faktör",
        "",
        "Laçin Arıkan'ın tüm külliyatı kısa vadeli al-sat (trading) yerine **uzun vadeli, çoklu varlıklı, dolar bazlı ve döngü odaklı servet inşası** üzerine kuruludur:",
        "",
        "1. **Üç Temel Faktör (`R-01-01`):** Her karar önce yatırımcının kendi **Vadesi** (varsayılan 5+ yıl, uzun vizyon 10+ yıl), **Portföy Stratejisi** ve **Yatırımcı Karakteri** süzgecinden geçer.",
        "2. **Disiplin & Zemin (`R-02-01..04`, `R-03-01..02`):** Borçsuzluk (tek istisna ilk oturulacak ev için maks. 15 yıl sabit mortgage), net gelirin en az **%15'i** yatırım, iki katmanlı **Acil Durum Fonu** ($2.500 kısa dönem + 3–6 aylık gider) ve **%25–%33 Fırsat Fonu (Yedek Akçe)**.",
        "3. **Ölçüm & Değerleme (`R-04-01..03`):** Tüm varlıklar `SEMBOL/USDTRY` ve **yıllık %3 USD enflasyonu** ile reel USD bazında ölçülür; her lot için **tarih, miktar, birim USD maliyet** tutulur; 5 yıllık USD grafikte yükseliş–düşüş–yatay döngüsü ve EMA/KAMA altı aranır.",
        "4. **Avcı-Toplayıcı Alış & Kademeli Satış (`R-05-01..03`, `R-06-01..03`):** Hedef USD bandın altında artan, üstünde azalan lotlarla toplama; 2x–3x–4x+ reel USD primde 4 kademede **%10 / %15 / %20 / %25 (= %70)** çıkış, kalan **%30** ile **Sıfır Maliyet + Kâr** ve **Sepetten Sepete** aktarım.",
        "5. **Çoklu Varlık & 300× Finansal Özgürlük (`R-07..10`):** 9 fonluk sepet (düşene daha yüksek aylık pay), 3–4 hesaplı BES (yılda maks. 2–3 değişiklik, %20 devlet katkısı), `XAU/XAG` (100+→gümüş, 60/50→altın) & `XPT/XAU` parite takibi, Eurobond (%50 kupon yeniden yatırımı), toprak (5 yıl vergi muafiyeti) ve **Aylık Gider × 300 (%4 kuralı)** hedefi.",
        "",
        "## 2. 10 Sütun Haritası ve Kural Dağılımı",
        "",
        "| # | Sütun Dosyası | Ana Video | Geçiş Sayısı | Kural ID'leri |",
        "| :---: | :--- | ---: | ---: | :--- |",
    ]
    for idx, (pkey, fname, title, _, _) in enumerate(PILLARS, 1):
        p_cnt = corpus_stats["pillar_primary_counts"].get(pkey, 0)
        m_cnt = corpus_stats["pillar_mention_counts"].get(pkey, 0)
        r_ids = ", ".join(f"`{r['id']}`" for r in by_pillar.get(pkey, []))
        m_lines.append(f"| {idx:02d} | [{title}]({fname}) | {p_cnt} | {m_cnt} | {r_ids} |")

    m_lines.extend([
        "",
        "## 3. Külliyatta En Sık Referans Verilen Kaynaklar ve Araçlar",
        "",
        "| Kaynak / Araç | Video Sayısı | Kullanım Bağlamı |",
        "| :--- | ---: | :--- |",
    ])
    for res_name, cnt in list(corpus_stats.get("top_resources", {}).items())[:15]:
        m_lines.append(f"| {res_name} | {cnt} | Yatırım disiplini / analiz / veri kaynağı |")

    m_lines.extend([
        "",
        "## 4. Kural Kataloğu Hızlı Özeti",
        "",
        "| ID | Başlık | Tip | Durum | Sadeleştirme Var mı? |",
        "| :--- | :--- | :--- | :--- | :--- |",
    ])
    for r in rules:
        has_simp = "Hayır (Birebir)" if r["sadelestirme_notu"].startswith("Yok") else "Evet (Belgelendi → `11`)"
        m_lines.append(f"| `{r['id']}` | {r['title']} | `{r['enforcement']}` | `{r['status']}` | {has_simp} |")
    m_lines.append("")
    (OUT_DIR / "00-master-playbook.md").write_text("\n".join(m_lines), encoding="utf-8")

    # 3. Generate 11-sadelestirme-ve-evrim-defteri.md
    s_lines = [
        "# Sadeleştirme, Mühendislik Normalleştirmesi ve Kronolojik Evrim Defteri",
        "",
        "> **Amaç:** Sıfır gizli sadeleştirme ilkesi gereği, `rules/lacin-rules-v1.yaml` içindeki **tüm 26 kuralın** "
        "orijinal kaynak ifadeleriyle motor parametreleri arasındaki her türlü normalleştirme, varsayılan seçimi, "
        "dışarıda bırakılan istisna ve `2025-12-25` → `2026-12-01` tarih aralığındaki görüş evrimleri burada eksiksiz raporlanır.",
        "",
        "## 1. Sadeleştirme / Normalleştirme Yapılan Kurallar (Detaylı Döküm)",
        "",
    ]
    simp_count = 0
    exact_rules = []
    evolved_rules = []
    for r in rules:
        if r.get("evolution"):
            evolved_rules.append(r)
        if r["sadelestirme_notu"].startswith("Yok"):
            exact_rules.append(r)
        else:
            simp_count += 1
            s_lines.append(f"### `{r['id']}` — {r['title']}")
            s_lines.append(f"- **Sadeleştirme / Normalleştirme Notu:** {r['sadelestirme_notu']}")
            if r.get("parameters"):
                s_lines.append("- **Motora Aktarılan Yapılandırılabilir Parametreler:** " + ", ".join(f"`{k}={v}`" for k, v in r["parameters"].items()))
            if r.get("exceptions"):
                s_lines.append("- **Korunan İstisnalar:**")
                for ex in r["exceptions"]:
                    s_lines.append(f"  - {ex}")
            s_lines.append("")

    s_lines.extend([
        f"*(Toplam **{simp_count}** kuralda şeffaf aralık/normalleştirme notu kayıtlıdır; kalan **{len(exact_rules)}** kural kaynakta birebir yer aldığı şekliyle aktarılmıştır.)*",
        "",
        "## 2. Kaynaktan Birebir Aktarılan Kurallar (Sadeleştirme Yok)",
        "",
        "| Kural ID | Başlık | Not |",
        "| :--- | :--- | :--- |",
    ])
    for r in exact_rules:
        s_lines.append(f"| `{r['id']}` | {r['title']} | {r['sadelestirme_notu']} |")

    s_lines.extend([
        "",
        "## 3. Kronolojik Evrim ve Güncelleme Kayıtları (`2025-12-25` → `2026-12-01`)",
        "",
        "Zaman içinde değişen koşullar veya güncellenen sayılar aşağıda kronolojik sırayla korunmuştur. "
        "Motorda her zaman **en güncel görüş** varsayılan alınır, eski kayıt silinmez:",
        "",
    ])
    for r in evolved_rules:
        s_lines.append(f"### `{r['id']}` — {r['title']}")
        for evo in r["evolution"]:
            s_lines.append(f"- **`{evo['date']}`** (`{evo['video_id']}`): {evo['note']}")
        s_lines.append("")

    (OUT_DIR / "11-sadelestirme-ve-evrim-defteri.md").write_text("\n".join(s_lines), encoding="utf-8")
    print(f"Generated 12 playbook markdown files in {OUT_DIR} (simplified={simp_count}, exact={len(exact_rules)}, evolved={len(evolved_rules)}).")


if __name__ == "__main__":
    main()
