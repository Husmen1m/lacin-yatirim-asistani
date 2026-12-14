# 06 — Teknoloji Seçimleri ve Uygulama Detayları

## 1. Workspace

```toml
# Cargo.toml (kök)
[workspace]
resolver = "2"
members = [
  "crates/domain",
  "crates/strategy",
  "crates/risk",
  "crates/backtest",
  "crates/data",
  "crates/broker",
  "crates/llm",
  "crates/store",
  "crates/orchestrator",
  "crates/api",
  "crates/app",
]

[workspace.package]
edition = "2021"
rust-version = "1.78"
license = "MIT"

[workspace.lints.rust]
unsafe_code = "forbid"
[workspace.lints.clippy]
unwrap_used = "deny"          # üretim kodunda panic yok
expect_used = "deny"
```

### Bağımlılık disiplini
- `domain` **sıfır** harici bağımlılığa yakın olmalı: `serde`, `rust_decimal`, `chrono`, `thiserror`, `uuid`.
- `domain/risk/strategy/backtest` içinde `tokio`, `reqwest`, `sqlx` **yasak**. CI'da `cargo tree` ile kontrol et.
- Sürümleri `Cargo.lock` ile sabitle; `cargo update` bilinçli ve test sonrası.

---

## 2. Kütüphaneler

| İhtiyaç | Crate | Not |
|---------|-------|-----|
| Web framework | `axum` + `tower` | Tokio ekosistemiyle uyumlu, hafif |
| Async runtime | `tokio` | Tek runtime |
| DB | `sqlx` (Postgres, compile-time checked) | `sqlx prepare` CI'da |
| Para | `rust_decimal` + `rust_decimal_macros` | `f64` yasak |
| Zaman | `chrono`, `chrono-tz` | DB'de UTC, gösterimde İstanbul |
| Serde | `serde`, `serde_json`, `serde_yaml` | Spec dosyaları |
| HTTP istemci | `reqwest` (rustls) | TLS için OpenSSL derleme derdi yok |
| Log/metrik | `tracing`, `tracing-subscriber`, `metrics` + `metrics-exporter-prometheus` | Yapılandırılmış log |
| Hata | `thiserror` (kütüphane), `anyhow` (yalnızca binary) | |
| Kimlik | `argon2`, `jsonwebtoken`, `totp-rs` | Parola + 2FA |
| Sır | `secrecy`, `keyring` | Loglarda maskeleme |
| Doğrulama | `validator` veya elle | API DTO'ları |
| Tablo/analiz | `polars` (yalnızca backtest/research) | Canlı karar yolunda kullanma |
| İstatistik | `statrs` | Sharpe, dağılım |
| Test | `proptest`, `insta` (snapshot), `wiremock` | |
| CLI | `clap` | `lacin` binary |
| Bildirim | `teloxide` (Telegram) | Opsiyonel |

> Kütüphane sayısını düşük tut. Her yeni bağımlılık, `cargo audit` yükü ve bakım borcudur.

---

## 3. Arayüz

### Öneri: **SvelteKit + TypeScript + Tailwind**
- Hızlı geliştirme, küçük bundle, iyi mobil deneyim.
- Grafik: TradingView Lightweight Charts (ücretsiz, hafif) veya `echarts`.
- Durum: Svelte stores; sunucu durumu için `@tanstack/svelte-query`.
- Canlı akış: SSE (WebSocket'ten basit ve yeterli).

### Alternatif: **Leptos / Dioxus (tam Rust)**
- Tek dil, paylaşılan tipler (`domain` DTO'ları doğrudan).
- Dezavantaj: ekosistem ve işe alınabilirlik; UI geliştirme hızı daha yavaş.
- Rust'ta kalmak senin için önemliyse Leptos + `axum` iyi bir ikili.

**Karar:** Hız ve arayüz kalitesi öncelikliyse SvelteKit; "tek dil" ilkesi öncelikliyse Leptos. İkisi de aynı API'yi tüketir, karar geri alınabilir.

### Ekranlar (MVP sırası)
1. **Bugün**: onay bekleyen planlar, açık pozisyonlar, PnL, sistem durumu + kill switch.
2. **Plan detayı**: gerekçe, tetiklenen kurallar, boyut hesabı, risk kontrolleri, onay/red.
3. **Portföy**: pozisyonlar, nakit, işlem geçmişi, mutabakat durumu.
4. **Stratejiler**: kütüphane, versiyonlar, backtest sonuçları, spec ↔ kod.
5. **Kaynaklar**: videolar, spec'ler, alıntılar.
6. **Denetim**: filtrelenebilir olay akışı.
7. **Ayarlar**: limitler, bildirimler, ortam.

---

## 4. API taslağı

```
GET    /api/v1/status
POST   /api/v1/halt            { level: soft|hard|panic }
POST   /api/v1/resume          { confirm: "RESUME" }

GET    /api/v1/proposals?state=pending
GET    /api/v1/proposals/:id
POST   /api/v1/proposals/:id/approve   { plan_hash, reauth_token }
POST   /api/v1/proposals/:id/reject    { reason? }

GET    /api/v1/positions
GET    /api/v1/orders
GET    /api/v1/ledger
GET    /api/v1/reconciliation?date=

GET    /api/v1/strategies
GET    /api/v1/strategies/:id/versions
POST   /api/v1/backtests               { strategy_version_id, from, to, params }
GET    /api/v1/backtests/:id

GET    /api/v1/sources
POST   /api/v1/sources/:id/extract     // LLM çıkarımı başlatır
GET    /api/v1/specs/:id/review

GET    /api/v1/audit?entity=&from=&to=
GET    /api/v1/stream                  // SSE
```

Kurallar:
- Tüm yazma uçları kimlik + CSRF + rate limit.
- `approve` gövdesinde `plan_hash` zorunlu → onaylanan içerik ile gönderilen emir aynı mı?
- Idempotency-Key header'ı tüm POST'larda.
- Hata formatı tek tip: `{ code, message, details }`.

---

## 5. Test piramidi

| Katman | Ne test edilir | Araç |
|--------|----------------|------|
| Birim (çok) | Para, yuvarlama, tick size, risk kuralları, kural motoru | `cargo test` |
| Özellik (property) | Risk motoru: rastgele portföy + rastgele emir → limit asla aşılmaz | `proptest` |
| Golden / snapshot | Strateji sinyalleri, backtest özetleri | `insta` |
| Entegrasyon | DB + API + paper broker, gerçek Postgres | `testcontainers` |
| Dış servis | Veri/broker HTTP | `wiremock` |
| Replay | Geçmiş bir günün tam akışı yeniden oynatılır | özel harness |
| Kaos | Timeout, çift yanıt, yarım yazma, saat kayması | özel senaryolar |
| Uçtan uca | Arayüz: plan → onay → paper emir | Playwright |

**Zorunlu testler:**
1. `risk` hiçbir koşulda limiti aşamaz (property test).
2. Aynı `client_order_id` iki kez gönderilirse broker'da tek emir oluşur.
3. Mutabakat farkı varsa sistem `HALT` olur.
4. Backtest determinizmi: iki çalıştırma aynı hash'i üretir.
5. LLM çıktısı bozuksa sistem reddeder, çökmez.

---

## 6. Gözlemlenebilirlik

- **Log:** JSON, `trace_id`/`span_id`, sembol ve strateji alanları. Sır yok.
- **Metrikler:** job süresi/başarısı, veri gecikmesi (sn), sinyal sayısı, onay bekleme süresi, emir gönderim süresi, dolum oranı, kayma (bps), mutabakat farkı (TL), limit ihlali sayısı.
- **Alarm kuralları:**
  - `data_lag_seconds > 3600` → uyarı
  - `reconciliation_diff != 0` → kritik, HALT
  - `unknown_order_state > 0` → kritik
  - `job_last_success_age > 2× periyot` → uyarı
  - `risk_violation` → bilgi + günlük özet
- **Dashboard:** Grafana (opsiyonel) veya arayüz içinde basit "sistem sağlığı" sayfası.

---

## 7. Dağıtım

Tek makine, Docker Compose veya doğrudan binary:

```yaml
services:
  postgres:   { image: postgres:16, volumes: [pgdata:/var/lib/postgresql/data] }
  minio:      { image: minio/minio, volumes: [miniodata:/data] }
  lacin:      { build: ., env_file: .env, depends_on: [postgres] }
  web:        { build: ./web, ports: ["3000:3000"] }
  reverse:    { image: caddy }   # yerel HTTPS + ters proxy
```

- Windows'ta geliştirme: `docker compose` + `cargo run`. Üretim: Linux VPS veya evde mini PC (kesintisiz güç + yedek internet önerilir).
- Zamanlanmış job'lar uygulama içinde (`orchestrator`), harici cron'a bağımlı değil.
- Saat dilimi ve NTP: sistem saat kayması emir zamanlamasını bozar; NTP zorunlu, sapma > 2 sn ise alarm.

---

## 8. CI (GitHub Actions örneği)

```yaml
jobs:
  ci:
    steps:
      - cargo fmt --check
      - cargo clippy --all-targets -- -D warnings
      - cargo test --workspace
      - cargo sqlx prepare --check
      - cargo audit
      - cargo deny check
      - (cd web && npm ci && npm run check && npm run build)
```

Ek: gecelik `cargo test --release` + gecelik replay testi. Ağ erişimi gerektiren testler `#[ignore]` ile ayrılır, CI'da mock kullanılır.

---

## 9. İlk komutlar (Faz 1 / Gün 2)

```powershell
cargo new --lib crates/domain
cargo new --lib crates/risk
cargo new --bin  crates/app
# ... diğerleri
cargo add --package domain rust_decimal chrono serde thiserror uuid
cargo add --package api axum tokio
docker compose up -d postgres
sqlx migrate add init
cargo run -p app
```

---

## 10. Kod standartları

- `unsafe` yasak. `unwrap`/`expect` üretim kodunda yasak; hata tipleri `thiserror` ile.
- Her public API'de doc comment; her karmaşık kararın yanında **neden** açıklaması.
- Sihirli sayı yok: limitler ve eşikler config'de.
- Saat, rastgelelik, ağ, DB → trait arkasında, testte enjekte edilir.
- Commit mesajı: `feat(risk): günlük kayıp limiti`, `fix(broker): idempotency anahtarı`.
- Her önemli mimari karar → `docs/adr/NNNN-baslik.md`.
