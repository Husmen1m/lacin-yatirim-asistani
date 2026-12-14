# Sütun 04 — Dolar Bazlı Değerleme, %3 USD Enflasyonu ve Sade Teknik Analiz

> **Kapsam:** 481 video (86,80 saat, `2025-12-25` → `2026-12-01`) | **Doğrudan Eşleşen Kural Sayısı:** 3 | **Kanıt Kaynağı:** [`rules/lacin-rules-v1.yaml`](../../rules/lacin-rules-v1.yaml)

## Özet ve İlke Çerçevesi

TL nominal grafikler yüksek enflasyon nedeniyle yanıltıcıdır; tüm varlıklar **`SEMBOL/USDTRY`** ile dolar bazlı ve **yıllık %3 USD enflasyonu** düzeltmesiyle (72 kuralı: 24 yılda 2×) reel olarak ölçülür. Her alış lotu için **3 zorunlu veri** (tarih, miktar, birim USD maliyet) kaydedilir, 4. kolon çıkış hedefi için boş bırakılır. 5 yıllık USD grafikte **ciddi yükseliş → ciddi düşüş → yatay/testere** üçlüsü ve EMA (25/50/100/200) + KAMA altında kalış aranır.

## Kanıtlı Kurallar

### `R-04-01` — Dolar Bazlı Değerleme ve Yıllık %3 USD Enflasyonu ile Reel Maliyet
- **Kategori / Uygulama Tipi:** `valuation` / `sizing_model` | **Durum:** `active`
- **Özet:** Tüm varlıklar TL nominal fiyatla değil USD bazlı (`SEMBOl/USDTRY`) takip edilir. 100 yıllık tarihsel ortalama %2,5–%3 olan ABD doları enflasyonu için yıllık %3 bileşik düzeltme uygulanarak reel USD maliyet hesaplanır.
- **Parametreler:** `annual_usd_inflation_rate=0.03`, `historical_usd_inflation_min=0.025`, `historical_usd_inflation_max=0.03`, `rule_of_72_doubling_years_at_3pct=24`
- **İstisnalar ve Bağlam:**
  - Dolar enflasyonu yıldan yıla değişebilir; kullanıcı yapılandırmadan oranı güncelleyebilir.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta '100 yıllık ortalamaya bakarsanız doların enflasyonu %2,5'la 3 arasında. Biz 3 diye alırsak' ifadesi yer alır. Laçin'in kendi seçtiği muhafazakâr üst sınır olan yıllık %3 (0.03) bileşik oran varsayılan kabul edilmiş, aralık (0.025–0.03) not edilmiştir.
- **Birebir Transkript Kanıtları:**
  - `2026-01-19` | `Ebw2oavc8OU` | `[05:13]` | *Hisselere Dolar Bazlı Nasıl Bakılır? (Ücretsiz Eğitim)*  
    > "100 yıllık ortalamaya bakarsanız doların enflasyonu %2,5'la 3 arasında. Biz 3 diye alırsak, bu şu anlama geliyor: Yaklaşık 24 yılda yani 72 kuralı diye bir şey vardır."
  - `2026-05-24` | `_XFcXUXCIIU` | `[02:16]` | *YILLIK BİLEŞİK GETİRİ ORANI NEDİR (CAGR)? MUTLAKA İZLEMELİ ÖĞRENMELİSİN...*  
    > "Bunun zaten %3'ü yaklaşık ama yıldan yıla değişir, enflasyonun payı. Yani bir de doların enflasyonu var"

### `R-04-02` — Üç Zorunlu Defter Kaydı (Tarih, Miktar, Birim USD Maliyet) ve Boş 4. Kolon
- **Kategori / Uygulama Tipi:** `valuation` / `hard_guard` | **Durum:** `active`
- **Özet:** Her alış lotu için üç zorunlu alan kaydedilir: işlem tarihi, adet/miktar ve birim USD maliyet. Dördüncü kolon hedef çarpan/çıkış planı için boş bırakılır ve zamanla güncellenir.
- **Parametreler:** `required_lot_fields=['trade_date', 'quantity', 'unit_cost_usd']`, `fourth_column_purpose=target_exit_plan`
- **Sadeleştirme / Normalleştirme Notu:** Yok — kaynakta birebir böyle (3 zorunlu kayıt + hedef için boş 4. kolon).
- **Birebir Transkript Kanıtları:**
  - `2026-10-18` | `HLBz7yvXDhA` | `[02:20]` | *DOLAR CİNSİNDEN MALİYET HESABI (102)... HER YATIRIMCI İZLEMELİ...*  
    > "Üç şey yazacaksın. Tarih, miktar, hisse başı USD maliyet. Dolar maliyetimiz hisse başı ne kadar? Şunu boş bırak."
  - `2026-02-01` | `1TKyNXq8KP8` | `[07:29]` | *Borsa stratejileri nelerdir? Ne gibi hatalar yapılıyor?*  
    > "Arkadaşlar, ben dolar bazlı, tarih ve miktarını yazarak, maliyetinizi hesaplayarak, interval'ler, aralıklar belirlemenizi"

### `R-04-03` — 5 Yıllık USD Grafik, 3 Aşamalı Döngü Filtresi ve Sade KAMA/EMA Okuması
- **Kategori / Uygulama Tipi:** `valuation` / `checklist` | **Durum:** `active`
- **Özet:** Hisse radara alınırken 5 yıllık (ve All/1Y) dolar bazlı grafikte üç aşama aranır: (1) ciddi yükseliş, (2) ciddi düşüş, (3) yatay/testere piyasasına bağlama. Sade ekranda EMA (25/50/100/200) ve KAMA altında kalınan dönemler toplama fırsatıdır; tek başına F/K veya Golden Cross'a güvenilmez.
- **Parametreler:** `chart_horizons=['1Y', '5Y', 'ALL']`, `primary_chart_years=5`, `ema_periods=[25, 50, 100, 200]`, `uses_kama=True`, `daily_study_stock_count_min=3`, `daily_study_stock_count_max=5`
- **İstisnalar ve Bağlam:**
  - İndikatörler (EMA, KAMA, Golden/Death Cross) kesin al-sat sinyali değildir; yüksek hacimli/büyük döngü bağlamıyla birlikte yorumlanır.
- **Sadeleştirme / Normalleştirme Notu:** Yok — kaynakta birebir böyle (EMA 25/50/100/200 + KAMA + 5Y grafikte yükseliş-düşüş-yatay 3 aşama).
- **Birebir Transkript Kanıtları:**
  - `2026-01-19` | `Ebw2oavc8OU` | `[03:02]` | *Hisselere Dolar Bazlı Nasıl Bakılır? (Ücretsiz Eğitim)*  
    > "EMA dediğimiz exponential moving average yani hareketli ortalamanın 25 günlük, bakın ben onu sarı diye formülize etmişim. 50 günlük. Bunlar şimdi kafanızı karıştırmasın. Adım adım bunları konuşacağız. 100 günlük, 200 günlük. Bu tamamen kendinizin belirleyeceği bir şey. Altta da Kaufman Moving Average Adaptive var. Kama var."
  - `2026-08-26` | `l8LJVUHzUYc` | `[10:13]` | *NE GÜZEL FIRSAT-DÜŞÜNEN ANLAYANA-ÜCRETSİZ TEKNİK ANALİZ EĞİTİMİ*  
    > "Bir de Kaufman, KAMA siyah olan var. Bunların hepsinin altında olduğu zamanlar gerçekten alım toplama zamanları."
  - `2026-07-22` | `W7GNR0gxfgE` | `[00:43]` | *BEN BURALARDAN ALMAM-ÜCRETSİZ TEKNİK ANALİZ EĞİTİM*  
    > "Son 5 yıl içinde çok ciddi bir çıkış yapmış olması. Abiciğim, son 5 yıllık grafikte çok ciddi bir çıkışı yapmış mı? Yapmış. İkinci kriterim çok ciddi bir inişi yapmış olması? Evet. Sonra yataya bağlamış olması."

## Karar Öncesi Psikoloji ve Disiplin Kontrol Soruları

1. Bu varlığın 5 yıllık dolar bazlı (`SEMBOL/USDTRY`) grafiğinde yükseliş–düşüş–yatay döngüsünü gördüm mü?
2. Nominal TL kârı yerine yıllık %3 USD enflasyonu düşülmüş reel USD maliyetime baktım mı?
3. Tarih, miktar ve birim USD maliyet kaydını deftere işliyor muyum?

## Bu Sütundaki En Yüksek İlgili Ana Videolar (Top 10)

| Tarih | Video ID | Süre | Ekran Notu | Başlık |
| :--- | :--- | ---: | ---: | :--- |
| `2026-01-19` | `Ebw2oavc8OU` | 916s | 16 | Hisselere Dolar Bazlı Nasıl Bakılır? (Ücretsiz Eğitim) |
| `2026-03-13` | `iKQx0wtopas` | 994s | 5 | Endeks mühendisliği var mı, endekse dolar bazlı nasıl bakılır (Ücretsiz Eğitim) |
| `2026-09-04` | `oNJdIO6qJhs` | 782s | 3 | DEMİŞ MİYDİM ACABA-BEN DEMİŞTİM-ÜCRETSİZ TEKNİK ANALİZ EĞİTİMİ |
| `2026-06-05` | `bmY9k_T9KWo` | 974s | 3 | TEKNİK ANALİZ ÜCRETSİZ EĞİTİM... İKİNCİ ADIM... |
| `2026-08-19` | `TdedbSE9gt0` | 796s | 3 | PARAMIZI DOLAR BAZLI İKİYE KATLAYALIM-ÜCRETSİZ TEKNİK ANALİZ EĞİTİMİ |
| `2026-06-02` | `UDQbGIv9z3c` | 874s | 3 | TEKNİK ANALİZ ÜCRETSİZ EĞİTİM... İLK ADIMLAR... |
| `2026-09-10` | `DoLbDTKCfKg` | 848s | 3 | BURA(LAR)DAN KADEMELİ SATIŞI DÜŞÜNÜRÜM-ÜCRETSİZ TEKNİK ANALİZ EĞİTİMİ |
| `2026-09-19` | `dckPsRKvd6Q` | 877s | 3 | TÜM SORULARIN CEVABI BURADA-TAM BENLİK TABLO-ÜCRETSİZ TEKNİK ANALİZ EĞİTİMİ |
| `2026-08-29` | `SIWbN8eLElY` | 691s | 3 | HAYATTA TESADÜF YOKTUR-ÜCRETSİZ TEKNİK ANALİZ EĞİTİMİ |
| `2026-07-22` | `W7GNR0gxfgE` | 769s | 3 | BEN BURALARDAN ALMAM-ÜCRETSİZ TEKNİK ANALİZ EĞİTİM |
