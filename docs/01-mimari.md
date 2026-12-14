# 01 — Yazılım Mimarisi

## 1. Temel fikir: iki ayrı dünya

Sistemin en önemli ayrımı, **karar üreten dünya** ile **karar anlatan dünya**nın fiziksel olarak ayrılmasıdır.

```
┌───────────────────────────────┐        ┌───────────────────────────────┐
│  DETERMİNİSTİK DÜNYA          │        │  OLASILIKÇI DÜNYA (LLM)       │
│  Rust, test edilebilir        │        │  Metin → yapı, açıklama       │
│  Aynı girdi → aynı çıktı      │        │  Aynı girdi → farklı çıktı    │
│  Sinyal, risk, emir           │        │  Strateji taslağı, gerekçe    │
└───────────────────────────────┘        └───────────────────────────────┘
              │                                        │
              │        aralarında KATI sınır           │
              └────────────┬───────────────────────────┘
                           ▼
                  ┌─────────────────┐
                  │  Şema doğrulama │  ← LLM çıktısı buradan geçmeden giremez
                  │  + insan onayı  │
                  └─────────────────┘
```

LLM'e **asla** şunlar verilmez: broker kimlik bilgileri, emir gönderme yetkisi, pozisyon boyutu hesaplama görevi, doğrudan DB yazma.

---

## 2. Katmanlar

```mermaid
flowchart TD
    subgraph UI["Sunum (Web)"]
        W1[Plan & Onay Ekranı]
        W2[Pozisyon / PnL]
        W3[Strateji Kütüphanesi]
        W4[Denetim Kaydı]
    end

    subgraph API["api (axum)"]
        A1[REST /api/v1]
        A2[SSE canlı akış]
        A3[Auth + CSRF]
    end

    subgraph APP["Uygulama Katmanı"]
        O1[orchestrator<br/>zamanlayıcı & akış]
        O2[approval<br/>onay durum makinesi]
        O3[reconcile<br/>mutabakat]
    end

    subgraph DOMAIN["Alan Katmanı (saf Rust, I/O yok)"]
        D1[domain<br/>tipler & kurallar]
        D2[risk<br/>limit motoru]
        D3[strategy<br/>sinyal üretimi]
        D4[backtest<br/>simülasyon]
    end

    subgraph INFRA["Altyapı"]
        I1[data<br/>veri adaptörleri]
        I2[broker<br/>emir adaptörleri]
        I3[store<br/>PostgreSQL + nesne depolama]
        I4[llm<br/>sağlayıcı soyutlaması]
        I5[notify<br/>Telegram / e-posta]
    end

    UI --> API --> APP --> DOMAIN
    APP --> INFRA
    DOMAIN -.->|trait'ler| INFRA
    I1 --> I3
    I2 --> I3
```

**Kural:** `domain`, `risk`, `strategy`, `backtest` crate'leri **hiçbir I/O yapmaz** (DB, HTTP, dosya, saat). Zaman ve veri dışarıdan enjekte edilir. Bu, determinizmin ve test edilebilirliğin tek garantisidir.

---

## 3. Cargo workspace

```
lacin/
├── Cargo.toml                  # workspace
├── crates/
│   ├── domain/                 # tipler, para, enstrüman, hata, olaylar
│   ├── strategy/               # Strategy trait + yerleşik stratejiler
│   ├── risk/                   # limit motoru, pozisyon boyutlandırma
│   ├── backtest/               # simülasyon motoru, metrikler
│   ├── data/                   # veri adaptörleri (trait + impl)
│   ├── broker/                 # emir adaptörleri (manual/paper/live)
│   ├── llm/                    # sağlayıcı + prompt + şema doğrulama
│   ├── store/                  # sqlx repository'leri, migrasyonlar
│   ├── orchestrator/           # zamanlayıcı, pipeline, kill switch
│   ├── api/                     # axum router, DTO'lar, auth
│   └── app/                     # binary: konfigürasyon + wiring
├── migrations/                  # sqlx migrations
├── web/                         # arayüz (ayrı package)
├── config/
│   ├── base.toml
│   ├── paper.toml
│   └── live.toml
└── docs/
```

`crates/domain` diğer her şeyin bağımlı olduğu tek yapraktur; ters yön bağımlılık yasaktır (CI'da `cargo-deny`/özelleştirilmiş kontrol).

---

## 4. Uçtan uca akış

```mermaid
sequenceDiagram
    participant S as Zamanlayıcı
    participant D as Veri Katmanı
    participant ST as Strateji
    participant R as Risk Motoru
    participant DB as Defter
    participant U as Kullanıcı
    participant B as Broker Adaptörü
    participant RC as Mutabakat

    S->>D: seans kapanışı barları çek
    D->>D: kalite kontrol (eksik/aykırı bar)
    D->>DB: barları + veri anlık görüntüsü hash'i kaydet
    S->>ST: değerlendir(snapshot, portföy)
    ST-->>S: Signal (al/sat/tut + gerekçe)
    S->>R: Proposal oluştur (miktar, fiyat bandı, stop)
    R->>R: 12 limit kontrolü
    alt limit ihlali
        R-->>DB: RiskEvent (red)
    else geçti
        R-->>DB: Proposal (PENDING_APPROVAL)
        DB-->>U: bildirim + onay ekranı
        U->>DB: APPROVE (veya REJECT / düzenle)
        DB->>B: submit(OrderIntent, idempotency_key)
        B-->>DB: OrderAccepted / Rejected
        B-->>DB: Fill (kısmi/tam)
        RC->>B: gün sonu ekstre
        RC->>DB: fark varsa alarm + HALT
    end
```

### Durum makineleri

**Proposal**
```
DRAFT → PENDING_RISK → REJECTED_BY_RISK
                     → PENDING_APPROVAL → APPROVED → EXECUTING → DONE
                                        → REJECTED_BY_USER
                                        → EXPIRED (seans/fiyat koşulu)
```

**Order**
```
NEW → SUBMITTED → PARTIALLY_FILLED → FILLED
                → REJECTED
                → CANCEL_PENDING → CANCELLED
                → EXPIRED
```
Her geçiş bir olay (`DomainEvent`) üretir ve `audit_log`'a yazılır.

---

## 5. Domain modeli (özet)

```rust
// crates/domain/src/money.rs
pub struct Money(Decimal);          // asla f64
pub struct Quantity(u64);           // lot, tam sayı

// crates/domain/src/instrument.rs
pub struct Instrument {
    pub symbol: Symbol,             // "THYAO"
    pub isin: String,
    pub market: Market,             // BIST
    pub tick_size: TickTable,       // fiyat bandına göre
    pub lot_size: u64,
    pub price_limit_pct: Decimal,   // tavan/taban (enstrüman bazlı)
    pub sector: Sector,
}

// crates/domain/src/signal.rs
pub struct Signal {
    pub strategy_id: StrategyId,
    pub strategy_version: SemVer,
    pub instrument: Symbol,
    pub action: Action,             // Buy | Sell | Hold | Exit
    pub strength: Decimal,          // 0..1, pozisyon boyutu için DEĞİL, öncelik için
    pub generated_at: DateTime<Utc>,
    pub as_of_bar: BarId,
    pub rationale: Vec<RuleFired>,  // makine tarafından üretilen gerekçe
}

// crates/domain/src/proposal.rs
pub struct OrderProposal {
    pub id: ProposalId,
    pub signal_ids: Vec<SignalId>,
    pub legs: Vec<ProposalLeg>,     // giriş + stop + hedef
    pub sizing: SizingBreakdown,    // miktar nasıl hesaplandı
    pub risk_checks: Vec<RiskCheckResult>,
    pub data_snapshot_hash: Hash,
    pub expires_at: DateTime<Utc>,
    pub state: ProposalState,
}
```

`rationale` alanı **LLM tarafından değil, strateji motoru tarafından** "hangi kural tetiklendi" olarak üretilir. LLM sonradan bunu cümleye çevirir (opsiyonel, salt okunur).

---

## 6. Strateji soyutlaması

```rust
pub trait Strategy: Send + Sync {
    fn id(&self) -> &StrategyId;
    fn version(&self) -> SemVer;
    fn warmup_bars(&self) -> usize;
    fn on_bar(&mut self, ctx: &MarketContext) -> Vec<Signal>;
    fn on_fill(&mut self, fill: &Fill);      // durum güncellemesi
}
```

Kurallar:
1. `on_bar` **deterministik** olmalı; rastgelelik yoksa `Rng` tohumu konfigürasyonda.
2. Strateji **emir göndermez**, sinyal üretir.
3. Pozisyon boyutu stratejide değil, `risk::sizing` içinde hesaplanır → tek yerden değiştirilebilir.
4. Her strateji için `warmup_bars`, `max_position`, `universe` tanımlıdır.
5. Strateji parametreleri `StrategySpec` (YAML) ile gelir, kod içinde sabit yoktur.

---

## 7. Veritabanı şeması (PostgreSQL)

```sql
-- Enstrüman & piyasa
instruments(id, symbol, isin, sector, lot_size, tick_table jsonb, price_limit_pct, active)
market_calendar(date, is_open, session_open, session_close, note)

-- Veri
bars(instrument_id, timeframe, ts, open, high, low, close, volume, source, ingested_at,
     PRIMARY KEY (instrument_id, timeframe, ts))
data_snapshots(id, as_of, universe jsonb, hash, created_at)
data_quality_issues(id, instrument_id, ts, kind, detail, resolved_at)
corporate_actions(id, instrument_id, ex_date, kind, ratio, cash_amount)

-- Strateji
strategies(id, slug, name, source_ref, created_at)
strategy_versions(id, strategy_id, semver, spec_json, code_hash, approved_at, notes)
backtest_runs(id, strategy_version_id, snapshot_id, params jsonb, metrics jsonb, started_at)

-- Karar & emir
signals(id, strategy_version_id, instrument_id, action, strength, as_of_bar, rationale jsonb, created_at)
proposals(id, state, expires_at, snapshot_id, sizing jsonb, created_at, decided_at)
proposal_legs(id, proposal_id, side, quantity, limit_price, stop_price, target_price)
risk_checks(id, proposal_id, rule, passed, measured, limit_value, detail)
orders(id, proposal_id, broker, client_order_id UNIQUE, broker_order_id, state,
       submitted_at, updated_at)
fills(id, order_id, ts, quantity, price, commission, bsmv)
positions(instrument_id, quantity, avg_cost, realized_pnl, updated_at)  -- türetilmiş
cash_ledger(id, ts, kind, amount, currency, ref, balance_after)         -- tek doğru kaynak
risk_limits(id, scope, rule, value, active, updated_at)
risk_events(id, ts, rule, severity, action_taken, payload jsonb)
approvals(id, proposal_id, user_id, decision, decided_at, ip, user_agent, note)
audit_log(id, ts, actor, event_type, entity, payload jsonb, prev_hash, hash)
```

**Kritik:** `positions` türetilmiş tablodur; doğruluk kaynağı `cash_ledger` + `fills`. Günlük job ikisini yeniden hesaplar.

`audit_log.hash = sha256(prev_hash || payload)` → zincir kırılırsa tespit edilir.

---

## 8. Zamanlama ve seans yönetimi

- Tüm zaman damgaları **UTC** saklanır, gösterim `Europe/Istanbul`.
- `market_calendar` elle/otomatik güncellenir; tatil ve yarım gün desteği.
- Job'lar `orchestrator` içinde cron benzeri tanımlanır:
  - `pre_open` (veri tazeleme, açılış öncesi plan üretimi)
  - `intraday_scan` (isteğe bağlı, strateji frekansına göre)
  - `close_ingest` (kapanış barları, sinyal üretimi)
  - `eod_reconcile` (mutabakat + rapor)
  - `weekly_report`
- **Seans dışı emir gönderilmez.** `MarketClock` trait'i ile test edilebilir (sahte saat).

---

## 9. Ortamlar ve yapılandırma

| Ortam | Broker | Veri | Amaç |
|-------|--------|------|------|
| `dev` | Paper | Sentetik/gecikmeli | Geliştirme |
| `paper` | Paper (gerçek fiyat) | Gerçek | Doğrulama |
| `live` | Gerçek adapter | Gerçek | Sınırlı gerçek para |

- Ortam seçimi **derleme zamanında değil**, `config/<env>.toml` + `LACIN_ENV` ile.
- `live` ortamı ayrıca `LACIN_LIVE_ACK=<tarih>` gibi açık bir onay değişkeni olmadan başlamaz.
- Aynı binary, farklı konfigürasyon. Kodu dallandırmayın.

---

## 10. Idempotency, hata ve kurtarma

- Her emir için `client_order_id = uuid_v7` üretilir ve **DB'de tekil**. Ağ hatasında aynı id ile yeniden denenir; broker tarafında çift emir oluşmaz.
- Emir gönderimi `outbox` deseni ile: önce DB'ye `orders` kaydı, sonra gönderim, sonra durum güncellemesi.
- Süreç çökerse açılışta `SUBMITTED` durumundaki emirler broker'dan sorgulanır (unknown state → **HALT**).
- Tüm dış çağrılarda timeout + retry (exponential backoff, sadece idempotent işlemlerde).
- "Bilinmeyen durum" asla "başarılı" sayılmaz.

---

## 11. Neden Rust + ayrı Python yok?

Rust; para, eşzamanlılık ve hata yönetiminde güçlü. Ancak **araştırma** (istatistik, ML, veri keşfi) Python ekosisteminde daha hızlıdır.

Öneri:
- **Canlı yol tamamen Rust.** Python canlı karar zincirinde **yok**.
- İstersen `research/` altında Python ile keşif yap; sonuçları **YAML spec + Rust implementasyonu** olarak üret. Böylece araştırma hızı ile canlı determinizm çatışmaz.
