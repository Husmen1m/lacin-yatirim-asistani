# API Sözleşmesi ve Veritabanı Şeması (v1.0)

> **Durum:** Kilitli Sözleşme (Aşama 3 API + Web UI uygulaması bu şemaya birebir uyar)  
> **Mimari Dayanak:** [ADR 0004 — Portföy ve Döngü Odaklı Tek-Binary Mimari](adr/0004-portfoy-ve-dongu-odakli-mimari.md)  
> **Hassasiyet Kuralı:** JSON DTO'larındaki **tüm parasal tutarlar, fiyatlar, adetler, kurlar ve oranlar** IEEE-754 kaybını önlemek için **ondalık string (`"1234.56"`)** olarak serileştirilir; tarihler ISO-8601 UTC (`"2026-12-02T12:00:00Z"` veya `"2026-12-02"`) formatındadır.

---

## 1. SQLite Şeması (PostgreSQL Uyumlu)

```sql
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

-- 1. Tek Doğru Kaynak: Nakit Hareket Defteri (append-only)
CREATE TABLE cash_ledger (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    entry_uuid      TEXT    NOT NULL UNIQUE,
    occurred_at     TEXT    NOT NULL, -- ISO-8601 UTC
    account_bucket  TEXT    NOT NULL CHECK (account_bucket IN (
                        'DAILY_CASH', 'EMERGENCY_SHORT', 'EMERGENCY_LONG',
                        'OPPORTUNITY_FUND', 'BROKER_CASH', 'BES_CASH', 'EUROBOND_COUPON'
                    )),
    entry_type      TEXT    NOT NULL CHECK (entry_type IN (
                        'DEPOSIT', 'WITHDRAWAL', 'BUY_SETTLEMENT', 'SELL_SETTLEMENT',
                        'COUPON_INCOME', 'DIVIDEND_INCOME', 'FEE', 'TAX', 'TRANSFER_IN', 'TRANSFER_OUT'
                    )),
    currency        TEXT    NOT NULL CHECK (currency IN ('TRY', 'USD')),
    amount          TEXT    NOT NULL, -- Decimal string (signed)
    usd_try_rate    TEXT    NOT NULL, -- Decimal string (> 0)
    amount_usd      TEXT    NOT NULL, -- Decimal string (signed)
    related_fill_id INTEGER NULL REFERENCES fills(id),
    note            TEXT    NOT NULL DEFAULT '',
    created_at      TEXT    NOT NULL
);

-- 2. Tek Doğru Kaynak: Gerçekleşen İşlemler / Lotlar (append-only)
-- R-04-02: Tarih, miktar, birim USD maliyet zorunlu + opsiyonel hedef çarpan (4. kolon)
CREATE TABLE fills (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    fill_uuid           TEXT    NOT NULL UNIQUE,
    trade_date          TEXT    NOT NULL, -- YYYY-MM-DD
    executed_at         TEXT    NOT NULL, -- ISO-8601 UTC
    symbol              TEXT    NOT NULL,
    asset_class         TEXT    NOT NULL CHECK (asset_class IN (
                            'BIST_EQUITY', 'FUND', 'BES', 'GOLD', 'SILVER', 'PLATINUM', 'EUROBOND', 'CASH'
                        )),
    side                TEXT    NOT NULL CHECK (side IN ('BUY', 'SELL')),
    quantity            TEXT    NOT NULL, -- Decimal string (> 0)
    unit_price          TEXT    NOT NULL, -- Decimal string in trade currency (> 0)
    currency            TEXT    NOT NULL CHECK (currency IN ('TRY', 'USD')),
    usd_try_rate        TEXT    NOT NULL, -- Decimal string (> 0)
    unit_cost_usd       TEXT    NOT NULL, -- Decimal string (> 0)
    fee_usd             TEXT    NOT NULL DEFAULT '0',
    tax_usd             TEXT    NOT NULL DEFAULT '0',
    target_exit_mult    TEXT    NULL,     -- R-04-02 4. kolon (örn. "3.0")
    proposal_uuid       TEXT    NULL REFERENCES order_proposals(proposal_uuid),
    note                TEXT    NOT NULL DEFAULT '',
    created_at          TEXT    NOT NULL
);

-- 3. Piyasa Fiyat / Kur / Rasyo Anlık Görüntüleri (günlük/haftalık kapanış)
CREATE TABLE market_snapshots (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    as_of_date      TEXT    NOT NULL, -- YYYY-MM-DD
    symbol          TEXT    NOT NULL,
    asset_class     TEXT    NOT NULL,
    price_usd       TEXT    NOT NULL,
    price_try       TEXT    NOT NULL,
    usd_try_rate    TEXT    NOT NULL,
    monthly_return  TEXT    NULL,     -- 9-fon tersine ağırlık için (örn. "-0.065")
    source          TEXT    NOT NULL DEFAULT 'manual',
    UNIQUE(as_of_date, symbol)
);

-- 4. Manuel Onay Bekleyen / Karara Bağlanmış Teklif Kartları
CREATE TABLE order_proposals (
    proposal_uuid       TEXT    PRIMARY KEY,
    created_at          TEXT    NOT NULL,
    status              TEXT    NOT NULL CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'EXECUTED', 'EXPIRED')),
    proposal_kind       TEXT    NOT NULL CHECK (proposal_kind IN (
                            'HUNTER_BUY', 'STAGED_SELL', 'BASKET_TRANSFER',
                            'FUND_MONTHLY_ALLOC', 'BES_REBALANCE', 'METAL_PARITY',
                            'EUROBOND_COUPON_SPLIT', 'RESERVE_ALERT'
                        )),
    symbol              TEXT    NOT NULL,
    asset_class         TEXT    NOT NULL,
    suggested_qty       TEXT    NULL,
    suggested_amount_usd TEXT   NULL,
    triggered_rule_ids  TEXT    NOT NULL, -- JSON array ["R-05-01", ...]
    evidence_json       TEXT    NOT NULL, -- JSON array of rule quotes & video_id/timestamp
    psychology_checks   TEXT    NOT NULL, -- JSON array of checklist questions + user acks
    rationale           TEXT    NOT NULL,
    decided_at          TEXT    NULL,
    decision_note       TEXT    NULL
);

-- 5. BES Yıllık Fon Dağılım Değişikliği Sayacı (R-07-02: yılda maks. 2-3)
CREATE TABLE bes_rebalance_events (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    account_name    TEXT    NOT NULL,
    calendar_year   INTEGER NOT NULL,
    occurred_at     TEXT    NOT NULL,
    from_allocation TEXT    NOT NULL, -- JSON
    to_allocation   TEXT    NOT NULL, -- JSON
    note            TEXT    NOT NULL DEFAULT ''
);

-- 6. SHA-256 Hash Zincirli Değiştirilemez Denetim Defteri (append-only)
CREATE TABLE audit_log (
    seq             INTEGER PRIMARY KEY AUTOINCREMENT,
    event_uuid      TEXT    NOT NULL UNIQUE,
    occurred_at     TEXT    NOT NULL, -- ISO-8601 UTC
    event_type      TEXT    NOT NULL,
    actor           TEXT    NOT NULL DEFAULT 'user',
    entity_ref      TEXT    NOT NULL,
    payload_json    TEXT    NOT NULL, -- Kanonik sıralı JSON
    prev_hash       TEXT    NOT NULL, -- 64-hex SHA-256 (seq=1 için 64x '0')
    entry_hash      TEXT    NOT NULL UNIQUE
);

CREATE INDEX idx_fills_symbol_date ON fills(symbol, trade_date);
CREATE INDEX idx_cash_ledger_bucket_date ON cash_ledger(account_bucket, occurred_at);
CREATE INDEX idx_proposals_status ON order_proposals(status, created_at);
```

> **`positions` tablosu bilerek yoktur:** Pozisyonlar, ortalama nominal USD maliyet, yıllık `%3` USD enflasyon düzeltmeli reel USD maliyet ve Sıfır Maliyet durumu her zaman `fills` + `cash_ledger` üzerinden deterministik olarak türetilir (`crates/ledger`).

---

## 2. REST API Endpoint Sözleşmesi (`/api/v1`)

Tüm cevaplar `Content-Type: application/json; charset=utf-8` döner. Hata formatı:
```json
{
  "error": {
    "code": "VALIDATION_ERROR",
    "message": "Human-readable explanation",
    "details": {}
  }
}
```

| Metot | Yol | Açıklama |
| :--- | :--- | :--- |
| `GET` | `/api/v1/health` | Sunucu durumu, kural versiyonu, `audit_log` hash zinciri bütünlük durumu |
| `GET` | `/api/v1/portfolio/summary` | Net Varlık (USD/TRY), 300× FÖ ilerleme oranı, 1/3 kova dağılımı, Yedek Akçe & Acil Fon durumu |
| `GET` | `/api/v1/portfolio/positions` | `fills`'den türetilmiş tüm açık/sıfır-maliyet pozisyonlar (nominal & `%3` reel USD maliyet, kâr/zarar, çarpan) |
| `GET` | `/api/v1/ledger/cash` | Nakit defteri kayıtları (`?bucket=&from=&to=`) |
| `POST` | `/api/v1/ledger/cash` | Yeni nakit hareketi ekle (manuel onaylı; `audit_log`'a yazar) |
| `GET` | `/api/v1/ledger/fills` | Gerçekleşen işlem/lot listesi (`?symbol=&asset_class=`) |
| `POST` | `/api/v1/ledger/fills` | Yeni gerçekleşen işlem (fill) kaydet (otomatik `cash_ledger` + `audit_log` yazar) |
| `POST` | `/api/v1/engine/evaluate` | Güncel piyasa anlık görüntüsüyle tüm motor kurallarını çalıştırıp `OrderProposal` kartları üretir |
| `POST` | `/api/v1/engine/fund-allocator` | 9 fonluk aylık bütçe dağıtım simülasyonu (tersine-düşüş ağırlıklı) |
| `POST` | `/api/v1/engine/eurobond-split` | Eurobond kuponu için `%50` yeniden yatırım / maks. `%50` harcama planı |
| `GET` | `/api/v1/proposals` | Teklif kartlarını listele (`?status=PENDING`) |
| `POST` | `/api/v1/proposals/{uuid}/approve` | Psikoloji kontrol sorularını onaylayarak teklifi `APPROVED` yap (`audit_log`'a yazar; **otomatik broker emri göndermez**) |
| `POST` | `/api/v1/proposals/{uuid}/reject` | Teklifi gerekçesiyle reddet (`audit_log`'a yazar) |
| `GET` | `/api/v1/rules` | `rules/lacin-rules-v1.yaml` içindeki tüm kurallar, `sadelestirme_notu` ve birebir alıntılar |
| `GET` | `/api/v1/rules/{id}` | Tek bir kuralın tüm kanıtları ve kronolojik evrimi |
| `POST` | `/api/v1/simulator/run` | Dolar bazlı uzun vade backtest (Tek Seferde Alım vs Avcı-Toplayıcı + Sıfır Maliyet + XAU/XAG parite) |
| `GET` | `/api/v1/audit/log` | Hash zincirli denetim kayıtları ve anlık doğrulama sonucu (`chain_valid: true/false`) |

---

## 3. Temel JSON DTO Örnekleri

### `GET /api/v1/portfolio/summary`
```json
{
  "as_of": "2026-12-02",
  "usd_try_rate": "44.50",
  "total_net_worth_usd": "148250.00",
  "total_net_worth_try": "6597125.00",
  "financial_freedom": {
    "monthly_expense_usd": "1500.00",
    "multiplier": 300,
    "target_net_worth_usd": "450000.00",
    "progress_ratio": "0.3294",
    "implied_annual_withdrawal_usd": "5930.00"
  },
  "emergency_fund": {
    "short_term_actual_usd": "2500.00",
    "short_term_target_usd": "2500.00",
    "long_term_actual_usd": "9000.00",
    "long_term_target_min_usd": "4500.00",
    "long_term_target_max_usd": "9000.00",
    "is_healthy": true
  },
  "one_third_buckets": {
    "equity_and_funds_ratio": "0.3820",
    "real_assets_ratio": "0.3110",
    "opportunity_fund_ratio": "0.3070",
    "within_tolerance": true
  }
}
```

### `POST /api/v1/proposals/{uuid}/approve`
```json
{
  "psychology_acks": [
    { "question": "Bu işlem 5+ yıllık vademe ve karakterime uyuyor mu?", "acknowledged": true },
    { "question": "FOMO yerine planlı kademeli kurala mı uyuyorum?", "acknowledged": true }
  ],
  "decision_note": "Hedef bandın %20 altında, kademeli alım planına uygun."
}
```


---

## 3. Uygulanan Ek Uç Noktalar (Web Kokpit & Asistan Konseyi)

Temel sözleşmeye ek olarak tek-binary Web Kokpit tarafından sunulan `/api/v1/*` uç noktaları:

| Yöntem & Yol | Açıklama |
| :--- | :--- |
| `GET /api/v1/market/pulse` | Canlı `USD/TRY`, `BIST 100`, `S&P 500`, `XAU/XAG/XPT` ve Gram Altın (₺) |
| `GET /api/v1/market/radar` | Dolar bazlı 1Y/5Y/All zirve-dip, EMA 25/50/100/200, KAMA ve Toplama Bölgesi |
| `POST /api/v1/market/refresh` | İzleme listesi için canlı piyasa yenilemesi (veya önbellek/safe-halt) |
| `GET /api/v1/market/metals` | Canlı `XAU/XAG` (R-08-01) ve `XPT/XAU` (R-08-02) parite bölgeleri |
| `GET/POST /api/v1/watchlists`, `DELETE /api/v1/watchlists/{symbol}` | Kişisel izleme listesi yönetimi |
| `POST /api/v1/engine/hunter-preview`, `POST /api/v1/engine/staged-sell-preview` | Avcı-Toplayıcı ve 4-kademeli Sıfır Maliyet önizlemeleri |
| `GET /api/v1/bes/status`, `POST /api/v1/bes/rebalance` | BES 3/yıl değişiklik yönetişimi (R-07-02) |
| `GET /api/v1/rag/search`, `GET /api/v1/rag/status` | Yerel SQLite FTS5 sıfır-uydurmalı transkript araması |
| `POST /api/v1/council/analyze`, `dexter-deep`, `decide` | Laçin + Dexter paralel hisse değerlendirme konseyi ve manuel karar kaydı |
