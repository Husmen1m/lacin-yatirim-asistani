# Sütun 09 — Eurobond, Temettü, Toprak/Gayrimenkul ve Kripto

> **Kapsam:** 481 video (86,80 saat, `2025-12-25` → `2026-12-01`) | **Doğrudan Eşleşen Kural Sayısı:** 2 | **Kanıt Kaynağı:** [`rules/lacin-rules-v1.yaml`](../../rules/lacin-rules-v1.yaml)

## Özet ve İlke Çerçevesi

Çoklu varlık sepetinin nakit akışı ve reel koruma ayakları bu sütunda toplanır: **Eurobond** kupon gelirlerinin tamamı harcanırsa USD enflasyonu anaparayı eritir; en az **%50'si yeniden yatırılır**. **Temettü** tek hisseye bağlanmaz, iyi yönetilen temettü fonlarıyla desteklenir. **Toprak/gayrimenkul** 5 yıl elde tutma sonrası sıfır değer artış vergisi avantajıyla uzun vadeli nüfus/gelişim analizine dayanır. **Kripto** yüksek risklidir; yalnızca küçük bir portföy payı, kademeli giriş ve sıfır maliyetle yönetilir.

## Kanıtlı Kurallar

### `R-09-01` — Eurobond Kuponlarının En Az %50'sini Yeniden Yatırıma Ayırma
- **Kategori / Uygulama Tipi:** `income_assets` / `sizing_model` | **Durum:** `active`
- **Özet:** Eurobond (ve benzeri temettü/kira sertifikası/faiz) kupon gelirlerinin tamamı harcanırsa USD enflasyonu nedeniyle anapara erir; gelen kuponun en az yarısı (%50) yeniden yatırıma (anapara büyütmeye) yönlendirilmeli, en fazla yarısı harcama limiti olarak kullanılmalıdır.
- **Parametreler:** `min_coupon_reinvest_ratio=0.50`, `max_coupon_spend_ratio=0.50`, `track_annual_tax_declaration_threshold=True`
- **İstisnalar ve Bağlam:**
  - Yatırımcı henüz biriktirme aşamasındaysa kuponların %100'ünü yeniden yatırmak bileşik büyümeyi hızlandırır.
  - Eurobond kupon ve alım-satım gelirlerinde yıllık gelir vergisi beyan muafiyet sınırı mevzuata göre takip edilir.
- **Sadeleştirme / Normalleştirme Notu:** Yok — kaynakta kuponun tamamını harcamama ve en fazla yarısı kadar harcama limiti koyma (en az %50 yeniden yatırım) birebir yer alır.
- **Birebir Transkript Kanıtları:**
  - `2025-12-29` | `K6VlbEdU95o` | `[00:00]` | *Eurobond kuponlarınızın tamamını harcamayın. Ana paranız erir.*  
    > "Eurobond kuponlarının tamamını harcamayın. Eurobond kuponlarının çok güzel dolar bazlı gelir elde ettiğini hepimiz biliyoruz. Fakat hepsini harcarsanız anaparanız erir."
  - `2026-06-09` | `ReGODXoGxgg` | `[06:30]` | *FATURANI ÖDEME, ÖDET...🎯☺️💯*  
    > "onun bence yarısı kadar kendini harcama limiti ver. Peki, bu gelen temettünün, bu gelen faizin, bu gelen kupon ödemesinin bu kira sertifikasından gelen kısmın yarısını alıyorum ben. Niye abi böyle yapıyorsun? Tamamını alırsan ana parayı yavaş yavaş eritiyorsun"

### `R-09-02` — Temettü Fonları, Toprak (5 Yıl Vergi İstisnası) ve Kripto Sınırı
- **Kategori / Uygulama Tipi:** `income_assets` / `advisory` | **Durum:** `active`
- **Özet:** Temettüye tek hisse üzerinden bel bağlanmaz; iyi yönetilen temettü fonları (en az 2 fonla çeşitlendirilmiş) uzun vadede güçlüdür. Toprak/gayrimenkulde 5 yıl elde tutma sonrası değer artış kazancı vergisi sıfırdır ve nüfus/gelişim analizi gerekir. Kripto çok yüksek risklidir; portföyün yalnızca küçük bir kısmıyla ve kademeli/sıfır maliyet disipliniyle ele alınır.
- **Parametreler:** `real_estate_tax_exempt_hold_years=5`, `crypto_max_portfolio_ratio_default=0.05`, `require_crypto_staged_entry_and_zero_cost=True`
- **İstisnalar ve Bağlam:**
  - Vergi mevzuatı (5 yıl istisnası, eurobond beyan sınırı) ileride değişebileceğinden işlem öncesi güncel mevzuat kontrol edilir.
  - Kripto sevmeyen yatırımcı için kripto oranı %0 olabilir.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta kriptonun 'portföyün çok küçük bir kısmı' (%1–%5 kumar/risk payı) ile kademeli toplanıp sıfır maliyete çekilmesi anlatılır; motor için üst uyarı sınırı 0.05 (yapılandırılabilir) olarak belirlenmiştir. Toprakta 5 yıl vergi muafiyeti kaynakta birebir geçer.
- **Birebir Transkript Kanıtları:**
  - `2026-11-25` | `3RVNqJq06Wg` | `[00:00]` | *TEMETTÜ FONLARI KÜÇÜK GÖRÜLMEMELİ 💲💲💲*  
    > "Bazı temettü fonları çok ünlü yatırım fonlarının üzerinde performans gösteriyor. Özellikle orta ve uzun vadede. Temettü fonlarını asla küçümsemeyin."
  - `2026-01-27` | `5Y0LPzyd9d8` | `[05:22]` | *NAKİTTE KALMAK İYİ MİDİR, KÖTÜ MÜDÜR?*  
    > "Daire alınıp 5 yıl sonra satmak da aynı şekilde sıfır vergi."
  - `2026-05-26` | `wML66lT5JLM` | `[06:31]` | *BU FAKİRİN COIN STRATEJİSİ NEDİR?...🎯💯💲*  
    > "Kriptoda kademeli alış yapan adam çok zeki bir adamdır. Portföyünün çok kısa bir küçük bir kısmıyla ve o kısım üzerinde çok güzel bir kar elde ettim."

## Karar Öncesi Psikoloji ve Disiplin Kontrol Soruları

1. Eurobond/temettü nakit akışının en az %50'sini anaparayı korumak için yeniden yatırıma ayırdım mı?
2. Eurobond kupon beyan sınırını ve gayrimenkul 5 yıl vergi kuralını güncel mevzuata göre kontrol ettim mi?
3. Kripto ağırlığım belirlediğim küçük risk sınırını (varsayılan %5) aşıyor mu?

## Bu Sütundaki En Yüksek İlgili Ana Videolar (Top 10)

| Tarih | Video ID | Süre | Ekran Notu | Başlık |
| :--- | :--- | ---: | ---: | :--- |
| `2026-10-06` | `rkFzurRei0M` | 4487s | 7 | Canlı Yayın - Finansal Gündem ve Sohbet (Uğur Ziya Şimşek ile birlikte) |
| `2026-10-26` | `UPCBJMkup6I` | 3358s | 5 | Finansal Gündem ve Sohbet |
| `2026-06-14` | `yO0ePh9tCOw` | 4382s | 0 | ARSA YATIRIMI ÜZERİNE GERÇEK UZMAN GÖRÜŞÜ... @UğurZiyaŞimşek (youtube kanalı) |
| `2026-10-02` | `IZvxbhi4kNs` | 738s | 4 | EUROBOND KUPONU HESAPLAYALIM... GÜZEL ŞEYLER DÜŞÜNELİM... |
| `2026-11-07` | `Yfi9ubTjC1M` | 2907s | 6 | Finansal Gündem ve Sohbet |
| `2026-01-29` | `lH9T-WAUgk0` | 844s | 0 | Eurobond nedir? Nasıl değerlendirilmeli? |
| `2026-11-21` | `qePtJ2Bo25o` | 3123s | 1 | Finansal Gündem ve Sohbet |
| `2026-10-21` | `5ZgYn2MHDZU` | 2855s | 8 | 3. BÖLÜM: Hem Duygusal Hem Parasal Konuları Konuşuyoruz |
| `2026-06-22` | `50wQhRLT_Zc` | 868s | 0 | BITCOIN'DEKİ FIRSATI KAÇIRMA...💲📈🎯 |
| `2026-06-09` | `ReGODXoGxgg` | 687s | 0 | FATURANI ÖDEME, ÖDET...🎯☺️💯 |
