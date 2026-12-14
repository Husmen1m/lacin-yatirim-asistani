# Sütun 05 — Avcı-Toplayıcı Kademeli Alış ve Geniş Çeşitlendirme

> **Kapsam:** 481 video (86,80 saat, `2025-12-25` → `2026-12-01`) | **Doğrudan Eşleşen Kural Sayısı:** 3 | **Kanıt Kaynağı:** [`rules/lacin-rules-v1.yaml`](../../rules/lacin-rules-v1.yaml)

## Özet ve İlke Çerçevesi

**Avcı-Toplayıcı Strateji**, kimsenin konuşmadığı ('pazarlanmayan') varlıkları yatay bantta küçük adımlarla toplamaktır. Hedef USD seviyesi belirlendikten sonra fiyat yukarı çıktıkça lot azaltılır, aşağı indikçe ağırlık merkezini düşürmek için lot artırılır. Tek hisse/tek sektör riskinden kaçınılır (Laçin'de 138 hisse; standart bireysel portföyde 20–30+ hisse veya fon sepeti) ve otomatik stop-loss kurumsal algoritmalarca avlandığı için uzun vadeli toplama stratejisinde kullanılmaz.

## Kanıtlı Kurallar

### `R-05-01` — Avcı-Toplayıcı Kademeli Alış: Hedef USD Bandın Altında Artan, Üstünde Azalan Lot
- **Kategori / Uygulama Tipi:** `accumulation` / `sizing_model` | **Durum:** `active`
- **Özet:** Yatay bantta bir hedef USD toplama fiyatı ve baz periyodik lot belirlenir. Fiyat hedef bandın üstüne çıktıkça (+%10/+%20) lot azaltılır; altına indikçe (-%20/-%30/-%50) ağırlık merkezini aşağı çekmek için lot artırılır. Hedef bandın çok üzerinde ('pazarlanan' bölgede) alım yapılmaz.
- **Parametreler:** `deadband_tolerance_pct=0.02`, `upper_band_step_1_pct=0.10`, `upper_band_step_1_lot_mult=0.90`, `upper_band_step_2_pct=0.20`, `upper_band_step_2_lot_mult=0.75`, `upper_band_hard_stop_pct=0.30`, `lower_band_step_1_pct=-0.20`, `lower_band_step_1_lot_mult=1.25`, `lower_band_step_2_pct=-0.30`, `lower_band_step_2_lot_mult=1.40`, `lower_band_step_3_pct=-0.50`, `lower_band_step_3_lot_mult=1.60`
- **İstisnalar ve Bağlam:**
  - Hisse bazında dinamik farklılık gösterebilir; ±%2'lik mikro oynamalar için kademe değiştirilmez.
  - Büyük montanlı (örn. $150.000) tek seferlik alım tahtacı/algoritmalarca izleneceği için yasaktır; tane tane toplanır.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta ($1.00 baz ve 100 adet örneğiyle) $1.00–$1.02 aynı seviye, $1.10'da 90 adet (%90), $0.80'de 125–130 adet (%125–%130), $0.70–$0.50'de 150–160 adet (%150–%160) örnekleri verilir; ancak +20% üstü ve tam kesme (hard stop) katsayıları kapalı formül değildir. Deterministik motor için bu örneklerle uyumlu parçalı merdiven katsayıları (0.90 / 0.75 / 0.00 ve 1.25 / 1.40 / 1.60) yapılandırılabilir varsayılan olarak tanımlanmıştır.
- **Birebir Transkript Kanıtları:**
  - `2026-11-26` | `cpDOE1Y9S5o` | `[04:19]` | *KESİNLİKLE KADEMELİ ALIŞ... EVET SON KARARIM☺️🎯💯*  
    > "1 dolarla 1 dolar 1 cent, 1 dolar 2 cent yaklaşık aynıdır benim gözümde. Ama 1 dolar, 1 dolar 10, 1 dolar 20 cent bunlar bir kademe iki kademe üsttedir. O zaman diyorum ki biraz pahalandı, ben 100 adet alırdım ya 1 dolardan. Şimdi 90 adet alayım ya, yine mantıklı."
  - `2026-11-26` | `cpDOE1Y9S5o` | `[04:48]` | *KESİNLİKLE KADEMELİ ALIŞ... EVET SON KARARIM☺️🎯💯*  
    > "Diyorum ki 80 cent'e indi. Ben şimdi 100 adet değil 125 adet alabilirim. 130 adet alabilirim."
  - `2026-11-26` | `cpDOE1Y9S5o` | `[05:46]` | *KESİNLİKLE KADEMELİ ALIŞ... EVET SON KARARIM☺️🎯💯*  
    > "Diyelim ki ben 150 160 tane alabiliyorum, 80 cent'ten, 70 cent'ten, 50 cent'ten."

### `R-05-02` — Geniş ve Katmanlı Çeşitlendirme (Tek Hisse / Tek Sektör Yasağı)
- **Kategori / Uygulama Tipi:** `accumulation` / `rule_trigger` | **Durum:** `evolved`
- **Özet:** Tek hisseye veya tek sektöre odaklanılmaz; büyüme, temettü ve sürpriz küçük şirketler arasında sektör ve karakter çeşitlendirmesi yapılır. Hisseler eşit ağırlıklı olmak zorunda değildir; potansiyeline göre ağırlıklandırılır.
- **Parametreler:** `recommended_min_equities_for_direct_portfolio=20`, `lacin_personal_equity_count=138`, `require_multi_sector=True`, `equal_weight_required=False`, `single_equity_max_weight_default=0.10`
- **İstisnalar ve Bağlam:**
  - 100+ hisseyi takip edecek zaman/tecrübesi olmayan yatırımcılar doğrudan 100 hisse almak yerine fon sepeti kullanmalıdır.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta Laçin kendi portföyünde 138 hisse ('100'ün üzerinde hisse') bulunduğunu, standart örneklerde ise 20–30 hisseden bahsedildiğini söyler; tek hisse üst ağırlık limiti sayısal verilmediğinden motorda yapılandırılabilir %10 (0.10) yoğunlaşma uyarısı mühendislik normalleştirmesi olarak eklenmiştir.
- **Birebir Transkript Kanıtları:**
  - `2026-01-22` | `UiuOTMGMqBA` | `[04:29]` | *BORSADA YAYILMA (ÇEŞİTLENDİRME) STRATEJİSİ FAYDALI MI?*  
    > "1-2 hisse seçen andan şu anda 138 hissem var."
  - `2026-01-22` | `UiuOTMGMqBA` | `[07:20]` | *BORSADA YAYILMA (ÇEŞİTLENDİRME) STRATEJİSİ FAYDALI MI?*  
    > "Mesela benim 138 hissemin hepsi de eşit ağırlıklı değil. Yani, eee portföyümü 138'e böldüm, hepsini eşit de, eee, dağıttım şeklinde değil. Kendi içlerinde, kendi potansiyellerine göre ağırlıkları farklı, sektörleri farklı."
  - `2026-03-05` | `ystMcXgQncg` | `[04:32]` | *MUTLAKA İZLE: FİNANSAL ÖZGÜRLÜĞÜN FORMÜLÜNÜ VERİYORUM...*  
    > "Tek bir hisseden bahsetmiyorum, diyelim ki 20-30 tane hisseniz var, 600.000 dolar değerinde bir borsa portföyünüz var."
- **Kronolojik Evrim:**
  - `2026-01-22` (`UiuOTMGMqBA`): 1–2 hisseden başlayıp 138 hisselik geniş çeşitlendirmeye geçtiğini açıklar.
  - `2026-11-01` (`WvYLdMII54Y`): 100'ün üzerindeki hisseyi temettü + büyüme + sürpriz joker alt kategorilerine bölüp tane tane topladığını teyit eder.

### `R-05-03` — Stop-Loss / Kol Kesme Yerine Kademeli Toplama ve 'Ne Pazarlanmıyor?' Filtresi
- **Kategori / Uygulama Tipi:** `accumulation` / `advisory` | **Durum:** `active`
- **Özet:** Otomatik stop-loss emirleri kurumsal algoritmalar ve tahtacılar tarafından görülüp patlatıldığı için Avcı-Toplayıcı uzun vadeli stratejide otomatik zarar-kes uygulanmaz. Herkesin konuştuğu ve pazarlanan zirveler yerine kimsenin bakmadığı varlıklar toplanır.
- **Parametreler:** `auto_stop_loss_enabled=False`, `anti_hype_check_required=True`
- **İstisnalar ve Bağlam:**
  - Kısa vadeli trade yapan veya düşüş riskini psikolojik olarak kaldıramayan yatırımcılar kendi stratejilerine göre %5–%10 stop-loss kullanabilir; Laçin'in uzun vadeli stratejisinde kullanılmaz.
- **Sadeleştirme / Normalleştirme Notu:** Yok — kaynakta birebir böyle (stop-loss trade stratejisine aittir, uzun vadeli Avcı-Toplayıcı stratejide otomatik stop-loss kapalıdır).
- **Birebir Transkript Kanıtları:**
  - `2026-11-06` | `Sx7uAn9IC1E` | `[06:33]` | *STOP LOSS YANİ ZARAR KES NEDİR?*  
    > "Stop loss yapmayın demiyorum ama stop loss trade mantığına daha uygun bir şey. Eğer benim gibi topluyorsan onu sabırla stratejine uygun sen nasıl bir terminoloji kullanmak istersen onu onunla kendi kafanda şekillendir."
  - `2026-01-27` | `65AC6MFv-4Y` | `[00:43]` | *bedava tüyo isteyenlere bedava cevap...🫣😃😉*  
    > "Birincisi, bana ne pazarlanmıyor? İkincisi, bu pazarlananı ben bu fiyattan alırken bana birisi satmıyor mu bunu?"

## Karar Öncesi Psikoloji ve Disiplin Kontrol Soruları

1. Bu varlık şu anda herkese pazarlanan bir zirvede mi, yoksa kimsenin bakmadığı bir yatay/dip bölgesinde mi?
2. Fiyat hedef USD bandının üstündeyse lotumu azalttım mı, altındaysa kademeli artırdım mı?
3. Tek bir hisseye veya sektöre aşırı yoğunlaşıyor muyum?

## Bu Sütundaki En Yüksek İlgili Ana Videolar (Top 10)

| Tarih | Video ID | Süre | Ekran Notu | Başlık |
| :--- | :--- | ---: | ---: | :--- |
| `2026-01-22` | `UiuOTMGMqBA` | 648s | 0 | BORSADA YAYILMA (ÇEŞİTLENDİRME) STRATEJİSİ FAYDALI MI? |
| `2026-03-19` | `HME0qDzGbUU` | 899s | 0 | AVCI TOPLAYICI STRATEJİ 101 |
| `2026-11-06` | `Sx7uAn9IC1E` | 906s | 0 | STOP LOSS YANİ ZARAR KES NEDİR? |
| `2026-04-01` | `KdSI4lIfx3o` | 29s | 0 | 3 KURAL: ÇEŞİTLENDİR ÇEŞİTLENDİR ÇEŞİTLENDİR 😉 |
| `2026-01-27` | `65AC6MFv-4Y` | 64s | 0 | bedava tüyo isteyenlere bedava cevap...🫣😃😉 |
| `2026-04-18` | `3I6p4JIbhgo` | 711s | 0 | TOPLU PARA STRATEJİM... TOPLU PARA GELİNCE NE YAPARIM... |
| `2026-08-24` | `77VkmYW79Lo` | 655s | 0 | SEÇİM RALLİSİ OLUR MU... DİKKATLİ OLMAK LAZIM... |
| `2026-09-18` | `_WXQ394daO0` | 1283s | 0 | FON OLAYINDAN ALMAMIZ GEREKEN DERSLER...🤨😡😱 |
| `2026-03-21` | `hALvx5H0KAY` | 41s | 0 | NEDEN KALDIRAÇLI İŞLEMLER VAR... |
| `2026-03-25` | `GQ05ZC7EpVU` | 29s | 0 | TOPLU PARA GELDİ NE YAPALIM |
