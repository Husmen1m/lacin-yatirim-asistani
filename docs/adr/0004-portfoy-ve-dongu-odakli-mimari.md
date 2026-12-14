# ADR 0004: Portföy ve Döngü Odaklı Tek-Binary Mimari (Yol A Sadeleştirmesi)

- **Tarih:** 2026-12-02
- **Durum:** Kabul edildi (ADR 0001 ve ADR 0002'yi korur; ilk taslaktaki ağır altyapı varsayımlarını sadeleştirir)
- **İlgili Belgeler:** [ADR 0001](0001-rust-ve-web.md), [ADR 0002](0002-llm-karar-vermez.md), [ADR 0003](0003-broker-adapter.md), [`docs/00-kapsam.md`](../00-kapsam.md), [`docs/api-contract.md`](../api-contract.md)

## Bağlam

Projenin ilk aşamasındaki genel mimari taslakları (`docs/01-mimari.md`, `docs/06-teknoloji.md`) potansiyel olarak yüksek frekanslı veri akışı, Docker Compose yığını (PostgreSQL + MinIO + ayrı Python servisi) ve aracı kurum köprüsü gereksinimlerini de kapsayacak şekilde geniş tasarlanmıştı.

Ancak 481 videonun tamamı çözümlenip [Master Playbook](../playbook/00-master-playbook.md) ve [`rules/lacin-rules-v1.yaml`](../../rules/lacin-rules-v1.yaml) çıkarıldığında sistemin gerçek doğası netleşti:
- Sistem **kısa vadeli / gün içi trader motoru değil**, **5–10+ yıllık, çoklu varlıklı (BIST, Fon, BES, Altın/Gümüş/Platin, Eurobond, Nakit/Yedek Akçe), dolar bazlı ve döngü odaklı kişisel portföy karar destek sistemidir**.
- Veri frekansı milisaniyelik değil **günlük/haftalık/aylık** kapanışlar ve manuel onaylı işlemlerdir.
- Kişisel kullanımda Docker/MinIO bakım yükü yerine **sıfır dış bağımlılıkla tek komutta çalışan, deterministik ve denetlenebilir** bir yerel sistem çok daha güvenilir ve sürdürülebilirdir.

## Karar

1. **Tek Binary Rust Sunucu + Gömülü SQLite:**
   - Uygulama katmanı tek bir Rust binary'si (`axum` + `tokio` + gömülü `SQLite` — WAL modu, yabancı anahtarlar aktif) olarak paketlenir.
   - Tüm SQL şeması standart ANSI/PostgreSQL uyumlu tipler (`TEXT` ondalık para alanları, ISO-8601 UTC tarih damgaları, `INTEGER` sıralı kimlikler) kullanır; ileride ihtiyaç duyulursa PostgreSQL'e veri kaybı olmadan geçilebilir.
2. **Saf, I/O'suz Deterministik Rust Çekirdeği:**
   - Çekirdek crate'ler (`domain`, `rules`, `ledger`, `engine`, `simulator`) **hiçbir şekilde `tokio`, `reqwest`, `sqlx`, dosya sistemi veya sistem saati çağrısı içermez** (`MarketClock` trait'i enjekte edilir).
   - Bu sayede tüm hesaplamalar (yıllık %3 USD enflasyon düzeltmeli reel maliyet, Avcı-Toplayıcı lot ölçekleme, 4 kademeli satış & Sıfır Maliyet, 9 fon tersine-düşüş dağıtımı, `XAU/XAG` & `XPT/XAU` alarmları, 300× FÖ ilerlemesi, backtest simülasyonu) `%100` deterministik ve tekrarlanabilirdir (replay-safe).
3. **Hafif Modern Web Arayüzü:**
   - İstemci tarafı [`docs/api-contract.md`](../api-contract.md) sözleşmesini tüketen hafif bir Web SPA (`SvelteKit + TypeScript` veya temiz modern SPA) olarak sunulur; tüm parasal ve oransal alanlar JSON üzerinden **ondalık string (`"1234.56"`)** olarak taşınır, IEEE-754 kayan nokta yuvarlama hatası sıfırlanır.
4. **Değişmeyen Mühendislik ve Güvenlik İlkeleri (Kırmızı Çizgiler):**
   - **LLM Karar Vermez (ADR 0002):** Al/sat sinyali, lot boyutu veya emir üretimi kesinlikle deterministik Rust kurallarına aittir.
   - **Para Alanlarında `f64` Yasağı:** Tüm parasal tutar, fiyat, kur, adet ve oran hesaplarında `rust_decimal::Decimal` zorunludur.
   - **Bellek ve Hata Güvenliği:** Tüm workspace'te `#![forbid(unsafe_code)]`; üretim kodunda `unwrap()` ve `expect()` kesinlikle yasaktır (`thiserror` ile tip güvenli hata yönetimi).
   - **Tek Doğru Kaynak Defter & Hash Zincirli Denetim:** `cash_ledger` + `fills` tek doğru kaynaktır (`positions` bunlardan türetilir). Her onaylı teklif, ret kararı ve işlem kaydı SHA-256 hash zincirli `audit_log` tablosuna eklenir (`prev_hash` → `entry_hash`).
   - **Her Emir Manuel Onaylıdır:** Otomatik broker emir iletimi yoktur; her teklif kartı tetiklenen kural ID'si, Playbook alıntısı ve psikoloji kontrol sorularıyla kullanıcının açık onayına sunulur.

## Sonuçlar

- **Artıları:** Docker/MinIO olmadan Windows/Linux/macOS'ta anında kurulum ve yedekleme (tek SQLite dosyası + TOML yapılandırma); `%100` deterministik test ve replay; sıfır `f64` kuruş sapması; tam denetim izi.
- **Takaslar:** Eşzamanlı çok kullanıcılı yazma ölçeği SQLite ile sınırlıdır (tek kullanıcılı kişisel yatırım asistanı için fazlasıyla yeterlidir; PostgreSQL uyumlu şema geçiş yolunu açık tutar).
