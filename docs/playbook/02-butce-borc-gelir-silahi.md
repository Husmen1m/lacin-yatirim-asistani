# Sütun 02 — Bütçe, Borç Disiplini ve Gelir Silahı

> **Kapsam:** 481 video (86,80 saat, `2025-12-25` → `2026-12-01`) | **Doğrudan Eşleşen Kural Sayısı:** 4 | **Kanıt Kaynağı:** [`rules/lacin-rules-v1.yaml`](../../rules/lacin-rules-v1.yaml)

## Özet ve İlke Çerçevesi

Yatırım yapabilmek için önce sürdürülebilir nakit akışı (**Gelir Silahı**) inşa edilir. Tüketici borçları sıfırlanır (tek istisna oturulacak ilk ev için maks. 15 yıl sabit mortgage), kredi kartının ortalama %12–%18 fazla harcatan bir 'borç kartı' olduğu kabul edilir ve araba gibi değer kaybeden tüketim malları net varlığın çok küçük bir oranında (%1 altı ideal, %1–%5 normal) tutulur. Net gelirin en az **%15'i** yatırıma ayrılır ve yatırımlık sermaye yaklaşık **1/3** kuralıyla dağıtılır.

## Kanıtlı Kurallar

### `R-02-01` — Gelir Silahı: Net Gelirin En Az %15'ini Yatırıma Ayırma
- **Kategori / Uygulama Tipi:** `budget` / `rule_trigger` | **Durum:** `active`
- **Özet:** Borçlar kapatıldıktan sonra net gelirin (evli ise toplam net hane halkı gelirinin) en az %15'i düzenli olarak yatırıma ayrılmalıdır.
- **Parametreler:** `min_savings_rate_of_net_income=0.15`, `requires_consumer_debt_free_first=True`
- **İstisnalar ve Bağlam:**
  - Başlangıçta %50 gibi sürdürülemez oranlar yerine %15 ile alışkanlık kazanmak esastır; gelir arttıkça hayat standardı sabit tutularak oran artırılabilir.
- **Sadeleştirme / Normalleştirme Notu:** Yok — kaynakta net gelirin en az %15'i birebir belirtilir.
- **Birebir Transkript Kanıtları:**
  - `2026-01-15` | `Ug8RlpvCLqU` | `[07:16]` | *GELİR SİLAHI NEDİR?*  
    > "Gelirimizin geri kalan mümkünse %15'lik kısmını eğer %15'i düzenli ayırabiliyorsanız, düzenli bir portföy stratejiniz varsa ve finansal okuryazarlık için gerekli bilgilere sahipseniz"
  - `2026-10-24` | `U00JQnuCYg4` | `[04:24]` | *FARKLI YAŞ GRUPLARI İÇİN YATIRIM...*  
    > "Eğer karı koca çalışıyorsanız, o zaman net gelirinizi net hane halkı geliri, toplam yani eve gelen toplam net gelir olarak hesaplayın. Net %15 ile başlamayı hedefleyin."

### `R-02-02` — 1/3 (Üçe Bölme) Ana Varlık Dağılım Kuralı
- **Kategori / Uygulama Tipi:** `budget` / `rule_trigger` | **Durum:** `active`
- **Özet:** Zorunlu harcamalar ve acil durum fonu ayrıldıktan sonra yatırımlık sermaye yaklaşık üç ana kovaya bölünür: 1/3 Hisse & Fonlar (BES dahil), 1/3 Toprak / Altın gibi uzun vadeli reel varlıklar, 1/3 Fırsat Fonu (Yedek Akçe).
- **Parametreler:** `target_equity_and_funds_ratio=0.3333`, `target_real_assets_ratio=0.3333`, `target_opportunity_cash_ratio=0.3334`, `rebalance_tolerance_band=0.08`
- **İstisnalar ve Bağlam:**
  - Kişinin kendi işi varsa ilk 1/3 kova kendi işine de yönlendirilebilir.
  - Üçte bir kesin matematiksel zorunluluk değil başlangıç/denge kuralı (rule of thumb) olarak tanımlanır.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta 'üçte biri hisse/fon (BES dahil), üçte biri toprak/altın, üçte biri fırsat fonu' şeklinde yaklaşık 1/3 dağılım verilir; sapma uyarı toleransı kaynakta sayısal verilmediğinden motorda yapılandırılabilir +/-%8 (0.08) uyarı bandı mühendislik normalleştirmesi olarak eklenmiştir.
- **Birebir Transkript Kanıtları:**
  - `2026-01-27` | `5Y0LPzyd9d8` | `[04:20]` | *NAKİTTE KALMAK İYİ MİDİR, KÖTÜ MÜDÜR?*  
    > "Yani üçte biri hisse denebilir. Üçte biri fırsatlar için ayırmak. Yani benim uzun yıllar hiç yapmadığım bütün o fırsatları kaçırdığım ve momentum etkisini kaçırdığım şeyden bahsediyorum. Üçte biri de toprak ve veya altın gibi gerçekten orta uzun vadede yani hakkını verecek şeyler için."
  - `2026-04-17` | `iFptMjsw_-g` | `[10:50]` | *BİRLİKTE BÜTÇE YAPALIM... ÜCRETSİZ BÜTÇE EĞİTİMİ... ADIM ADIM YATIRIM...*  
    > "Üçte birinin hisse ve fonlarda BES de bunun içerisinde, üçte birinin artık miktar birikti ya bir fırsat toprak belki aldık. Üçte birinin de fırsat fonunda olması gerekiyor."

### `R-02-03` — Borç Politikası, İlk Ev Mortgage İstisnası ve Kredi Kartı Disiplini
- **Kategori / Uygulama Tipi:** `budget` / `advisory` | **Durum:** `active`
- **Özet:** Borç köleliktir ve kredi kartı ortalama %12–%18 fazla harcatan bir borç kartıdır. Tek istisna, evi olmayan kişinin oturacağı ilk ev için maksimum 15 yıl sabit oranlı mortgage kredisidir.
- **Parametreler:** `credit_card_overspend_min=0.12`, `credit_card_overspend_max=0.18`, `first_home_mortgage_max_years=15`, `allow_investment_debt=False`
- **İstisnalar ve Bağlam:**
  - Geçim şartları çok zor olup kredi kartını yalnızca zorunlu harcama için kullananlar kapsam dışı bırakılır.
  - Oturulacak ilk ev kredisi tek istisnadır; gelir arttıkça 15 yıldan önce kapatılması tavsiye edilir.
- **Sadeleştirme / Normalleştirme Notu:** Yok — kaynakta birebir böyle (kredi kartı %12–%18 fazla harcama, tek istisna ilk oturulacak ev için maks. 15 yıl sabit mortgage).
- **Birebir Transkript Kanıtları:**
  - `2026-01-26` | `wfs65yHYvbo` | `[01:12]` | *KREDİ KARTI İYİ MİDİR KÖTÜ MÜDÜR?*  
    > "Fakat birçok insan için Amerika'daki çalışmaları ben size söylüyorum. Ortalama %12 ile 18 arasında artıyor eğer kredi kartı kullanırsanız tüketim eğiliminiz."
  - `2026-05-20` | `cj3fodXImyw` | `[05:20]` | *CİHAT DEDECİLERİ UYARIYORUM 😂... BORÇLAR NASIL ÖDENİR...*  
    > "Benim bunda istisnai bir durumum var. O da ev sahibi değilsen, ev sahibi değilsen, ilk ev için işte mortgage'a gireceksin. Abiciğim, bunu en kısa zamanda maksimum 15 yılda sabit orandan anlaşmanın da mutlaka öyle yapmanı tavsiye ederim."
  - `2026-10-22` | `BK73hTNg0gs` | `[07:13]` | *KİYOSAKİ ABİ'NİN DEDİKLERİ... Bize ne anlatıyor?*  
    > "Abiciğim, borç köleliktir diye bir bakış açısı var. Ben borcun gerçekten kölelik olduğunu düşünüyorum."

### `R-02-04` — Tüketim Malı (Araba) Sınırı ve Net Varlık Oranı
- **Kategori / Uygulama Tipi:** `budget` / `advisory` | **Durum:** `active`
- **Özet:** Araba yatırım değil değer kaybeden tüketim malıdır; sıfır araba yerine temiz ikinci el tercih edilir. Araba değerinin toplam net varlığa oranı ideal olarak %1'in altında, normal aralıkta %1–%5 (ortalama %2,5) olmalıdır.
- **Parametreler:** `car_to_net_worth_ideal_max=0.01`, `car_to_net_worth_normal_mid=0.025`, `car_to_net_worth_upper_bound=0.05`
- **İstisnalar ve Bağlam:**
  - Bireyin iş/aile gereksinimine göre harcama bandı esneyebilir ancak sıfır araçta ilk değer kaybından ve krediyle araç alımından kaçınılır.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta hem dönemsel TL örnekleri (2025 sonu–2026 başı maks. 2M–3M TL) hem de zamandan bağımsız net varlık oranı (%1 altı süper, %1–%5 arası normal, ortalama %2,5) verilir. Enflasyondan etkilenmemesi için kural parametrelerinde net varlık oranı esas alınmıştır.
- **Birebir Transkript Kanıtları:**
  - `2026-05-13` | `z0vf-0xuxeQ` | `[05:13]` | *ÇOK LÜKS YAŞIYORUZ... KENDİMİZE GELELİM 😉🫢🫣*  
    > "Eğer net varlığınızın %1'inin altında bir arabaya biniyorsanız, kendinizi böyle aynalarda öpüp koklayın. O kadar süper bir adamsın sen, benim gözümde. Süper ötesi bir adamsın. 1-2,5 arası, böyle 2,5 gibi normal denenebilecek."
  - `2026-11-06` | `Sx7uAn9IC1E` | `[07:54]` | *STOP LOSS YANİ ZARAR KES NEDİR?*  
    > "Araba yatırım malı değildir. Arabada stop loss diye bir şey yoktur. Araba tüketim malıdır."

## Karar Öncesi Psikoloji ve Disiplin Kontrol Soruları

1. Yatırıma ayırdığım bu tutar net gelirin en az %15 hedefiyle ve aylık bütçemle uyumlu mu?
2. Tüketici borcu veya kredi kartı borcu taşırken riskli varlığa giriş yapmıyor muyum?
3. Portföy dağılımım 1/3 (Hisse+Fon+BES / Toprak+Altın / Fırsat Fonu) dengesinden aşırı saptı mı?

## Bu Sütundaki En Yüksek İlgili Ana Videolar (Top 10)

| Tarih | Video ID | Süre | Ekran Notu | Başlık |
| :--- | :--- | ---: | ---: | :--- |
| `2026-01-26` | `wfs65yHYvbo` | 650s | 0 | KREDİ KARTI İYİ MİDİR KÖTÜ MÜDÜR? |
| `2026-04-17` | `iFptMjsw_-g` | 864s | 1 | BİRLİKTE BÜTÇE YAPALIM... ÜCRETSİZ BÜTÇE EĞİTİMİ... ADIM ADIM YATIRIM... |
| `2026-01-15` | `Ug8RlpvCLqU` | 737s | 0 | GELİR SİLAHI NEDİR? |
| `2026-03-09` | `GxTfvK0mhBU` | 895s | 0 | DAVE RAMSEY HAKKINDAKİ GÖRÜŞLERİM NELER? HER YATIRIMCI BU ADAMI İNCELEMELİ... |
| `2026-05-20` | `cj3fodXImyw` | 726s | 0 | CİHAT DEDECİLERİ UYARIYORUM 😂... BORÇLAR NASIL ÖDENİR... |
| `2026-04-05` | `AP0TyqsccVc` | 674s | 0 | CİHAT DEDE DAVE RAMSEY'E KARŞI 😃 |
| `2026-01-25` | `ARrb6VA4_AE` | 670s | 0 | BORÇ İYİ MİDİR, KÖTÜ MÜDÜR? |
| `2026-04-16` | `QzSQ2oU5yc0` | 820s | 0 | HAYDİ BÜTÇE YAPALIM... FİNANSAL ÖZGÜRLÜK İÇİN ADIM ADIM YATIRIM... |
| `2026-01-16` | `Su7AybZtdVQ` | 705s | 0 | HATALARDAN DERS ALMAK MI ALAMAMAK MI? BÜTÜN MESELE BU... |
| `2025-12-28` | `U2P2gVCy-Qk` | 797s | 0 | ADIM ADIM YATIRIM NASIL YAPILIR? |
