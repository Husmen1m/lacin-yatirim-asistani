# Sütun 07 — Fon Sepeti (9 Fon) ve BES Stratejisi

> **Kapsam:** 481 video (86,80 saat, `2025-12-25` → `2026-12-01`) | **Doğrudan Eşleşen Kural Sayısı:** 2 | **Kanıt Kaynağı:** [`rules/lacin-rules-v1.yaml`](../../rules/lacin-rules-v1.yaml)

## Özet ve İlke Çerçevesi

Bireysel hisse seçimine zaman ayıramayan veya psikolojisini korumak isteyen yatırımcılar için çeşitlendirilmiş **fon sepeti** (Laçin'de farklı kategorilerden **9 fon**, 2'si temettü fonu) güçlü bir omurgadır. Her ay düzenli fonlama yapılırken eşit oran şart değildir; **o ay en çok düşen fonlara daha yüksek pay** verilir. **BES**'te ise devlet katkısı %30'dan %20'ye inse de 5–10+ yıl vade, **3–4 ayrı hesap** ve döngü takibiyle **yılda maksimum 2–3 fon dağılım değişikliği** esas alınır.

## Kanıtlı Kurallar

### `R-07-01` — 9 Fonluk Çeşitlendirilmiş Sepet ve Aylık Tersine-Düşüş Ağırlıklandırması
- **Kategori / Uygulama Tipi:** `fund_bes` / `sizing_model` | **Durum:** `active`
- **Özet:** Tek fona bağlı kalmadan farklı kategorilerde (temettü [örn. 2 adet], hisse yoğun, serbest, döviz bazlı vb.) çeşitlendirilmiş bir fon sepeti (Laçin'de 9 fon) her ay düzenli fonlanır; o ay düşen fonlara daha yüksek, yükselen fonlara daha düşük pay verilir.
- **Parametreler:** `default_fund_count=9`, `min_fund_count=3`, `dividend_fund_subcount_example=2`, `inverse_monthly_return_weighting=True`, `min_weight_per_fund=0.04`, `max_weight_per_fund=0.35`
- **İstisnalar ve Bağlam:**
  - Fon sayısı 9 olmak zorunda değildir (3, 5, 6, 10, 15 olabilir), ancak asla 1 olmamalı ve aynı hisseleri taşıyan benzer fonlar üst üste alınmamalıdır.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta '5 fonunuz var her ay 20-20-20 olmak zorunda değil, o ay düşmüşse 30'a 40'a çıkarıp öbür çıkandan daha az alma' ilkesi verilir ancak kapalı matematiksel formül verilmez. Motorda her fonun ağırlığı baz eşit paydan başlayıp aylık getiri farkıyla ters orantılı ölçeklenen, [min_weight, max_weight] bandında kırpılıp toplamı 1.0'a normalize edilen deterministik dağıtıcı tanımlanmıştır.
- **Birebir Transkript Kanıtları:**
  - `2026-01-28` | `lLZ6x2w14Rw` | `[02:58]` | *Fon alımı nasıl yapılmalı?*  
    > "Benim düzenli alım yaptığım 9 farklı fonum var. Hepsinin amacı farklı ve ben sadece fonlar üzerinden yatırım yapmıyorum."
  - `2026-01-28` | `lLZ6x2w14Rw` | `[06:30]` | *Fon alımı nasıl yapılmalı?*  
    > "Yani mesela beş fonunuz var her ay fon sepetinizin 20 20 20 yüzde 20 şeklinde olmak zorunda değil. O ay düşmüşse bazı fonlar onu 30'a 40'a çıkarıp öbür çıkandan daha az alıp düşenden daha fazla alma şeklinde ama fonlarımızı fonlamamız gerekiyor."
  - `2026-06-11` | `wh96S01RnIg` | `[04:20]` | *TEFAS'TA TEMETTÜ FONLARI NASIL BULUNUR?... ÜCRETSİZ EĞİTİM...*  
    > "Benim dokuz tane fonum var, BES'ten ayrı olarak, BES'te de dört farklı hesabım var."

### `R-07-02` — BES Stratejisi: Çoklu Hesap (3–4), Yılda Maks. 2–3 Değişiklik ve Uzun Vade
- **Kategori / Uygulama Tipi:** `fund_bes` / `rule_trigger` | **Durum:** `evolved`
- **Özet:** BES en az 5 yıl (tercihen 8–10+ yıl ve 56 yaş / 10 yıl devlet katkısı tam hak edişi) için planlanır; tek hesap yerine 3–4 farklı hesaba bölünür ve döngü takibi için yılda maksimum 2–3 kez fon dağılımı değiştirilir. Devlet katkısı %30'dan %20'ye düşse de düzenli yönetilen BES hâlâ caziptir.
- **Parametreler:** `recommended_bes_accounts_min=3`, `recommended_bes_accounts_max=4`, `max_rebalances_per_year_min=2`, `max_rebalances_per_year_max=3`, `min_horizon_years_general=5`, `min_horizon_years_preferred=10`, `full_vesting_age=56`, `current_state_contribution_rate=0.20`, `example_monthly_contribution_usd_min=500`, `example_monthly_contribution_usd_max=600`
- **İstisnalar ve Bağlam:**
  - Aylık katkı tutarı ($500–$600 örneği) kesin zorunluluk değildir; tamamen bireyin bütçesine göre belirlenir, esas olan tutarı USD bazında eritmeden düzenli fonlamaktır.
- **Sadeleştirme / Normalleştirme Notu:** BES devlet katkısı 2026-01-03 videosunda %30 olarak anılırken, 2026-01-07 videosunda %30'dan %20'ye düşürüldüğü teyit edilmiştir; güncel değer 0.20 olarak alınmış, tarihçe evrim alanına kaydedilmiştir. Yıllık fon değişikliği 2–3 aralık olarak verilmiştir; motor 3 değişikliğe ulaşıldığında hard/uyarı sınırını tetikler.
- **Birebir Transkript Kanıtları:**
  - `2026-01-07` | `55rpyIqEBrQ` | `[00:00]` | *BES hala mantıklı mı? Devlet katkısı %30'dan %20'ye düşürüldü...*  
    > "Devlet katkısı evet %30'dan %20'ye düşürüldü ama hala cazip. Eğer mantıklı bir stratejiniz varsa ve uzun vadeliciyseniz"
  - `2026-12-01` | `-IrK48WJUbU` | `[03:56]` | *BES STRATEJİLERİMİZ NASIL OLMALI...🎯📈💯*  
    > "dört farklı hesabım var, içlerinde farklı fonlar var."
  - `2026-12-01` | `-IrK48WJUbU` | `[06:00]` | *BES STRATEJİLERİMİZ NASIL OLMALI...🎯📈💯*  
    > "Yani diyelim ki yılda iki ya da üç defa maksimum değiştireceksiniz. Çünkü amacımız ne? Düşükken uzun vadede toplamak."
  - `2026-01-11` | `Y8Fxxtly1IU` | `[10:37]` | *PASİF GELİR KAYNAKLARI NELERDİR?*  
    > "56 yaş ve minimum 10 yılı tamamladıktan sonra bütün katkılarını toplam alabiliyoruz ya artık."
- **Kronolojik Evrim:**
  - `2026-01-03` (`Rboga6fAxJk`): Devlet katkısı %25'ten %30'a çıkmış haliyle değerlendirilir.
  - `2026-01-07` (`55rpyIqEBrQ`): Devlet katkısının %30'dan %20'ye düşürüldüğü ancak uzun vadeli stratejide hâlâ mantıklı olduğu açıklanır.

## Karar Öncesi Psikoloji ve Disiplin Kontrol Soruları

1. Bu ayki düzenli fon alımında o ay en çok düşen fonlara daha yüksek ağırlık verdim mi?
2. BES fon dağılım değişikliği hakkımı bu yıl 2–3 değişikliğin üzerine çıkararak kısa vadeli telaşa mı kapılıyorum?
3. Aynı hisseleri taşıyan fonları tekrarlamak yerine gerçek kategori çeşitlendirmesi yaptım mı?

## Bu Sütundaki En Yüksek İlgili Ana Videolar (Top 10)

| Tarih | Video ID | Süre | Ekran Notu | Başlık |
| :--- | :--- | ---: | ---: | :--- |
| `2026-09-28` | `E3rYIeOoX6k` | 772s | 2 | BEFAS'A BİRLİKTE BAKALIM 101... ÜCRETSİZ EĞİTİM... BUNU MUTLAKA ÖĞRENMELİSİN... |
| `2026-02-18` | `smPecbgVwRQ` | 893s | 0 | BES TAM ANLAMIYLA "PİŞMANLIKTIR"! NET... 🫣🤔🤫🤭😄😃👍 |
| `2026-01-03` | `Rboga6fAxJk` | 872s | 0 | BES YAPTIRMAYA DEĞER Mİ? |
| `2026-09-07` | `7nlGX_qnES0` | 854s | 8 | TEFAS'A BİRLİKTE BAKALIM 101... ÜCRETSİZ EĞİTİM... |
| `2026-06-11` | `wh96S01RnIg` | 626s | 3 | TEFAS'TA TEMETTÜ FONLARI NASIL BULUNUR?... ÜCRETSİZ EĞİTİM... |
| `2026-10-16` | `0ydU4nrJHp0` | 1223s | 0 | BES GÜVENLİ Mİ💲💲💲 |
| `2026-01-07` | `55rpyIqEBrQ` | 30s | 0 | BES hala mantıklı mı? Devlet katkısı %30'dan %20'ye düşürüldü... |
| `2026-10-14` | `_lgd_yBsH70` | 679s | 0 | UFAK UFAK TOPLAMANIN DİNAMİĞİ: EKSTRA SORU CEVAP VİDEOSU |
| `2026-02-22` | `Z2nocKf9Is4` | 51s | 0 | GERÇEKTEN AMA GERÇEKTEN "GERÇEKLE" YÜZLEŞME ZAMANI. BİREYSEL PORTFÖY MÜ İYİ YOKSA FON SEPETİ Mİ? 🫣🤔😉 |
| `2026-12-01` | `-IrK48WJUbU` | 687s | 0 | BES STRATEJİLERİMİZ NASIL OLMALI...🎯📈💯 |
