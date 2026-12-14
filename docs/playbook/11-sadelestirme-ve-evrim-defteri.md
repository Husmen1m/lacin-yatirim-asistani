# Sadeleştirme, Mühendislik Normalleştirmesi ve Kronolojik Evrim Defteri

> **Amaç:** Sıfır gizli sadeleştirme ilkesi gereği, `rules/lacin-rules-v1.yaml` içindeki **tüm 26 kuralın** orijinal kaynak ifadeleriyle motor parametreleri arasındaki her türlü normalleştirme, varsayılan seçimi, dışarıda bırakılan istisna ve `2025-12-25` → `2026-12-01` tarih aralığındaki görüş evrimleri burada eksiksiz raporlanır.

## 1. Sadeleştirme / Normalleştirme Yapılan Kurallar (Detaylı Döküm)

### `R-01-01` — Üç Temel Faktör: Vade, Portföy Stratejisi ve Yatırımcı Karakteri
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta uzun vade genel toplum için en az 5 yıl, Laçin'in kendi strateji/grafik odağı için 5 yıl (bazen 5 yıldan biraz kısa olsa da 5 yıla yuvarlanarak) ve kişisel uzun vadeli vizyon/BES için en az 10 yıl olarak geçer. Varsayılan karar ufku 5 yıl, uzun vadeli vizyon 10 yıl şeklinde iki ayrı parametre olarak korunmuştur.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `core_factors=['vade', 'portfoy_stratejisi', 'yatirimci_karakteri']`, `default_horizon_years=5`, `personal_vision_min_years=10`
- **Korunan İstisnalar:**
  - Bazı yatırımcılar için 6 ay, 1 yıl veya 3 yıllık vade tercih edilebilir; grafik zaman aralığı buna göre seçilir.

### `R-01-02` — Psikolojinin Baskınlığı (%90–%95+) ve Esnek Psikoloji
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta duygusal karar oranı bir videoda 'en az %90', bir diğerinde '%95'lerin üzerinde', başka bir videoda 'neredeyse tamamı psikoloji' olarak ifade edilir. Tek sayıya indirgenmeyip alt sınır 0.90 ve üst referans 0.95 birlikte saklanmıştır.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `emotional_decision_ratio_min=0.90`, `emotional_decision_ratio_high=0.95`, `day_trade_loser_ratio=0.97`
- **Korunan İstisnalar:**
  - Duygusal etki tamamen sıfırlanamaz; hedef rasyonellik iddiası değil, kumarbaz psikolojisine girmeyi önleyen sistem kurmaktır.

### `R-02-02` — 1/3 (Üçe Bölme) Ana Varlık Dağılım Kuralı
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta 'üçte biri hisse/fon (BES dahil), üçte biri toprak/altın, üçte biri fırsat fonu' şeklinde yaklaşık 1/3 dağılım verilir; sapma uyarı toleransı kaynakta sayısal verilmediğinden motorda yapılandırılabilir +/-%8 (0.08) uyarı bandı mühendislik normalleştirmesi olarak eklenmiştir.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `target_equity_and_funds_ratio=0.3333`, `target_real_assets_ratio=0.3333`, `target_opportunity_cash_ratio=0.3334`, `rebalance_tolerance_band=0.08`
- **Korunan İstisnalar:**
  - Kişinin kendi işi varsa ilk 1/3 kova kendi işine de yönlendirilebilir.
  - Üçte bir kesin matematiksel zorunluluk değil başlangıç/denge kuralı (rule of thumb) olarak tanımlanır.

### `R-02-04` — Tüketim Malı (Araba) Sınırı ve Net Varlık Oranı
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta hem dönemsel TL örnekleri (2025 sonu–2026 başı maks. 2M–3M TL) hem de zamandan bağımsız net varlık oranı (%1 altı süper, %1–%5 arası normal, ortalama %2,5) verilir. Enflasyondan etkilenmemesi için kural parametrelerinde net varlık oranı esas alınmıştır.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `car_to_net_worth_ideal_max=0.01`, `car_to_net_worth_normal_mid=0.025`, `car_to_net_worth_upper_bound=0.05`
- **Korunan İstisnalar:**
  - Bireyin iş/aile gereksinimine göre harcama bandı esneyebilir ancak sıfır araçta ilk değer kaybından ve krediyle araç alımından kaçınılır.

### `R-03-01` — İki Katmanlı Acil Durum Fonu (Kısa Dönem $2.500 + 3–6 Aylık Gider)
- **Sadeleştirme / Normalleştirme Notu:** Ocak 2026'da $1.000–$1.500 olarak anılan kısa dönem acil durum fonu Temmuz–Kasım 2026 videolarında güncel Türkiye koşulları için $2.500 olarak revize edilmiştir ($1.000–$3.000 aralığı korunur). En güncel varsayılan olarak $2.500 seçilmiş, eski değerler evrim bölümünde saklanmıştır.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `short_term_emergency_usd_default=2500`, `short_term_emergency_usd_min=1000`, `short_term_emergency_usd_max=3000`, `normal_emergency_months_min=3`, `normal_emergency_months_max=6`, `max_liquidity_days=1`
- **Korunan İstisnalar:**
  - Çok temkinli ('pimpirikli') yatırımcılar 3–6 ay yerine daha uzun süreli acil fon tutabilir.
  - Fonlardaki T+1/T+2 valör gecikmesi acil durum için geç kalabileceğinden kısa dönem acil fon anında erişilebilir nakit/döviz/fiziki altın olmalıdır.

### `R-03-02` — Yedek Akçe / Fırsat Fonu Disiplini (%25–%33) ve Kademeli Kullanım
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta fırsat fonu 1/3 kuralında ~%33,33, sohbet yayınında 'mesela %25-30 gibi' ifade edilir. Tek sayı yerine alt sınır 0.25, hedef 0.30, üst referans 0.3333 olarak tanımlanmış; kademeli giriş dilimi örneği (%5) korunmuştur.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `opportunity_fund_ratio_min=0.25`, `opportunity_fund_ratio_target=0.30`, `opportunity_fund_ratio_upper=0.3333`, `single_tranche_deploy_example=0.05`
- **Korunan İstisnalar:**
  - Büyük çöküşler sırasında fırsat fonu geçici olarak alt bandın altına inebilir; yeni nakit akışı ve kademeli satış gelirleriyle tekrar doldurulur.

### `R-04-01` — Dolar Bazlı Değerleme ve Yıllık %3 USD Enflasyonu ile Reel Maliyet
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta '100 yıllık ortalamaya bakarsanız doların enflasyonu %2,5'la 3 arasında. Biz 3 diye alırsak' ifadesi yer alır. Laçin'in kendi seçtiği muhafazakâr üst sınır olan yıllık %3 (0.03) bileşik oran varsayılan kabul edilmiş, aralık (0.025–0.03) not edilmiştir.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `annual_usd_inflation_rate=0.03`, `historical_usd_inflation_min=0.025`, `historical_usd_inflation_max=0.03`, `rule_of_72_doubling_years_at_3pct=24`
- **Korunan İstisnalar:**
  - Dolar enflasyonu yıldan yıla değişebilir; kullanıcı yapılandırmadan oranı güncelleyebilir.

### `R-05-01` — Avcı-Toplayıcı Kademeli Alış: Hedef USD Bandın Altında Artan, Üstünde Azalan Lot
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta ($1.00 baz ve 100 adet örneğiyle) $1.00–$1.02 aynı seviye, $1.10'da 90 adet (%90), $0.80'de 125–130 adet (%125–%130), $0.70–$0.50'de 150–160 adet (%150–%160) örnekleri verilir; ancak +20% üstü ve tam kesme (hard stop) katsayıları kapalı formül değildir. Deterministik motor için bu örneklerle uyumlu parçalı merdiven katsayıları (0.90 / 0.75 / 0.00 ve 1.25 / 1.40 / 1.60) yapılandırılabilir varsayılan olarak tanımlanmıştır.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `deadband_tolerance_pct=0.02`, `upper_band_step_1_pct=0.10`, `upper_band_step_1_lot_mult=0.90`, `upper_band_step_2_pct=0.20`, `upper_band_step_2_lot_mult=0.75`, `upper_band_hard_stop_pct=0.30`, `lower_band_step_1_pct=-0.20`, `lower_band_step_1_lot_mult=1.25`, `lower_band_step_2_pct=-0.30`, `lower_band_step_2_lot_mult=1.40`, `lower_band_step_3_pct=-0.50`, `lower_band_step_3_lot_mult=1.60`
- **Korunan İstisnalar:**
  - Hisse bazında dinamik farklılık gösterebilir; ±%2'lik mikro oynamalar için kademe değiştirilmez.
  - Büyük montanlı (örn. $150.000) tek seferlik alım tahtacı/algoritmalarca izleneceği için yasaktır; tane tane toplanır.

### `R-05-02` — Geniş ve Katmanlı Çeşitlendirme (Tek Hisse / Tek Sektör Yasağı)
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta Laçin kendi portföyünde 138 hisse ('100'ün üzerinde hisse') bulunduğunu, standart örneklerde ise 20–30 hisseden bahsedildiğini söyler; tek hisse üst ağırlık limiti sayısal verilmediğinden motorda yapılandırılabilir %10 (0.10) yoğunlaşma uyarısı mühendislik normalleştirmesi olarak eklenmiştir.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `recommended_min_equities_for_direct_portfolio=20`, `lacin_personal_equity_count=138`, `require_multi_sector=True`, `equal_weight_required=False`, `single_equity_max_weight_default=0.10`
- **Korunan İstisnalar:**
  - 100+ hisseyi takip edecek zaman/tecrübesi olmayan yatırımcılar doğrudan 100 hisse almak yerine fon sepeti kullanmalıdır.

### `R-06-01` — 4 Kademeli Satış (%10 / %15 / %20 / %25 = %70 Çıkış, %30 Kalan)
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta %10/%15/%20/%25 = %70 çıkış ve %30 bırakma birebir verilir. İlk kademenin başlama çarpanı videolarda hisseye göre 2x, 3x veya 4x hedeflerine yakın seviyeler olarak değiştiğinden motorda alt tetik 2.0x reel USD, klasik hedef 3.0x reel USD (ve hisse bazlı özelleştirilebilir kademe fiyatları) olarak parametrelendirilmiştir.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `tranche_ratios_of_initial_qty=['0.10', '0.15', '0.20', '0.25']`, `total_sold_ratio=0.70`, `retained_zero_cost_ratio=0.30`, `min_real_usd_multiple_trigger=2.0`, `classic_real_usd_multiple_target=3.0`
- **Korunan İstisnalar:**
  - Yatırımcı kendi stratejisine göre 3x seviyesinde tek seferde 1/3 satarak ana parasını çıkarabilir ya da hedef sonunda %100 çıkış yapabilir.
  - Kademe aralıkları $3.01 gibi çok dar değil, hissenin dinamiğine uygun anlamlı basamaklar ($3.00, $3.25 vb.) olmalıdır.

### `R-06-02` — Sıfır Maliyet Eşiği (Reel USD Anapara Geri Kazanımı)
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta nominal 3x örneğinde 1/3 satışla anaparanın çıkarılması basit pedagojik örnek olarak anlatılır; aynı zamanda diğer videolarda yıllık %3 dolar enflasyonu vurgulanır. Motor, kullanıcıyı yanıltmamak için hem nominal hem %3 USD enflasyon düzeltmeli reel sıfır maliyet eşiğini birlikte hesaplar ve esas eşik olarak reel USD maliyeti kullanır.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `zero_cost_uses_inflation_adjusted_usd=True`, `quick_zero_cost_sell_fraction_at_3x=0.3333`

### `R-06-03` — Sepetten Sepete Transfer (Olmuş Meyveden Olmamış Tohuma Aktarım)
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta 'olmuş meyveleri alıp olmamış meyvelerin üstüne aktarmak / sepetten sepete transfer' ilkesi nitel olarak verilir. Motorda aday hedef seçimi, izleme listesindeki en yüksek hedef-USD iskontosuna sahip varlıkların sıralanması şeklinde deterministik hale getirilmiştir.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `prevent_consumption_leakage=True`, `rank_targets_by_discount_to_target_usd=True`
- **Korunan İstisnalar:**
  - Finansal özgürlük aşamasına (300x) ulaşıldıktan sonra %4 çekim kuralı dahilinde yaşam giderleri karşılanabilir.

### `R-07-01` — 9 Fonluk Çeşitlendirilmiş Sepet ve Aylık Tersine-Düşüş Ağırlıklandırması
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta '5 fonunuz var her ay 20-20-20 olmak zorunda değil, o ay düşmüşse 30'a 40'a çıkarıp öbür çıkandan daha az alma' ilkesi verilir ancak kapalı matematiksel formül verilmez. Motorda her fonun ağırlığı baz eşit paydan başlayıp aylık getiri farkıyla ters orantılı ölçeklenen, [min_weight, max_weight] bandında kırpılıp toplamı 1.0'a normalize edilen deterministik dağıtıcı tanımlanmıştır.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `default_fund_count=9`, `min_fund_count=3`, `dividend_fund_subcount_example=2`, `inverse_monthly_return_weighting=True`, `min_weight_per_fund=0.04`, `max_weight_per_fund=0.35`
- **Korunan İstisnalar:**
  - Fon sayısı 9 olmak zorunda değildir (3, 5, 6, 10, 15 olabilir), ancak asla 1 olmamalı ve aynı hisseleri taşıyan benzer fonlar üst üste alınmamalıdır.

### `R-07-02` — BES Stratejisi: Çoklu Hesap (3–4), Yılda Maks. 2–3 Değişiklik ve Uzun Vade
- **Sadeleştirme / Normalleştirme Notu:** BES devlet katkısı 2026-01-03 videosunda %30 olarak anılırken, 2026-01-07 videosunda %30'dan %20'ye düşürüldüğü teyit edilmiştir; güncel değer 0.20 olarak alınmış, tarihçe evrim alanına kaydedilmiştir. Yıllık fon değişikliği 2–3 aralık olarak verilmiştir; motor 3 değişikliğe ulaşıldığında hard/uyarı sınırını tetikler.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `recommended_bes_accounts_min=3`, `recommended_bes_accounts_max=4`, `max_rebalances_per_year_min=2`, `max_rebalances_per_year_max=3`, `min_horizon_years_general=5`, `min_horizon_years_preferred=10`, `full_vesting_age=56`, `current_state_contribution_rate=0.20`, `example_monthly_contribution_usd_min=500`, `example_monthly_contribution_usd_max=600`
- **Korunan İstisnalar:**
  - Aylık katkı tutarı ($500–$600 örneği) kesin zorunluluk değildir; tamamen bireyin bütçesine göre belirlenir, esas olan tutarı USD bazında eritmeden düzenli fonlamaktır.

### `R-08-01` — Altın/Gümüş Rasyosu (XAU/XAG) Parite Dönüşüm Kuralı
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta 2025 Nisan-Mayıs'ta 100–104'ten gümüşe geçiş ve Ocak 2026'da sağlamcı olarak 60'tan (rasyo 52→50→48'e inmeden) altına dönüş anlatılır; 90 seviyesi erken izleme alarmı olarak mühendislik normalleştirmesiyle eklenmiş, 100 (aşırı) ve 60/50 (dönüş) eşikleri kaynaktan birebir korunmuştur.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `gold_to_silver_alert_ratio=90`, `gold_to_silver_extreme_ratio=100`, `silver_to_gold_conservative_ratio=60`, `silver_to_gold_aggressive_ratio=50`, `prefer_direct_bank_parity=True`
- **Korunan İstisnalar:**
  - Hiçbir emtia zirvede 'her fiyattan alınır' mantığıyla toplanmaz; altın, gümüş ve platinin döngü dinamikleri ayrıdır.

### `R-08-02` — Platin/Altın (XPT/XAU) Döngü ve Parite Takibi
- **Sadeleştirme / Normalleştirme Notu:** KRİTİK NORMALLEŞTİRME NOTU: Kaynakta platinin altınla pariteden alınabileceği (T_E5FfqRY5s) ve kimsenin yüzüne bakmadığı döngü diplerinde toplanacağı belirtilir ancak Laçin 481 videoda kesin bir sayısal XPT/XAU eşiği vermemiştir. Motorun alarm üretebilmesi için yapılandırılabilir varsayılan olarak XPT/XAU <= 0.45 (toplama) ve >= 0.75 (kademeli çıkış) eşikleri mühendislik normalleştirmesiyle konulmuştur; kullanıcı config dosyasından değiştirebilir.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `xpt_xau_accumulate_threshold=0.45`, `xpt_xau_take_profit_threshold=0.75`, `prefer_direct_bank_parity=True`
- **Korunan İstisnalar:**
  - Paladyum gibi likiditesi ve işlem kolaylığı düşük emtialar zorunlu değildir.

### `R-09-02` — Temettü Fonları, Toprak (5 Yıl Vergi İstisnası) ve Kripto Sınırı
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta kriptonun 'portföyün çok küçük bir kısmı' (%1–%5 kumar/risk payı) ile kademeli toplanıp sıfır maliyete çekilmesi anlatılır; motor için üst uyarı sınırı 0.05 (yapılandırılabilir) olarak belirlenmiştir. Toprakta 5 yıl vergi muafiyeti kaynakta birebir geçer.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `real_estate_tax_exempt_hold_years=5`, `crypto_max_portfolio_ratio_default=0.05`, `require_crypto_staged_entry_and_zero_cost=True`
- **Korunan İstisnalar:**
  - Vergi mevzuatı (5 yıl istisnası, eurobond beyan sınırı) ileride değişebileceğinden işlem öncesi güncel mevzuat kontrol edilir.
  - Kripto sevmeyen yatırımcı için kripto oranı %0 olabilir.

### `R-10-01` — 300× Finansal Özgürlük Hedefi ve %4 Güvenli Çekim Kuralı
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta 200x, 300x, 400x ve 500x çarpanları tartışılır ve 300x (%4 kuralı) ana formül olarak kullanılır (örn. $1.500 × 300 = $450.000 veya $2.000 × 300 = $600.000). Varsayılan çarpan 300 olarak sabitlenmiş, 200 ve 400 referansları da parametrelerde saklanmıştır.
- **Motora Aktarılan Yapılandırılabilir Parametreler:** `monthly_expense_multiplier_default=300`, `monthly_expense_multiplier_aggressive=200`, `monthly_expense_multiplier_conservative=400`, `safe_withdrawal_rate_annual=0.04`, `sequence_of_returns_warning=True`
- **Korunan İstisnalar:**
  - 200x daha riskli, 400x–500x daha güvenli alternatif çarpanlardır; Laçin '300 kat daha güvenli bir sayı' olarak 300x'i temel alır.
  - Emekliliğin ilk 2–3 yılında üst üste büyük borsa çöküşü (sequence-of-returns riski) yaşanırsa %4 çekim sonsuz değil 20–25 yıl sürebilir; bu nedenle çeşitlendirme ve nakit/pasif gelir yastığı şarttır.

*(Toplam **18** kuralda şeffaf aralık/normalleştirme notu kayıtlıdır; kalan **8** kural kaynakta birebir yer aldığı şekliyle aktarılmıştır.)*

## 2. Kaynaktan Birebir Aktarılan Kurallar (Sadeleştirme Yok)

| Kural ID | Başlık | Not |
| :--- | :--- | :--- |
| `R-01-03` | Kaybetmenin Kuralı: Tek Seferde ve Tek Varlığa Büyük Para Basma Yasağı | Yok — kaynakta birebir böyle (kredili/kaldıraçlı işlem ve tek seviyeden büyük giriş kesin reddedilir). |
| `R-02-01` | Gelir Silahı: Net Gelirin En Az %15'ini Yatırıma Ayırma | Yok — kaynakta net gelirin en az %15'i birebir belirtilir. |
| `R-02-03` | Borç Politikası, İlk Ev Mortgage İstisnası ve Kredi Kartı Disiplini | Yok — kaynakta birebir böyle (kredi kartı %12–%18 fazla harcama, tek istisna ilk oturulacak ev için maks. 15 yıl sabit mortgage). |
| `R-04-02` | Üç Zorunlu Defter Kaydı (Tarih, Miktar, Birim USD Maliyet) ve Boş 4. Kolon | Yok — kaynakta birebir böyle (3 zorunlu kayıt + hedef için boş 4. kolon). |
| `R-04-03` | 5 Yıllık USD Grafik, 3 Aşamalı Döngü Filtresi ve Sade KAMA/EMA Okuması | Yok — kaynakta birebir böyle (EMA 25/50/100/200 + KAMA + 5Y grafikte yükseliş-düşüş-yatay 3 aşama). |
| `R-05-03` | Stop-Loss / Kol Kesme Yerine Kademeli Toplama ve 'Ne Pazarlanmıyor?' Filtresi | Yok — kaynakta birebir böyle (stop-loss trade stratejisine aittir, uzun vadeli Avcı-Toplayıcı stratejide otomatik stop-loss kapalıdır). |
| `R-08-03` | Değerli Maden Araç Seçimi (Fiziki, Banka Paritesi, ALTIN.S1) ve Zirvede Almama | Yok — kaynakta birebir böyle. |
| `R-09-01` | Eurobond Kuponlarının En Az %50'sini Yeniden Yatırıma Ayırma | Yok — kaynakta kuponun tamamını harcamama ve en fazla yarısı kadar harcama limiti koyma (en az %50 yeniden yatırım) birebir yer alır. |

## 3. Kronolojik Evrim ve Güncelleme Kayıtları (`2025-12-25` → `2026-12-01`)

Zaman içinde değişen koşullar veya güncellenen sayılar aşağıda kronolojik sırayla korunmuştur. Motorda her zaman **en güncel görüş** varsayılan alınır, eski kayıt silinmez:

### `R-03-01` — İki Katmanlı Acil Durum Fonu (Kısa Dönem $2.500 + 3–6 Aylık Gider)
- **`2026-01-05`** (`_bIbdDpxjkk`): İlk videoda kısa dönem acil durum fonu $1.000–$1.500 olarak örneklenmiştir.
- **`2026-07-28`** (`Abi8IrPHJwM`): 5 Adım Stratejisi ile güncel Türkiye şartlarına göre $2.500'a güncellenmiştir (2026-11-20 aCznHEgZwGI'de tekrar teyit edilmiştir).

### `R-05-02` — Geniş ve Katmanlı Çeşitlendirme (Tek Hisse / Tek Sektör Yasağı)
- **`2026-01-22`** (`UiuOTMGMqBA`): 1–2 hisseden başlayıp 138 hisselik geniş çeşitlendirmeye geçtiğini açıklar.
- **`2026-11-01`** (`WvYLdMII54Y`): 100'ün üzerindeki hisseyi temettü + büyüme + sürpriz joker alt kategorilerine bölüp tane tane topladığını teyit eder.

### `R-07-02` — BES Stratejisi: Çoklu Hesap (3–4), Yılda Maks. 2–3 Değişiklik ve Uzun Vade
- **`2026-01-03`** (`Rboga6fAxJk`): Devlet katkısı %25'ten %30'a çıkmış haliyle değerlendirilir.
- **`2026-01-07`** (`55rpyIqEBrQ`): Devlet katkısının %30'dan %20'ye düşürüldüğü ancak uzun vadeli stratejide hâlâ mantıklı olduğu açıklanır.
