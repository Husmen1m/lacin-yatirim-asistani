# Sütun 06 — Kademeli Satış, Sıfır Maliyet ve Sepetten Sepete Transfer

> **Kapsam:** 481 video (86,80 saat, `2025-12-25` → `2026-12-01`) | **Doğrudan Eşleşen Kural Sayısı:** 3 | **Kanıt Kaynağı:** [`rules/lacin-rules-v1.yaml`](../../rules/lacin-rules-v1.yaml)

## Özet ve İlke Çerçevesi

Almak kadar **olmuş meyveyi toplamak** da disipline bağlıdır. Reel USD hedef bölgesine (2x–3x–4x+) yaklaşıldığında tek seferde satıp 'sattım uçtu' veya 'satmadım düştü' stresi yaşamak yerine 4 yükselen kademede **%10, %15, %20 ve %25** (toplam **%70**) çıkış yapılır. Kalan **%30** hisse artık **sıfır maliyet + kâr ('hediyenin hediyesinin hediyesi')** olarak kalır. Satıştan gelen nakit harcanmaz, **Sepetten Sepete** ilkesiyle portföydeki en iskontolu/olmamış varlıklara aktarılır.

## Kanıtlı Kurallar

### `R-06-01` — 4 Kademeli Satış (%10 / %15 / %20 / %25 = %70 Çıkış, %30 Kalan)
- **Kategori / Uygulama Tipi:** `staged_sell` / `rule_trigger` | **Durum:** `active`
- **Özet:** Reel USD bazlı hedefe yaklaşıldığında (örn. 2x–3x–4x+) tek seferde satmak yerine 4 yükselen kademede toplam hisse adedinin %10, %15, %20 ve %25'i (toplam %70) boşaltılır; kalan %30 hisse sıfır maliyet artı kâr ('hediyenin hediyesinin hediyesi') olarak bırakılır.
- **Parametreler:** `tranche_ratios_of_initial_qty=['0.10', '0.15', '0.20', '0.25']`, `total_sold_ratio=0.70`, `retained_zero_cost_ratio=0.30`, `min_real_usd_multiple_trigger=2.0`, `classic_real_usd_multiple_target=3.0`
- **İstisnalar ve Bağlam:**
  - Yatırımcı kendi stratejisine göre 3x seviyesinde tek seferde 1/3 satarak ana parasını çıkarabilir ya da hedef sonunda %100 çıkış yapabilir.
  - Kademe aralıkları $3.01 gibi çok dar değil, hissenin dinamiğine uygun anlamlı basamaklar ($3.00, $3.25 vb.) olmalıdır.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta %10/%15/%20/%25 = %70 çıkış ve %30 bırakma birebir verilir. İlk kademenin başlama çarpanı videolarda hisseye göre 2x, 3x veya 4x hedeflerine yakın seviyeler olarak değiştiğinden motorda alt tetik 2.0x reel USD, klasik hedef 3.0x reel USD (ve hisse bazlı özelleştirilebilir kademe fiyatları) olarak parametrelendirilmiştir.
- **Birebir Transkript Kanıtları:**
  - `2026-11-29` | `d1efVLJydBY` | `[06:56]` | *KADEMELİ SATIŞ SEVİYELERİ... NASIL KADEMELİ SATALIM...🎯💯👍*  
    > "Tekrarlıyorum, dört kademe: 10, 15, 20, 25. Bunları toplarsanız %70. Elimizdeki hisse sayısının %70'ini bu dört kademeden boşaltmaya çalışıyorum."
  - `2026-11-29` | `d1efVLJydBY` | `[07:18]` | *KADEMELİ SATIŞ SEVİYELERİ... NASIL KADEMELİ SATALIM...🎯💯👍*  
    > "Böylelikle elimde hisse sayısı olarak %30'u kalmış oluyor. Tamamı sıfır maliyet artı üzerine beklediğimin de üzerinde bir kâr elde etmiş oluyorum."
  - `2026-02-26` | `15IpmFoEhnQ` | `[06:44]` | *DİKKATTTT! KADEMELİ SATIŞ NASIL YAPILIR (103).. UYARIYORUM.. ACELE ETME.. SAKIN ACELE ETME..*  
    > "Dolayısıyla 10 15 20 25 4 kademe ile yani %70'ini hedefe daha gelmeden ama hedefime yakın bir yerde hedeflediğim diyelim 3x hedeflemişim ya da 4x hedeflemişim ona yakın bir yerde kademe kademe yükselerek"

### `R-06-02` — Sıfır Maliyet Eşiği (Reel USD Anapara Geri Kazanımı)
- **Kategori / Uygulama Tipi:** `staged_sell` / `sizing_model` | **Durum:** `active`
- **Özet:** Kademeli veya kısmi satıştan elde edilen net reel USD tahsilat, pozisyonun %3 yıllık USD enflasyonuyla düzeltilmiş toplam reel USD maliyetine ulaştığında kalan hisseler 'sıfır maliyet' statüsüne geçer; bunun üstündeki kâr 'hediyenin hediyesi'dir.
- **Parametreler:** `zero_cost_uses_inflation_adjusted_usd=True`, `quick_zero_cost_sell_fraction_at_3x=0.3333`
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta nominal 3x örneğinde 1/3 satışla anaparanın çıkarılması basit pedagojik örnek olarak anlatılır; aynı zamanda diğer videolarda yıllık %3 dolar enflasyonu vurgulanır. Motor, kullanıcıyı yanıltmamak için hem nominal hem %3 USD enflasyon düzeltmeli reel sıfır maliyet eşiğini birlikte hesaplar ve esas eşik olarak reel USD maliyeti kullanır.
- **Birebir Transkript Kanıtları:**
  - `2026-01-21` | `NvsLl7iN2XY` | `[06:00]` | *SIFIR MALİYET NEDİR?*  
    > "O 3x yaptığında kendi stratejinize göre maliyetinizi çıkarabilirsiniz. Yani üçte birini satabilirsiniz hisselerin. Çünkü 3'e katladı ya 2,5 dolardan 7,5 dolara üçte birini satarsanız bütün maliyetinizi çıkardınız."
  - `2026-11-29` | `d1efVLJydBY` | `[08:00]` | *KADEMELİ SATIŞ SEVİYELERİ... NASIL KADEMELİ SATALIM...🎯💯👍*  
    > "Sıfır maliyetin üzerinde kârınızı elde ettiğinizde, bu hediyenin hediyesi oluyor. Sıfır maliyet artı kâr, artı geri kalan o %30 hisse, sayı olarak %30, hediyenin hediyesinin hediyesi."

### `R-06-03` — Sepetten Sepete Transfer (Olmuş Meyveden Olmamış Tohuma Aktarım)
- **Kategori / Uygulama Tipi:** `staged_sell` / `rule_trigger` | **Durum:** `active`
- **Özet:** Kademeli satışla realize edilen gelir tüketim harcamasına (lüks araba vb.) değil, portföy içinde henüz primlenmemiş/en iskontolu varlıklara veya fırsat fonuna/toprağa aktarılır.
- **Parametreler:** `prevent_consumption_leakage=True`, `rank_targets_by_discount_to_target_usd=True`
- **İstisnalar ve Bağlam:**
  - Finansal özgürlük aşamasına (300x) ulaşıldıktan sonra %4 çekim kuralı dahilinde yaşam giderleri karşılanabilir.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta 'olmuş meyveleri alıp olmamış meyvelerin üstüne aktarmak / sepetten sepete transfer' ilkesi nitel olarak verilir. Motorda aday hedef seçimi, izleme listesindeki en yüksek hedef-USD iskontosuna sahip varlıkların sıralanması şeklinde deterministik hale getirilmiştir.
- **Birebir Transkript Kanıtları:**
  - `2026-10-20` | `l0ZBge5zD2I` | `[06:58]` | *UYARIYORUM: AÇ BABA EKRANI, BÖYLE YATIRIMCILIK OLMAZ...😂🎯💯*  
    > "O hissenin de yatırım yapılacak, yani toplanacak zamanı var, olmuş meyveleri alıp olmamış meyvelerin üstüne aktaracak zamanı var."
  - `2026-09-14` | `ojNP0t3O6Aw` | `[06:17]` | *EN ÇOK NEREDE PARA KAZANDIM 💲💯📈*  
    > "primlerini yaptığında nakit olarak cebine çekmeyip kendi portföyünün üstüne aktarma yapıp"

## Karar Öncesi Psikoloji ve Disiplin Kontrol Soruları

1. Bu satış işlemi beni reel USD bazlı sıfır maliyet eşiğine yaklaştırıyor veya geçiriyor mu?
2. 4 kademeli (%10/%15/%20/%25) planı bozup panikle tamamını mı satıyorum?
3. Satıştan elde edilen nakdi tüketim harcaması yerine en iskontolu sepete/fırsat fonuna mı aktarıyorum?

## Bu Sütundaki En Yüksek İlgili Ana Videolar (Top 10)

| Tarih | Video ID | Süre | Ekran Notu | Başlık |
| :--- | :--- | ---: | ---: | :--- |
| `2026-01-21` | `NvsLl7iN2XY` | 703s | 0 | SIFIR MALİYET NEDİR? |
| `2026-02-26` | `15IpmFoEhnQ` | 893s | 0 | DİKKATTTT! KADEMELİ SATIŞ NASIL YAPILIR (103).. UYARIYORUM.. ACELE ETME.. SAKIN ACELE ETME.. |
| `2026-11-29` | `d1efVLJydBY` | 754s | 0 | KADEMELİ SATIŞ SEVİYELERİ... NASIL KADEMELİ SATALIM...🎯💯👍 |
| `2026-09-30` | `ZeuJmWi7DOM` | 631s | 0 | EN GÜZEL KONU: HEDİYENİN HEDİYESİNİN HEDİYESİ... 📈🎯💯 |
| `2026-02-03` | `E9TpeDifYOg` | 66s | 0 | karda oturmak mı zararda oturmak mı ... 🤫🤔🫣☺️😄🎉 |
| `2026-06-28` | `jqP74JMRaOo` | 712s | 2 | GERÇEK HAYATTAN DERS... KADEMELİ SATIŞ EĞİTİMİ... HER YATIRIMCI İZLEMELİ... |
| `2026-08-19` | `9KrQjXmuLto` | 59s | 0 | AKTAR BABA AKTAR 😉🎯💯 |
| `2026-09-09` | `8s1VByU6crM` | 707s | 0 | ELEŞTİREL BAKIŞ AÇISI... KENDİNE BİRAZ TATLI SERT OL🤭🫣😉 |
| `2026-02-22` | `0XKKgm9LM-Y` | 899s | 0 | KADEMELİ SATIŞ NASIL YAPILIR (101).. AMAN DİKKAT.. USTALAŞMAK İÇİN ÇOK ZAMAN GEREKLİ.. |
| `2026-08-19` | `TdedbSE9gt0` | 796s | 3 | PARAMIZI DOLAR BAZLI İKİYE KATLAYALIM-ÜCRETSİZ TEKNİK ANALİZ EĞİTİMİ |
