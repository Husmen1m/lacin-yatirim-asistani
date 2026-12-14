# Sütun 03 — Acil Durum Fonu ve Yedek Akçe (Fırsat Fonu)

> **Kapsam:** 481 video (86,80 saat, `2025-12-25` → `2026-12-01`) | **Doğrudan Eşleşen Kural Sayısı:** 2 | **Kanıt Kaynağı:** [`rules/lacin-rules-v1.yaml`](../../rules/lacin-rules-v1.yaml)

## Özet ve İlke Çerçevesi

Laçin nakdi üçe ayırır: **Günlük Nakit**, **Acil Durum Fonu** ve **Fırsat Fonu (Yedek Akçe)**. İki katmanlı acil durum fonu (anında erişilebilir **$2.500** kısa dönem + **3–6 aylık** gider) kurulmadan hisse/BES biriktirmek, ilk krizde zararına satışa zorlar. Ayrıca portföy asla %100 malda bırakılmaz; **%25–%33** bandındaki Fırsat Fonu büyük düşüşlerde tek kurşun yerine %5'lik dilimlerle kademeli kullanılır.

## Kanıtlı Kurallar

### `R-03-01` — İki Katmanlı Acil Durum Fonu (Kısa Dönem $2.500 + 3–6 Aylık Gider)
- **Kategori / Uygulama Tipi:** `reserve` / `hard_guard` | **Durum:** `evolved`
- **Özet:** Yatırıma geçmeden önce hisseleri veya BES'i zararına bozdurmamak için iki katmanlı acil durum fonu kurulur: (1) anında nakit kısa dönem acil fon ($2.500 güncel referans; aralık $1.000–$3.000), (2) işsizlik/kriz için 3–6 aylık gider karşılığı.
- **Parametreler:** `short_term_emergency_usd_default=2500`, `short_term_emergency_usd_min=1000`, `short_term_emergency_usd_max=3000`, `normal_emergency_months_min=3`, `normal_emergency_months_max=6`, `max_liquidity_days=1`
- **İstisnalar ve Bağlam:**
  - Çok temkinli ('pimpirikli') yatırımcılar 3–6 ay yerine daha uzun süreli acil fon tutabilir.
  - Fonlardaki T+1/T+2 valör gecikmesi acil durum için geç kalabileceğinden kısa dönem acil fon anında erişilebilir nakit/döviz/fiziki altın olmalıdır.
- **Sadeleştirme / Normalleştirme Notu:** Ocak 2026'da $1.000–$1.500 olarak anılan kısa dönem acil durum fonu Temmuz–Kasım 2026 videolarında güncel Türkiye koşulları için $2.500 olarak revize edilmiştir ($1.000–$3.000 aralığı korunur). En güncel varsayılan olarak $2.500 seçilmiş, eski değerler evrim bölümünde saklanmıştır.
- **Birebir Transkript Kanıtları:**
  - `2026-07-31` | `KrW4XmMI4x4` | `[01:43]` | *BİRİNCİ ADIMI DETAYLANDIRMAYA BAŞLAYALIM... DİSİPLİN ADIMI...*  
    > "Aynı şekilde 2500 dolarlık kısa dönem acil durum fonu oluşturmanızı tavsiye ediyorum ama bunun çok nakit olması lazım."
  - `2026-03-09` | `GxTfvK0mhBU` | `[07:44]` | *DAVE RAMSEY HAKKINDAKİ GÖRÜŞLERİM NELER? HER YATIRIMCI BU ADAMI İNCELEMELİ...*  
    > "Sonra diyor ki, 3 6 ay aralığında, yani 4 5 ay da olabilir, 3 ay da olabilir, 6 ay da olabilir, sen seç. Bir normal acil durum fonu belirle diyor."
  - `2026-01-05` | `_bIbdDpxjkk` | `[10:19]` | *ACİL DURUM FONU NEDİR?*  
    > "Bu altın şeklinde olabilir dediğim gibi, fon şeklinde olabilir ama fonlarda bildiğiniz gibi T+1, T+2, yani verdiğiniz satış emrinin saatine göre bir ya da iki gün sonra hesabınıza geçme durumu olabilir. Acil durumun aciliyetine göre bu bile bazen çok geç olabilir."
- **Kronolojik Evrim:**
  - `2026-01-05` (`_bIbdDpxjkk`): İlk videoda kısa dönem acil durum fonu $1.000–$1.500 olarak örneklenmiştir.
  - `2026-07-28` (`Abi8IrPHJwM`): 5 Adım Stratejisi ile güncel Türkiye şartlarına göre $2.500'a güncellenmiştir (2026-11-20 aCznHEgZwGI'de tekrar teyit edilmiştir).

### `R-03-02` — Yedek Akçe / Fırsat Fonu Disiplini (%25–%33) ve Kademeli Kullanım
- **Kategori / Uygulama Tipi:** `reserve` / `rule_trigger` | **Durum:** `active`
- **Özet:** Portföy asla %100 malda bırakılmaz. Nakit üç ayrı kovaya ayrılır: günlük nakit, acil yedek ve Fırsat Fonu (yedek akçe). Fırsat fonu yatırımlık portföyün %25–%33'ü bandında tutulur ve çöküşlerde tek kurşun yerine %5 gibi dilimlerle kademeli devreye sokulur.
- **Parametreler:** `opportunity_fund_ratio_min=0.25`, `opportunity_fund_ratio_target=0.30`, `opportunity_fund_ratio_upper=0.3333`, `single_tranche_deploy_example=0.05`
- **İstisnalar ve Bağlam:**
  - Büyük çöküşler sırasında fırsat fonu geçici olarak alt bandın altına inebilir; yeni nakit akışı ve kademeli satış gelirleriyle tekrar doldurulur.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta fırsat fonu 1/3 kuralında ~%33,33, sohbet yayınında 'mesela %25-30 gibi' ifade edilir. Tek sayı yerine alt sınır 0.25, hedef 0.30, üst referans 0.3333 olarak tanımlanmış; kademeli giriş dilimi örneği (%5) korunmuştur.
- **Birebir Transkript Kanıtları:**
  - `2026-10-14` | `uG6pt-Kvu2E` | `[03:07]` | *BÜYÜK UYARI: FIRSAT FONUNUN ÖNEMİ...*  
    > "Nakit kısmını, nakit, yedek ve fırsat diye ben üçe ayırıyorum. Nakit genel kullanılan kısım. Benim için nakit, yedek ve fırsat farklı şeyler."
  - `2026-10-14` | `uG6pt-Kvu2E` | `[09:08]` | *BÜYÜK UYARI: FIRSAT FONUNUN ÖNEMİ...*  
    > "Eğer ben öyle yapsaydım kalpten fücceten gitmek yerine heyecanla ha ben buradan fırsat fonumun %5'i ile bu seviyeden girebilirim."
  - `2026-10-26` | `UPCBJMkup6I` | `[10:23]` | *Finansal Gündem ve Sohbet*  
    > "Evet yani bir fırsat fonu ciddi olmalı bence. Mesela %25-30 gibi."

## Karar Öncesi Psikoloji ve Disiplin Kontrol Soruları

1. Kısa dönem ($2.500) ve 3–6 aylık acil durum fonum dokunulmaz şekilde hazır mı?
2. Bu alım sonrasında Fırsat Fonum (Yedek Akçe) %25 alt sınırının altına düşüyor mu?
3. Fırsat fonunu tek seferde mi harcıyorum, yoksa kademeli dilimlerle mi devreye alıyorum?

## Bu Sütundaki En Yüksek İlgili Ana Videolar (Top 10)

| Tarih | Video ID | Süre | Ekran Notu | Başlık |
| :--- | :--- | ---: | ---: | :--- |
| `2026-01-23` | `1vKHAU1P5jc` | 665s | 0 | SİYAH KUĞU NEDİR? BEKLENMEYEN BEKLENEBİLİR Mİ? |
| `2026-01-05` | `_bIbdDpxjkk` | 851s | 0 | ACİL DURUM FONU NEDİR? |
| `2026-03-09` | `GxTfvK0mhBU` | 895s | 0 | DAVE RAMSEY HAKKINDAKİ GÖRÜŞLERİM NELER? HER YATIRIMCI BU ADAMI İNCELEMELİ... |
| `2026-01-27` | `5Y0LPzyd9d8` | 720s | 0 | NAKİTTE KALMAK İYİ MİDİR, KÖTÜ MÜDÜR? |
| `2026-07-28` | `Abi8IrPHJwM` | 713s | 0 | 5 ADIM STRATEJİSİ... BÜYÜK GÜN GELDİ... ADIM ADIM YATIRIM... |
| `2026-07-31` | `KrW4XmMI4x4` | 680s | 0 | BİRİNCİ ADIMI DETAYLANDIRMAYA BAŞLAYALIM... DİSİPLİN ADIMI... |
