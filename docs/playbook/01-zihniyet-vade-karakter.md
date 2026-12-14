# Sütun 01 — Zihniyet, Vade ve Yatırımcı Karakteri

> **Kapsam:** 481 video (86,80 saat, `2025-12-25` → `2026-12-01`) | **Doğrudan Eşleşen Kural Sayısı:** 3 | **Kanıt Kaynağı:** [`rules/lacin-rules-v1.yaml`](../../rules/lacin-rules-v1.yaml)

## Özet ve İlke Çerçevesi

Laçin Arıkan sisteminin temel direği teknik indikatörler değil **yatırımcı psikolojisi**dir. Tüm 481 videoda tekrarlanan ana eksen üç faktörün tutarlılığıdır: **Vade**, **Portföy Stratejisi** ve **Yatırımcı Karakteri**. Kısa vadeli al-sat (day trade) %97 kaybetme oranıyla reddedilir; kredili/kaldıraçlı işlemler ve tek seviyeden büyük sermaye girişi 'kaybetmenin kuralı' sayılır.

## Kanıtlı Kurallar

### `R-01-01` — Üç Temel Faktör: Vade, Portföy Stratejisi ve Yatırımcı Karakteri
- **Kategori / Uygulama Tipi:** `mindset` / `checklist` | **Durum:** `active`
- **Özet:** Her yatırım kararından önce yatırımcının kendi vadesi, portföy stratejisi ve yatırımcı karakteri netleştirilmelidir; başkasının stratejisi kopyalanmaz.
- **Parametreler:** `core_factors=['vade', 'portfoy_stratejisi', 'yatirimci_karakteri']`, `default_horizon_years=5`, `personal_vision_min_years=10`
- **İstisnalar ve Bağlam:**
  - Bazı yatırımcılar için 6 ay, 1 yıl veya 3 yıllık vade tercih edilebilir; grafik zaman aralığı buna göre seçilir.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta uzun vade genel toplum için en az 5 yıl, Laçin'in kendi strateji/grafik odağı için 5 yıl (bazen 5 yıldan biraz kısa olsa da 5 yıla yuvarlanarak) ve kişisel uzun vadeli vizyon/BES için en az 10 yıl olarak geçer. Varsayılan karar ufku 5 yıl, uzun vadeli vizyon 10 yıl şeklinde iki ayrı parametre olarak korunmuştur.
- **Birebir Transkript Kanıtları:**
  - `2026-08-11` | `AHeHDNAjMsc` | `[01:00]` | *NEREDEN TOPLAMAM NEREDEN TOPLARIM-ÜCRETSİZ TEKNİK ANALİZ EĞİTİMİ*  
    > "Üç tane önemli faktör var: Vade, portföy stratejisi ve yatırımcı karakteri size özel olmalı."
  - `2026-11-20` | `aCznHEgZwGI` | `[04:09]` | *VADEM 5 YIL NE DEMEK... 🎯💯😉*  
    > "Benimki 5 yıl. 5 yıldan biraz kısa ama ben onu 5 yıla yuvarlıyorum. Diyorum ki 5 yıllık sürede ben buradan para çekmeyeceğim."
  - `2026-01-08` | `aQpD314TOog` | `[11:24]` | *İNSAN KENDİNE NASIL YATIRIM YAPAR?*  
    > "Orta ve uzun vadede minimum 5, bence kişisel olarak minimum 10 yıllık bir vizyonumuz varsa, projeksiyonumuz varsa o zaman umudunuz ve bir stratejiniz olabiliyor."

### `R-01-02` — Psikolojinin Baskınlığı (%90–%95+) ve Esnek Psikoloji
- **Kategori / Uygulama Tipi:** `mindset` / `checklist` | **Durum:** `active`
- **Özet:** Yatırım ve harcama kararlarının %90–%95'inden fazlası duygusaldır; 'çelik gibi sinirler' yerine psikolojiyi bozmayacak pozisyon boyutu ve kademeli disiplin gerekir.
- **Parametreler:** `emotional_decision_ratio_min=0.90`, `emotional_decision_ratio_high=0.95`, `day_trade_loser_ratio=0.97`
- **İstisnalar ve Bağlam:**
  - Duygusal etki tamamen sıfırlanamaz; hedef rasyonellik iddiası değil, kumarbaz psikolojisine girmeyi önleyen sistem kurmaktır.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta duygusal karar oranı bir videoda 'en az %90', bir diğerinde '%95'lerin üzerinde', başka bir videoda 'neredeyse tamamı psikoloji' olarak ifade edilir. Tek sayıya indirgenmeyip alt sınır 0.90 ve üst referans 0.95 birlikte saklanmıştır.
- **Birebir Transkript Kanıtları:**
  - `2026-01-17` | `5d6b-8GLCBM` | `[01:17]` | *YAPABİLİR OLMA HATASI NEDİR?*  
    > "Çünkü kararlarımızın neredeyse tamamı, bu ölçülmüş bir şey ve defalarca ölçülmüş bir şey, en az %90'ı tamamen duygusal kararlar."
  - `2026-01-18` | `nMgIgu5KygA` | `[01:01]` | *ARABA ALIMI NEDEN ÇOK BÜYÜK BİR HATA?*  
    > "Birçok kararımızda yatırımla ilgili ve harcamayla ilgili aslında kararımızı çok büyük oranda yani %95'lerin üzerinde duygusal olarak veriyoruz kararımızı."
  - `2026-11-24` | `q1vrRK7KLTg` | `[06:48]` | *WINDOW DRESSING VİTRİN DÜZENLEMESİ NEDİR...*  
    > "%97 para kaybediyorlar. Geri kalan %3 de böyle inanılmaz paralar kazanmıyorlar."

### `R-01-03` — Kaybetmenin Kuralı: Tek Seferde ve Tek Varlığa Büyük Para Basma Yasağı
- **Kategori / Uygulama Tipi:** `mindset` / `hard_guard` | **Durum:** `active`
- **Özet:** Tek bir varlığa tek bir fiyat seviyesinden büyük sermaye koymak, kredili veya kaldıraçlı işlem yapmak kesin yasaktır.
- **Parametreler:** `allow_leverage=False`, `allow_margin_credit=False`, `allow_single_lump_sum_entry=False`
- **İstisnalar ve Bağlam:**
  - Yatırımcı kendi riskini kaldırmak şartıyla spekülatif/kumar dürtüsünü köreltmek için masanın üstünde yaksa kendisini yok etmeyecek çok küçük bir pay (%1–%5 veya binde 1) ayırabilir.
- **Sadeleştirme / Normalleştirme Notu:** Yok — kaynakta birebir böyle (kredili/kaldıraçlı işlem ve tek seviyeden büyük giriş kesin reddedilir).
- **Birebir Transkript Kanıtları:**
  - `2026-03-09` | `NPnlfLX-vwg` | `[00:00]` | *KAYBETMENİN KURALI! HER YATIRIMCI MUTLAKA BİLMELİ..*  
    > "Kaybetmenin kuralı, yatırımda tek bir şeye çok büyük miktarda parayı tek bir zamanda basmak."
  - `2026-02-26` | `La5uH6-E8yA` | `[00:20]` | *DİKKAT! YATIRIMDA VE BORSADA MUTLAKA BU 3 FAKTÖRÜ DENEYİMLEYEREK NET BELİRLEMEK LAZIM... 😉🤔🤫*  
    > "ama büyük hatalardan da kaçınarak, kredili işlem, kaldıraçlı işlem gibi onlardan kaçınarak, bunları sadece oturtarak, sabırla bazı şeyleri tekrarlayarak inanılmaz yerlere ulaşılabilir."

## Karar Öncesi Psikoloji ve Disiplin Kontrol Soruları

1. Bu işlem benim belirlediğim 5+ yıllık vademe ve portföy stratejime gerçekten uyuyor mu?
2. Fiyat %30–%50 düştüğünde uykumu kaçırmayacak, kumarbaz psikolojisine sokmayacak büyüklükte mi?
3. FOMO veya sosyal medya gürültüsüyle mi hareket ediyorum, yoksa önceden yazdığım plana mı uyuyorum?

## Bu Sütundaki En Yüksek İlgili Ana Videolar (Top 10)

| Tarih | Video ID | Süre | Ekran Notu | Başlık |
| :--- | :--- | ---: | ---: | :--- |
| `2026-07-14` | `npasrvvPkYc` | 633s | 0 | YATIRIMCI PSİKOLOJİSİ 102...FİNANSAL ÖZGÜRLÜK İÇİN ADIM ADIM YATIRIM... |
| `2026-02-09` | `Qq26PLbQpPE` | 695s | 0 | UYARIYORUM! BORSADA PSİKOLOJİNİN ÖNEMİ %80 DENİYOR. YALAN! BORSADA PSİKOLOJİNİN ÖNEMİ NEDİR? |
| `2026-04-29` | `BziX2OZJKSs` | 731s | 0 | HEP HAKLI OLMAK !!! ÇOK BÜYÜK HATA!!! |
| `2026-02-15` | `da-TW9mDEIg` | 892s | 0 | BORSAYA BUNU BİLMEDEN GİRME SAKIN.. |
| `2026-02-14` | `T_E5FfqRY5s` | 832s | 0 | SAKIN !!!! BUNU BİLMEDEN YATIRIM YAPMAYIN.. DÖNGÜLER (CYCLES) NEDİR? BİZE BU DÖNGÜLER NE ANLATIYOR? |
| `2026-07-03` | `V0N_hE5AO_E` | 796s | 0 | GÜÇLÜ YATIRIMCI KARAKTERİ... |
| `2026-10-07` | `z1wc7ceSlj4` | 742s | 0 | İDDİALIYIM: SENİN EN BÜYÜK HATAN NE.. NASIL TUTTURDUM... |
| `2026-04-28` | `rD0pmQ6ZYr0` | 792s | 0 | MUTLAKA İZLE: KISA VADE NEYE BENZER; UZUN VADE NEYE BENZER... |
| `2026-11-19` | `dNxoXsQXBI0` | 887s | 0 | ÇOK DİKKAT ET...FOMO BİZE POMPALANIYOR.. |
| `2026-05-17` | `KHugKljw44A` | 831s | 0 | DAHA AZ MÜMKÜN😉🫣😊 |
