# 00 — Kapsam, Kişisel Parametreler ve Yol A Yatırım Çerçevesi

> **Model:** Yol A — *"Önce Bilgi & Kural, Sonra Gerçek Sisteme Göre Motor"*  
> **Kanıt Kaynağı:** `@LaçinArıkan` kanalının 481 videosu ([Master Playbook](playbook/00-master-playbook.md) ve [`rules/lacin-rules-v1.yaml`](../rules/lacin-rules-v1.yaml)).  
> **Not:** `[KULLANICI_DOLDURACAK]` ile işaretlenen alanlar senin kişisel finansal durumuna göre doldurulmalıdır; yanlarında Laçin Arıkan külliyatından doğrulanmış varsayılanlar (`config/demo.toml` içinde test için kullanılan değerler) yer alır.

---

## 1. Yatırımcı Profili ve Üç Temel Faktör (`R-01-01`)

| Parametre | Kişisel Değerin | Laçin Varsayılanı / Referansı | Kural |
| :--- | :--- | :--- | :--- |
| **Temel Yatırım Vadesi** | `[KULLANICI_DOLDURACAK]` | **5 yıl** (uzun vadeli vizyon **10+ yıl**) | `R-01-01` |
| **Yatırımcı Karakteri** | `[KULLANICI_DOLDURACAK]` | Sabırlı, uzun vadeli, kademeli, stressiz | `R-01-01`, `R-01-02` |
| **Kaldıraç / Kredili İşlem / Gün İçi Trade** | **Yasak (Sabit)** | Kesinlikle yasak (`allow_leverage = false`) | `R-01-03` |
| **Otomatik Aracı Kurum Emri** | **Yasak (Sabit)** | Her işlem **manuel onay + psikoloji kontrolü** ile yapılır | `ADR 0002`, `ADR 0004` |

---

## 2. Gelir, Bütçe, Borç ve Finansal Özgürlük Hedefi (`R-02-01..04`, `R-10-01`)

| Parametre | Kişisel Değerin | Laçin Varsayılanı / Demo Referansı | Kural |
| :--- | :--- | :--- | :--- |
| **Aylık Net Hane Geliri (USD veya TRY)** | `[KULLANICI_DOLDURACAK]` | Demo: `$3.000/ay` | `R-02-01` |
| **Aylık Yatırım Tasarruf Oranı** | `[KULLANICI_DOLDURACAK]` | En az **%15** (`0.15`) | `R-02-01` |
| **Aylık Zorunlu + Yaşam Gideri (USD)** | `[KULLANICI_DOLDURACAK]` | Demo: `$1.500/ay` (külliyat örneği: `$1.000–$2.000`) | `R-10-01` |
| **Finansal Özgürlük Çarpanı** | `[KULLANICI_DOLDURACAK]` | **300×** (%4 güvenli çekim; alternatif: 200× / 400×) | `R-10-01` |
| **Hedef Net Yatırım Varlığı (USD)** | `Aylık Gider × Çarpan` | Demo: `$450.000` (`$1.500 × 300`) | `R-10-01` |
| **Mevcut Tüketici Borcu / Kredi Kartı Borcu** | `[KULLANICI_DOLDURACAK]` | **0** (önce sıfırlanır; tek istisna ilk ev maks. 15 yıl sabit mortgage) | `R-02-03` |
| **Araba / Net Varlık Üst Oranı** | `[KULLANICI_DOLDURACAK]` | İdeal `< %1`, normal `%1–%5` (orta `%2,5`) | `R-02-04` |

---

## 3. İki Katmanlı Acil Durum Fonu ve Yedek Akçe (`R-03-01`, `R-03-02`, `R-02-02`)

| Parametre | Kişisel Değerin | Laçin Varsayılanı / Referansı | Kural |
| :--- | :--- | :--- | :--- |
| **Kısa Dönem Acil Durum Fonu (Anında Nakit, USD)** | `[KULLANICI_DOLDURACAK]` | **$2.500** (güncel 2026 referansı; aralık `$1.000–$3.000`) | `R-03-01` |
| **Normal Acil Durum Fonu (Aylık Gider Katı)** | `[KULLANICI_DOLDURACAK]` | **3–6 ay** (temkinli yatırımcıda daha uzun) | `R-03-01` |
| **1/3 Ana Kova Hedefi (Hisse+Fon+BES / Reel Varlık / Fırsat Fonu)** | `[KULLANICI_DOLDURACAK]` | **%33,33 / %33,33 / %33,34** (`±%8` uyarı bandı) | `R-02-02` |
| **Fırsat Fonu (Yedek Akçe) Alt / Hedef Oranı** | `[KULLANICI_DOLDURACAK]` | Alt sınır **%25**, hedef **%30**, üst referans **%33,33** | `R-03-02` |
| **Fırsat Fonu Tek Dilim Kullanım Oranı** | `[KULLANICI_DOLDURACAK]` | **%5** (tek kurşun yasak, kademeli giriş) | `R-03-02` |

---

## 4. Çoklu Varlık Evreni ve Motor Kuralları (`R-04` → `R-09`)

Bu sistem kısa vadeli BIST hisse sinyali üretmez; aşağıdaki **8 varlık sınıfını** tek bir USD bazlı reel defterde yönetir:

1. **BIST Hisseleri (`BistEquity`):**
   - **Değerleme (`R-04-01..03`):** `SEMBOL/USDTRY` ve yıllık **%3 USD enflasyonu** ile reel USD maliyet; her lot için tarih, miktar ve birim USD maliyet kaydı. 5 yıllık USD grafikte yükseliş–düşüş–yatay döngü filtresi + EMA/KAMA altı.
   - **Avcı-Toplayıcı Kademeli Alış (`R-05-01`):** Hedef USD bandı `±%2` içinde `1,00×` baz lot; üstünde `+%10` → `0,90×`, `+%20` → `0,75×`, `+%30+` → `0,00×` (alım durur); altında `-%20` → `1,25×`, `-%30` → `1,40×`, `-%50` → `1,60×`.
   - **Çeşitlendirme (`R-05-02`):** En az `[KULLANICI_DOLDURACAK]` (varsayılan `20`, Laçin `138`) hisse veya fon sepeti; tek hisse azami ağırlık `[KULLANICI_DOLDURACAK]` (varsayılan `%10`). Otomatik stop-loss kapalı (`R-05-03`).
   - **Kademeli Satış & Sıfır Maliyet (`R-06-01..03`):** `2,0×–3,0×+` reel USD hedefte 4 kademe **%10 / %15 / %20 / %25 (= %70)** çıkış, **%30** sıfır maliyetli hisse bırakma ve nakdin **Sepetten Sepete** en iskontolu varlığa aktarımı.
2. **Yatırım Fonları (`Fund` — `R-07-01`):**
   - `[KULLANICI_DOLDURACAK]` adet (Laçin: **9 farklı fon**, 2'si temettü) çeşitlendirilmiş sepet. Aylık düzenli bütçe (`[KULLANICI_DOLDURACAK]`, demo: `$450/ay`) o ay en çok düşen fonlara daha yüksek ağırlık (`%4–%35` bandında) verecek şekilde dağıtılır.
3. **BES (`Bes` — `R-07-02`):**
   - `[KULLANICI_DOLDURACAK]` adet hesap (Laçin: **3–4 ayrı hesap**), yıllık fon dağılım değişikliği limiti **maks. 2–3 kez**, güncel devlet katkısı **%20**, aylık katkı `[KULLANICI_DOLDURACAK]` (külliyat örneği: `$500–$600/ay`).
4. **Altın / Gümüş / Platin (`Gold`, `Silver`, `Platinum` — `R-08-01..03`):**
   - `XAU/XAG` parite alarmları: `≥ 90` izleme, `≥ 100` altından gümüşe geçiş; `≤ 60` sağlamcı ve `≤ 50` agresif gümüşten altına dönüş.
   - `XPT/XAU` parite alarmları (yapılandırılabilir normalleştirme): `≤ 0,45` toplama, `≥ 0,75` kademeli çıkış (`[KULLANICI_DOLDURACAK]`).
5. **Eurobond (`Eurobond` — `R-09-01`):**
   - Kupon gelirlerinin en az **%50'si** yeniden yatırıma ayrılır; yıllık gelir vergisi beyan sınırı takip edilir.
6. **Toprak / Gayrimenkul (`RealEstate` — `R-09-02`):**
   - 5 yıl elde tutma sonrası sıfır değer artış vergisi takibi (manuel değerleme kaydıyla Net Varlığa dahil edilir).
7. **Nakit / Fırsat Fonu (`Cash` — `R-03-02`):**
   - Günlük nakit, Acil Durum Fonu ve Fırsat Fonu ayrı hesap/etiketlerle takip edilir.
8. **Kripto (Opsiyonel — `R-09-02`):**
   - Portföy payı üst sınırı `[KULLANICI_DOLDURACAK]` (varsayılan `%0–%5`), yalnızca kademeli giriş ve sıfır maliyet disiplini.

---

## 5. Kapsam Dışı (Bilinçli Olarak Yapılmayacaklar)

- Otomatik aracı kurum emir iletimi / robotik trading.
- Gün içi (intraday / tick / saniyelik) al-sat sinyali veya otomatik stop-loss emri.
- LLM tarafından al/sat kararı veya lot boyutu üretilmesi (LLM yalnızca kanıtlı arama ve metin→yapı çıkarımı yapar; bkz. `ADR 0002`).
- Sosyal medya/tüyo taramasıyla hisse önerisi üretme.
