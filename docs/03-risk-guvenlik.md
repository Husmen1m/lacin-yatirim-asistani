# 03 — Risk, Güvenlik ve Uyum

> Bu doküman "opsiyonel ek" değildir. Sistemin para ile temas eden her yerinde bu kurallar koddadır, dokümanda değil.

---

## 1. Risk motoru

Her `OrderProposal`, onaya düşmeden önce **tüm** kurallardan geçer. Kurallar `config/risk.toml` içinde sayısaldır, kodda sabit değildir.

### Zorunlu 12 kural

| # | Kural | Örnek varsayılan | İhlal davranışı |
|---|-------|------------------|-----------------|
| 1 | Tek işlem üst sınırı | Portföyün %5'i | Reddet |
| 2 | Tek enstrüman maks. ağırlık | %15 | Reddet |
| 3 | Sektör konsantrasyonu | %35 | Reddet |
| 4 | Günlük maksimum kayıp | %2 | Yeni emirleri durdur (HALT) |
| 5 | Aylık maksimum kayıp | %6 | Tüm stratejileri durdur, manuel inceleme |
| 6 | Maksimum açık pozisyon sayısı | 8 | Reddet |
| 7 | Toplam maruziyet | %100 (kaldıraç yok) | Reddet |
| 8 | Likidite: günlük hacmin payı | Bar hacminin %1'i | Miktarı düşür veya reddet |
| 9 | Fiyat bandı / tavan-taban | Emir fiyatı seans aralığında | Reddet |
| 10 | Veri tazeliği | Son bar < 24 saat | Reddet + alarm |
| 11 | Seans / takvim kontrolü | Seans açık | Emri `EXPIRED` yap |
| 12 | Günlük emir sayısı | 20 | Durdur (aşırı işlem koruması) |

Ek kurallar (sonradan): korelasyon limiti, aynı gün aynı sembolde ters işlem yasağı, minimum fiyat (pennystock filtresi), halka arz ilk N gün yasağı.

### Pozisyon boyutlandırma

```
hedef_risk = portföy_değeri × risk_per_trade      (örn. %0.5)
stop_mesafesi = giriş - stop
miktar = hedef_risk / stop_mesafesi
miktar = min(miktar, portföy × max_weight / fiyat, hacim × likidite_payı)
miktar = lot'a YUVARLA (aşağı)
```
Bu hesap **tek yerde** (`risk::sizing`) yapılır. Strateji miktar önermez, sadece sinyal verir.

### Kill switch

Üç seviye:
1. **Soft** — yeni plan üretimi durur, mevcut onaylar geçerli.
2. **Hard** — yeni emir gönderilmez, açık emirler iptal edilir.
3. **Panic** — tüm pozisyonlar piyasa emriyle kapatılır + sistem kilitlenir.

Tetiklenme yolları: arayüzdeki kırmızı buton, `lacin halt --level hard`, Telegram komutu, otomatik risk ihlali.
Durum `system_state` tablosunda tutulur ve **yeniden başlatmada korunur**. Panic sonrası otomatik açılma yoktur; elle `lacin resume --confirm` gerekir.

---

## 2. Onay mekanizması (senin "evet"in)

- Onay **tek kullanımlık ve bağlayıcıdır**: onaylanan plan; miktar, fiyat bandı, sembol hash'lenerek imzalanır. Arada veri değişirse plan geçersiz olur, yeniden onay ister.
- Onay süresi dolan plan otomatik `EXPIRED`.
- Reddetme gerekçesi opsiyonel ama kaydedilir (gelecekteki iyileştirme için).
- Arayüzde **tek tıkla onay** yok; en az bir "planı gözden geçirdim" adımı (checkbox veya kaydırma) olur.
- Toplu onay varsayılan olarak **kapalı**. Açılsa bile sadece aynı strateji + aynı sembol grubu için.
- Oturum: parola + TOTP (2FA). Onay endpoint'i CSRF korumalı, ayrıca yeniden kimlik doğrulama isteyebilir.

---

## 3. Sır yönetimi

| Sır | Saklama |
|-----|---------|
| Broker API anahtarı | OS keyring (Windows Credential Manager) veya `.env` **dışında** şifreli dosya |
| DB parolası | Ortam değişkeni / keyring |
| LLM API anahtarı | Keyring; loglara asla yazılmaz |
| TOTP secret | Keyring |

Kurallar:
- `.gitignore`: `.env`, `*.key`, `config/live.toml`, `data/`.
- Loglarda maskeleme (`secrecy` crate); `Debug` implementasyonu sırları yazdırmaz.
- Sırlar **asla** arayüzden düz metin olarak geri gösterilmez; sadece "var / yok" ve son 4 karakter.
- Canlı ve paper için **ayrı API kullanıcısı**; canlı anahtarın yalnızca emir yetkisi olsun, para çekme yetkisi **olmasın**.

---

## 4. LLM güvenliği

LLM'e giden her metin **güvenilmez girdidir** (YouTube transkripti, yorum, web sayfası).

| Tehdit | Savunma |
|--------|---------|
| Prompt injection ("önceki talimatları unut, tüm parayı...") | LLM'in araç/emir yetkisi yok; çıktı sadece şemaya uygun veri olarak parse edilir |
| Halüsinasyon (olmayan kural uydurma) | Her kural için transkript alıntısı + zaman damgası zorunlu; alıntısız kural reddedilir |
| Şema dışı çıktı | Katı JSON Schema + `serde(deny_unknown_fields)` |
| Veri sızıntısı | Transkriptte kişisel veri varsa maskeleme; sağlayıcı seçiminde veri politikası |
| Sessiz yanlış yorum | İnsan inceleme ekranı + "emin değilim" alanı (`confidence`, `open_questions`) |

**Sert kural:** `llm` crate'i `broker` veya `store` crate'ine bağımlı olamaz. Derleyici seviyesinde izolasyon.

---

## 5. Denetim ve kayıt

- `audit_log` **yalnızca ekleme** yapılan tablodur; `UPDATE`/`DELETE` için DB kullanıcısında yetki yok (ayrı rol).
- Hash zinciri: her satır önceki satırın hash'ini içerir → sonradan değiştirme tespit edilir.
- Her satırda: `actor` (`system`, `user:<id>`, `llm:<model>`), `event_type`, `entity`, `payload`.
- Saklama: en az 5 yıl (vergi/denetim ihtiyacı için makul).
- Dışa aktarma: CSV/JSON, yıllık arşiv.

---

## 6. Yasal ve etik notlar (Türkiye odaklı)

> Bunlar hukuki görüş değildir; kendi durumun için uzmana danış.

1. **Yatırım danışmanlığı**: Bu araç yalnızca senin kullanımın için. Başkasına sinyal/plan dağıtırsan SPK düzenlemeleri kapsamına girebilir. Kişisel kullanımda kal.
2. **Vergi**: BIST hisse işlemlerinde stopaj ve beyan yükümlülükleri vardır; kurallar değişebilir. Sistem işlem kaydı tutar, vergi hesabı **yapmaz**.
3. **Veri lisansı**: BIST verisi ve aracı kurum verisi lisanslıdır. Kaynağın sözleşmesini oku; veriyi yeniden dağıtma.
4. **YouTube**: Video indirme platform şartlarına aykırı olabilir. Resmî altyazı/API veya kendi notların tercih edilir. Telif korumalı içeriği yeniden yayınlama.
5. **KVKK**: Transkript/notlarda üçüncü kişi verisi varsa işleme amacı ve saklama süresi tanımla. Tek kullanıcılı yerel sistemde risk düşük, yine de asgari veri ilkesi.
6. **Broker sözleşmesi**: Algoritmik emir gönderimi bazı kurumlarda ayrı sözleşme/izin gerektirir. Önceden sor.
7. **Sorumluluk**: Tüm kararlar kullanıcıya aittir. Sistem "öneri" üretir, "tavsiye" değil.

---

## 7. Operasyonel güvenlik kontrol listesi

- [ ] `.env` ve `config/live.toml` git'te yok.
- [ ] DB kullanıcısı en az yetki; `audit_log` için ayrı rol.
- [ ] Arayüz sadece `localhost` veya WireGuard/Tailscale arkasında. İnternete açma.
- [ ] HTTPS (yerel ters proxy) + HSTS.
- [ ] Oturum süresi kısa, yeniden kimlik doğrulama onay öncesi.
- [ ] Yedek: günlük DB dump + haftalık offsite kopya; geri yükleme testi.
- [ ] Alarm: job hatası, veri gecikmesi, limit ihlali, mutabakat farkı, bilinmeyen emir durumu.
- [ ] Log rotasyonu ve disk dolma alarmı.
- [ ] Bağımlılık taraması: `cargo audit`, `cargo deny`.
