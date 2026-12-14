# 04 — BIST: Veri, Emir ve Gerçekçilik

> Bu doküman mimarinin en "gerçek dünya" kısmıdır. Buradaki kısıtlar yüzünden `broker` katmanı adapter olarak tasarlanmıştır.

---

## 1. BIST bireysel emir API'si gerçeği

BIST'te bireysel yatırımcı için **herkese açık, self-servis bir emir API'si yoktur.** Mevcut yollar:

| Yol | Kimler için | Not |
|-----|-------------|-----|
| Aracı kurumun kendi API'si | Kuruma göre değişir | Genelde kurumsal/özel onay; bazı kurumlar bireysele sınırlı açar |
| FIX 4.4 / DMA | Kurumsal, yüksek hacim | Kurum sözleşmesi, teknik onboarding, maliyet |
| Matriks / Foreks terminal API'leri | Terminal aboneleri | Lisans + kurum entegrasyonu; terminal bağımlılığı |
| MetaTrader 5 (VİOP/FX) | Kaldıraçlı işlemler | BIST pay için uygun değil; Rust istemcisi yok |
| **Manuel yürütme** | Herkes | Sistem fiş üretir, sen kurum uygulamasından girersin |

**Sonuç:** `Broker` trait'i ve **ManualAdapter** bir "geçici çözüm" değil, kalıcı ve birinci sınıf bir yoldur. Kodun geri kalanı hangi adapter'ın bağlı olduğunu bilmez.

### Adapter arayüzü

```rust
#[async_trait]
pub trait Broker: Send + Sync {
    fn name(&self) -> &'static str;
    fn capabilities(&self) -> Capabilities; // market_order, limit_order, partial_fill, cancel...

    async fn submit(&self, intent: &OrderIntent, idem: IdempotencyKey) -> Result<SubmitAck>;
    async fn cancel(&self, broker_order_id: &str) -> Result<()>;
    async fn status(&self, broker_order_id: &str) -> Result<OrderStatus>;
    async fn open_orders(&self) -> Result<Vec<OrderStatus>>;
    async fn positions(&self) -> Result<Vec<BrokerPosition>>;
    async fn statement(&self, day: NaiveDate) -> Result<Statement>;
}
```

`ManualAdapter`:
- `submit` → DB'ye `AWAITING_MANUAL` yazar, arayüzde fiş gösterir, Telegram'a bildirir.
- Sen işlemi yaptıktan sonra arayüzden "gerçekleşti: fiyat/lot" girersin veya ekstre import edersin.
- `status` → manuel işaretlenen durum.
- Bu adapter'da bile **defter ve mutabakat aynı şekilde çalışır.** Otomasyon eksikliği muhasebe eksikliği değildir.

---

## 2. Veri kaynakları

Aşağıdakiler başlangıç araştırması içindir; **lisans ve erişim koşullarını kendin doğrula.**

| Kaynak | İçerik | Artı | Eksi |
|--------|--------|------|------|
| BIST DataStore / resmî veri | Resmî fiyat, takvim | Otoriter | Ücretli, kurumsal odaklı |
| Matriks / Foreks | Gerçek zamanlı + tarihsel | Zengin, yaygın | Lisanslı, terminal bağımlı |
| Aracı kurum web servisleri | Fiyat, portföy, ekstre | Kurumla uyumlu | Kuruma özel, dokümantasyon zayıf |
| İş Yatırım web uçları | Fiyat, temettü, endeks | Erişimi kolay | **Resmî değil**, değişebilir; üretimde tek kaynak yapma |
| Yahoo Finance (`.IS`) | Günlük bar | Ücretsiz | Gecikmeli, düzeltme hataları, Türkiye'de zaman zaman eksik |
| KAP | Bildirimler, finansallar | Resmî açıklama | Fiyat verisi değil |
| TCMB EVDS | Makro (faiz, kur, enflasyon) | Resmî, API var | Piyasa fiyatı değil |
| MKK | Kurumsal aksiyonlar | Otoriter | Erişim süreçleri |

### Önerilen yaklaşım
1. **Fiyat için iki bağımsız kaynak** kullan (örn. birincil = lisanslı/terminal, ikincil = ücretsiz). Günlük kapanışlarda fark > %0.5 ise **alarm**, işlem yapma.
2. **Ham veriyi değiştirmeden sakla.** Normalize et, ama asla üzerine yazma. `raw/YYYY/MM/DD/source/symbol.json`.
3. Her bar satırında `source` ve `ingested_at` olsun.
4. **Düzeltilmiş (adjusted) ve düzeltilmemiş** seriyi ayrı tut. Strateji hangisini kullandığını açıkça belirtsin.

### Veri kalite kontrolleri (otomatik)
- Eksik seans günü (takvime göre).
- `high < max(open, close)` veya `low > min(open, close)`.
- Negatif/sıfır fiyat, negatif hacim.
- Ardışık aynı kapanış (askıya alınmış hisse olabilir).
- Tek günde > %20 hareket (tavan/taban dışında ise şüpheli; bölünme kontrolü).
- Bölünme/bedelsiz sonrası fiyat sıçraması eşleşmesi.
- Hacim = 0 olan günlerde işlem sinyali üretme.

### Kurumsal aksiyonlar
BIST'te sık görülür ve backtest'i sessizce bozar:
- Bedelsiz / bedelli sermaye artırımı → fiyat ve lot düzeltmesi.
- Temettü → fiyat düzeltmesi (adjusted close).
- Bölünme / birleşme, pay geri alımı.
- Endeks değişiklikleri (evren seçiminde survivorship bias!).

**Kural:** Strateji, düzeltilmiş seri kullanıyorsa pozisyon lotunu da düzeltilmiş bazda tutmalı; gerçek emirde güncel lot geçerli. Bu ikisini karıştırmak en yaygın hatadır.

---

## 3. Piyasa mikro yapısı — simülasyonda olması gerekenler

| Konu | Backtest'e etkisi | Nasıl modellenir |
|------|-------------------|------------------|
| Seans saatleri / müzayede | Emir geçerliliği | `market_calendar` + `MarketClock` |
| Tavan / taban | Alınamayan/satılamayan emir | Fiyat limiti dışındaki emri reddet; kilitle `UNFILLED` |
| Tick size (fiyat adımı) | Geçersiz fiyat | Enstrüman bazlı tablo, fiyatı adıma oturt |
| Lot size | Geçersiz miktar | Tam sayı lot, aşağı yuvarla |
| Kısmi dolum | Gerçekçi PnL | Bar hacminin bir kısmı kadar doldur |
| Kayma (slippage) | Getiriyi şişiren en büyük etken | Sabit bps + hacim bazlı ek; muhafazakâr seç |
| Komisyon + BSMV | Toplam maliyet | Kuruma özel oran, işlem başına minimum |
| Takas (T+2) | Nakit kullanılabilirliği | Alımda nakit rezervi; satışta T+2 sonrası kullanılabilir bakiye |
| Askıya alma (brüt takas, VBTS) | İşlem yapılamaz | Enstrüman bazlı `tradeable` bayrağı |
| Likidite | Büyük emir piyasayı kaydırır | Günlük hacim limiti |

> Seans saatleri, tavan/taban oranları ve tedbir kuralları **mevzuatla değişir**. Bunları koda gömme; `config/` + `instruments` tablosundan oku ve güncelleme tarihini kaydet.

---

## 4. Backtest gerçekçilik kuralları

1. **No look-ahead:** Karar, bar kapandıktan sonra verilir; emir en erken sonraki barın açılışında.
2. **No survivorship bias:** Evren, o tarihte işlem gören hisselerden oluşur; sonradan çıkan/çıkarılan hisseler dahil.
3. **Point-in-time veri:** O gün bilinmeyen bilgi (sonradan açıklanan bilanço) kullanılmaz.
4. **Maliyetler her zaman açık.** Maliyetsiz backtest sonucu raporlanmaz.
5. **Parametre seçimi in-sample'da.** Out-of-sample'a dokunulmaz; dokunulursa o artık in-sample'dır.
6. **Walk-forward** tercih edilir; tek seferlik bölme yanıltıcıdır.
7. **İşlem sayısı azsa** istatistiksel güven yoktur (örn. < 30 işlem → sonuç "kanıt" değil, "gözlem").
8. **Kıyas zorunlu:** XU100/XU030. Endeksi geçemeyen aktif yönetim, maliyet sonrası değer üretmiyordur.
9. **Rejim analizi:** Boğa/ayı/yatay dönemlerde ayrı sonuç göster.
10. **Aşırı işlem cezası:** turnover ve vergi/maliyet etkisi raporda görünür.

### Rapor formatı (minimum)
```
Strateji: <ad> <versiyon>   Dönem: 2021-01-01 → 2025-12-31
Kıyas: XU100
Getiri (maliyet sonrası): %X   Kıyas: %Y   Fark: %Z
CAGR / MaxDD / Sharpe / Sortino / Calmar
İşlem sayısı / turnover / ortalama tutma süresi
Maliyet dağılımı: komisyon, BSMV, kayma
Rejim tablosu: boğa / ayı / yatay
Parametre duyarlılığı: ±%20 komşulukta kararlılık
Uyarılar: <düşük işlem sayısı, tek döneme bağımlılık, ...>
```

---

## 5. Operasyonel takvim (örnek)

| Zaman | Job | Not |
|-------|-----|-----|
| Seans öncesi | `pre_open` | Veri tazele, açık emirleri kontrol et, planları hazırla |
| Seans içi (ops.) | `intraday_scan` | Sadece gün içi stratejiler varsa |
| Kapanış sonrası | `close_ingest` | Kapanış barları, sinyaller, planlar |
| Akşam | `notify` | Onay bekleyen planlar özeti |
| Gece | `reconcile` | Ekstre ↔ defter, rapor, yedek |
| Hafta sonu | `weekly` | Performans, sapma, veri kalitesi, maliyet |

Kesinti durumunda: job kaçırılırsa **telafi çalışması** yapılır ama geçmiş bir sinyal için **geçmiş fiyattan** işlem yapılmaz. Kaçırılan fırsat, yanlış işlemden iyidir.
