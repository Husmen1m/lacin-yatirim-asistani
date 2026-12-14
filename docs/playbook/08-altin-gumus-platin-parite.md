# Sütun 08 — Altın, Gümüş, Platin ve Parite (Rasyo) Stratejisi

> **Kapsam:** 481 video (86,80 saat, `2025-12-25` → `2026-12-01`) | **Doğrudan Eşleşen Kural Sayısı:** 3 | **Kanıt Kaynağı:** [`rules/lacin-rules-v1.yaml`](../../rules/lacin-rules-v1.yaml)

## Özet ve İlke Çerçevesi

Değerli madenler 'her fiyattan alınır' mantığıyla değil, döngü ve **parite (rasyo)** disipliniyle yönetilir. TL/USD'ye dönmeden doğrudan banka paritesiyle makas azaltılır. **Altın/Gümüş rasyosu (XAU/XAG)** 90–100+ (tarihsel uç 104) seviyelerine çıktığında altından gümüşe geçiş, **60 (sağlamcı)** veya **50** altına indiğinde gümüşten altına dönüş yapılarak altın gramı artırılır. **Platin (XPT)** ayrı bir döngü olarak kimsenin bakmadığı dönemlerde takip edilir.

## Kanıtlı Kurallar

### `R-08-01` — Altın/Gümüş Rasyosu (XAU/XAG) Parite Dönüşüm Kuralı
- **Kategori / Uygulama Tipi:** `metals_parity` / `rule_trigger` | **Durum:** `active`
- **Özet:** Altın ve gümüş arasında TL/USD'ye dönmeden doğrudan banka paritesiyle makas azaltılarak dönüşüm yapılır. XAU/XAG rasyosu 90–100+ (tarihsel uç 104) seviyelerine çıktığında altından gümüşe geçiş fırsatı; 60 (sağlamcı) ve 50–52 altına indiğinde gümüşten altına dönüş ve altın gramını katlama fırsatı doğar.
- **Parametreler:** `gold_to_silver_alert_ratio=90`, `gold_to_silver_extreme_ratio=100`, `silver_to_gold_conservative_ratio=60`, `silver_to_gold_aggressive_ratio=50`, `prefer_direct_bank_parity=True`
- **İstisnalar ve Bağlam:**
  - Hiçbir emtia zirvede 'her fiyattan alınır' mantığıyla toplanmaz; altın, gümüş ve platinin döngü dinamikleri ayrıdır.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta 2025 Nisan-Mayıs'ta 100–104'ten gümüşe geçiş ve Ocak 2026'da sağlamcı olarak 60'tan (rasyo 52→50→48'e inmeden) altına dönüş anlatılır; 90 seviyesi erken izleme alarmı olarak mühendislik normalleştirmesiyle eklenmiş, 100 (aşırı) ve 60/50 (dönüş) eşikleri kaynaktan birebir korunmuştur.
- **Birebir Transkript Kanıtları:**
  - `2026-01-30` | `FIGvfjzfSZo` | `[03:40]` | *Parite nedir? Ne işe yarar? Bize para kazandırabilir mi? Bonus sonda😊. Cevabı yarınki videoda...😉*  
    > "Bu eğer inanmayanlarınız varsa 2025 yılının nisanında mayısında 104'leri gördü. 102 100 biz hesaplamak için şimdi sadece öğrenmeye çalışıyoruz."
  - `2026-01-30` | `FIGvfjzfSZo` | `[06:00]` | *Parite nedir? Ne işe yarar? Bize para kazandırabilir mi? Bonus sonda😊. Cevabı yarınki videoda...😉*  
    > "Bir hafta önce bu 52'ydi rasyo, sonra 51'e indi, 50'ye indi, 48'e indi. Çok güzel de bir yani doğrudan samimice bir itirafta da bulunayım, ben bu 48'den satmadım, 48'den çevirmedim. Ben çok sağlamcı bir insan olduğum için 60'ta zaten chartlara, grafiklere bakanlar görecektir, 60'ta çok büyük bir tepki geleceğini tahmin ettim"
  - `2026-01-30` | `FIGvfjzfSZo` | `[05:30]` | *Parite nedir? Ne işe yarar? Bize para kazandırabilir mi? Bonus sonda😊. Cevabı yarınki videoda...😉*  
    > "Bunu yaptığınızda şimdi siz dolara çevirmediniz TL'ye çevirmediniz böylelikle makastan masrafınız minimuma indi."

### `R-08-02` — Platin/Altın (XPT/XAU) Döngü ve Parite Takibi
- **Kategori / Uygulama Tipi:** `metals_parity` / `rule_trigger` | **Durum:** `active`
- **Özet:** Platin, altın ve gümüşten ayrı bir döngü dinamiğine sahiptir; kimsenin ilgilenmediği ve küçümsendiği dönemlerde banka paritesi veya kademeli alımla toplanır, döngü zirvelerinde kademeli realize edilir.
- **Parametreler:** `xpt_xau_accumulate_threshold=0.45`, `xpt_xau_take_profit_threshold=0.75`, `prefer_direct_bank_parity=True`
- **İstisnalar ve Bağlam:**
  - Paladyum gibi likiditesi ve işlem kolaylığı düşük emtialar zorunlu değildir.
- **Sadeleştirme / Normalleştirme Notu:** KRİTİK NORMALLEŞTİRME NOTU: Kaynakta platinin altınla pariteden alınabileceği (T_E5FfqRY5s) ve kimsenin yüzüne bakmadığı döngü diplerinde toplanacağı belirtilir ancak Laçin 481 videoda kesin bir sayısal XPT/XAU eşiği vermemiştir. Motorun alarm üretebilmesi için yapılandırılabilir varsayılan olarak XPT/XAU <= 0.45 (toplama) ve >= 0.75 (kademeli çıkış) eşikleri mühendislik normalleştirmesiyle konulmuştur; kullanıcı config dosyasından değiştirebilir.
- **Birebir Transkript Kanıtları:**
  - `2026-02-14` | `T_E5FfqRY5s` | `[06:54]` | *SAKIN !!!! BUNU BİLMEDEN YATIRIM YAPMAYIN.. DÖNGÜLER (CYCLES) NEDİR? BİZE BU DÖNGÜLER NE ANLATIYOR?*  
    > "Bakın ben platin dediğimde, birçok insan platin bankadan alınabilir mi? Platin pariteden alınabilir mi? İşlem yapılabilir mi?"
  - `2026-11-21` | `b5_jPfU3SW0` | `[06:35]` | *YATIRIM TAM NEDİR... ÇOOOK ÖNEMLİ BENCE...*  
    > "Altına herkes gülerken, küçümserken, teneke derken, gümüşü küçümserken teneke, tenekenin de tenekesi derken, platine kimse yüzüne bakmazken, parite herkes komik bulduğu zamanlarda"

### `R-08-03` — Değerli Maden Araç Seçimi (Fiziki, Banka Paritesi, ALTIN.S1) ve Zirvede Almama
- **Kategori / Uygulama Tipi:** `metals_parity` / `advisory` | **Durum:** `active`
- **Özet:** Altın 'her fiyattan alınır' söylemi yanlıştır; zirvede toplanmaz, döngü diplerinde kademeli toplanır. Araç seçiminde (fiziki, banka hesabı, Darphane sertifikası ALTIN.S1, fon) makas, saklama güvenliği ve fizikiye dönüşüm minimum şartları incelenir.
- **Parametreler:** `allow_buy_at_euphoria_peak=False`, `supported_vehicles=['physical', 'bank_parity', 'ALTIN.S1', 'gold_fund']`
- **İstisnalar ve Bağlam:**
  - Acil durum fonu için tutulan küçük fiziki/dolar kısım yatırım zamanlaması kuralından ayrıdır.
- **Sadeleştirme / Normalleştirme Notu:** Yok — kaynakta birebir böyle.
- **Birebir Transkript Kanıtları:**
  - `2026-05-31` | `B-_45Ve3JaY` | `[06:35]` | *HEP GERİDE KALDIM... MUTLAKA AMA MUTLAKA İZLE...*  
    > "Altın her fiyattan alınır. Abi dünyanın en iyi şirketinin hissesi bile her fiyattan alınmaz."
  - `2026-01-31` | `sYyM8Nj8oUU` | `[07:46]` | *Altın nasıl alınır? Nasıl alınmalı? Dünkü bonus sorusunun cevabı... 😊🫣😁*  
    > "ALTIN.S1 yani sertifikasını mutlaka bir inceleyin. Onun da fiziki altına dönüştürme koşulları var, minimum seviyeler var."

## Karar Öncesi Psikoloji ve Disiplin Kontrol Soruları

1. Altın veya gümüşü herkesin konuştuğu bir coşku zirvesinde mi alıyorum, yoksa döngü dibinde/rasyo ucunda mı?
2. Dönüşümü TL/USD üzerinden çift makas ödeyerek mi, yoksa doğrudan banka paritesiyle mi yapıyorum?
3. XPT/XAU eşiğinin Laçin'in birebir rakamı değil yapılandırılabilir mühendislik eşiği olduğunun farkında mıyım?

## Bu Sütundaki En Yüksek İlgili Ana Videolar (Top 10)

| Tarih | Video ID | Süre | Ekran Notu | Başlık |
| :--- | :--- | ---: | ---: | :--- |
| `2026-01-30` | `FIGvfjzfSZo` | 645s | 0 | Parite nedir? Ne işe yarar? Bize para kazandırabilir mi? Bonus sonda😊. Cevabı yarınki videoda...😉 |
| `2026-10-29` | `wUF_wp0xnPo` | 855s | 0 | "TOPLAMAK LAZIM" YANLIŞ... AMAAAN HERKESİ UYARIYORUM... |
| `2026-05-31` | `B-_45Ve3JaY` | 750s | 0 | HEP GERİDE KALDIM... MUTLAKA AMA MUTLAKA İZLE... |
| `2026-05-12` | `lBRUEL8spfQ` | 713s | 0 | ŞİMDİ NE TOPLUYORUM... 🤫🎯💯 |
| `2026-03-28` | `FaWJ6LDIcuY` | 855s | 0 | DİKKAT! HİÇ BİTMEYEN YATIRIM SEPETİ KURMAK... |
| `2026-01-31` | `sYyM8Nj8oUU` | 647s | 0 | Altın nasıl alınır? Nasıl alınmalı? Dünkü bonus sorusunun cevabı... 😊🫣😁 |
| `2026-09-14` | `ojNP0t3O6Aw` | 639s | 0 | EN ÇOK NEREDE PARA KAZANDIM 💲💯📈 |
| `2026-06-03` | `0WHAU7G59K4` | 652s | 0 | NEDEN BÖYLE BİR STRATEJİM VAR... |
| `2026-04-12` | `SLVtf2vOPNk` | 824s | 0 | HİSSE Mİ ALALIM, FON MU ALALIM? |
| `2026-10-11` | `r2USrZqdX0s` | 770s | 0 | BEN ADAM OLAMADIM 🤣🤣🤣 |
