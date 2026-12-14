-- Migration 0001: Initial schema (SQLite WAL + PostgreSQL-compatible ANSI types)
-- All monetary amounts, prices, quantities, rates, and ratios are stored as exact Decimal TEXT strings.

-- 1. Manual-approval Order / Action Proposals (referenced by fills)
CREATE TABLE IF NOT EXISTS order_proposals (
    proposal_uuid        TEXT    PRIMARY KEY,
    created_at           TEXT    NOT NULL, -- ISO-8601 UTC
    status               TEXT    NOT NULL CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'EXECUTED', 'EXPIRED')),
    proposal_kind        TEXT    NOT NULL CHECK (proposal_kind IN (
                             'HUNTER_BUY', 'STAGED_SELL', 'BASKET_TRANSFER',
                             'FUND_MONTHLY_ALLOC', 'BES_REBALANCE', 'METAL_PARITY',
                             'EUROBOND_COUPON_SPLIT', 'RESERVE_ALERT'
                         )),
    symbol               TEXT    NOT NULL,
    asset_class          TEXT    NOT NULL,
    suggested_qty        TEXT    NULL,
    suggested_amount_usd TEXT    NULL,
    triggered_rule_ids   TEXT    NOT NULL, -- JSON array ["R-05-01", ...]
    evidence_json        TEXT    NOT NULL, -- JSON array of rule quotes & video_id/timestamp
    psychology_checks    TEXT    NOT NULL, -- JSON array of checklist questions + user acks
    rationale            TEXT    NOT NULL,
    decided_at           TEXT    NULL,
    decision_note        TEXT    NULL
);

CREATE VIEW IF NOT EXISTS proposals AS
SELECT * FROM order_proposals;

-- 2. Single Source of Truth: Executed Fills / Lots (append-only; enforces R-04-02)
CREATE TABLE IF NOT EXISTS fills (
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
    target_exit_mult    TEXT    NULL,     -- R-04-02 4th column (e.g. "3.0")
    proposal_uuid       TEXT    NULL REFERENCES order_proposals(proposal_uuid),
    note                TEXT    NOT NULL DEFAULT '',
    created_at          TEXT    NOT NULL
);

-- 3. Single Source of Truth: Cash Ledger (append-only)
CREATE TABLE IF NOT EXISTS cash_ledger (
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

-- 4. Market Snapshots (daily/weekly latest valuation & monthly return)
CREATE TABLE IF NOT EXISTS market_snapshots (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    as_of_date      TEXT    NOT NULL, -- YYYY-MM-DD
    symbol          TEXT    NOT NULL,
    asset_class     TEXT    NOT NULL,
    price_usd       TEXT    NOT NULL,
    price_try       TEXT    NOT NULL,
    usd_try_rate    TEXT    NOT NULL,
    monthly_return  TEXT    NULL,     -- 9-fund inverse-return weighting (e.g. "-0.065")
    source          TEXT    NOT NULL DEFAULT 'manual',
    UNIQUE(as_of_date, symbol)
);

-- 5. Historical Market Bars (OHLC in USD + USD/TRY for EMA/KAMA/1Y-5Y-All peak-trough)
CREATE TABLE IF NOT EXISTS market_bars (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    bar_date        TEXT    NOT NULL, -- YYYY-MM-DD
    symbol          TEXT    NOT NULL,
    asset_class     TEXT    NOT NULL,
    open_usd        TEXT    NOT NULL,
    high_usd        TEXT    NOT NULL,
    low_usd         TEXT    NOT NULL,
    close_usd       TEXT    NOT NULL,
    usd_try_rate    TEXT    NOT NULL,
    source          TEXT    NOT NULL DEFAULT 'cache',
    fetched_at      TEXT    NOT NULL,
    UNIQUE(symbol, bar_date)
);

-- 6. Watchlists (BIST equities & TEFAS funds)
CREATE TABLE IF NOT EXISTS watchlists (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    symbol           TEXT    NOT NULL UNIQUE,
    asset_class      TEXT    NOT NULL,
    category         TEXT    NOT NULL DEFAULT 'equity',
    target_buy_usd   TEXT    NULL,
    base_monthly_qty TEXT    NULL,
    target_exit_mult TEXT    NULL,
    note             TEXT    NOT NULL DEFAULT '',
    enabled          INTEGER NOT NULL DEFAULT 1,
    updated_at       TEXT    NOT NULL
);

-- 7. Application & Profile Settings (key-value JSON)
CREATE TABLE IF NOT EXISTS settings (
    key         TEXT PRIMARY KEY,
    value_json  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

-- 8. BES Annual Rebalance Counter (R-07-02: max 2-3/year)
CREATE TABLE IF NOT EXISTS bes_rebalance_events (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    account_name    TEXT    NOT NULL,
    calendar_year   INTEGER NOT NULL,
    occurred_at     TEXT    NOT NULL,
    from_allocation TEXT    NOT NULL, -- JSON
    to_allocation   TEXT    NOT NULL, -- JSON
    note            TEXT    NOT NULL DEFAULT ''
);

-- 9. SHA-256 Hash-Chained Immutable Audit Log (append-only)
CREATE TABLE IF NOT EXISTS audit_log (
    seq             INTEGER PRIMARY KEY AUTOINCREMENT,
    event_uuid      TEXT    NOT NULL UNIQUE,
    occurred_at     TEXT    NOT NULL, -- ISO-8601 UTC
    event_type      TEXT    NOT NULL,
    actor           TEXT    NOT NULL DEFAULT 'user',
    entity_ref      TEXT    NOT NULL,
    payload_json    TEXT    NOT NULL, -- Canonical JSON
    prev_hash       TEXT    NOT NULL, -- 64-hex SHA-256 (seq=1 uses 64x '0')
    entry_hash      TEXT    NOT NULL UNIQUE
);

-- 10. Local Evidence-Backed RAG Index (SQLite FTS5 over 481 transcripts)
CREATE TABLE IF NOT EXISTS rag_chunks (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    video_id        TEXT    NOT NULL,
    video_title     TEXT    NOT NULL,
    published_at    TEXT    NOT NULL,
    published_date  TEXT    NOT NULL,
    timestamp_label TEXT    NOT NULL, -- [MM:SS] or [HH:MM:SS]
    start_seconds   INTEGER NOT NULL,
    youtube_url     TEXT    NOT NULL, -- https://youtu.be/<id>?t=<sec>
    verbatim_quote  TEXT    NOT NULL,
    normalized_text TEXT    NOT NULL,
    UNIQUE(video_id, start_seconds, timestamp_label)
);

CREATE VIRTUAL TABLE IF NOT EXISTS rag_chunks_fts USING fts5(
    video_title,
    verbatim_quote,
    normalized_text,
    content='rag_chunks',
    content_rowid='id',
    tokenize='unicode61'
);

CREATE TRIGGER IF NOT EXISTS rag_chunks_ai AFTER INSERT ON rag_chunks BEGIN
    INSERT INTO rag_chunks_fts(rowid, video_title, verbatim_quote, normalized_text)
    VALUES (new.id, new.video_title, new.verbatim_quote, new.normalized_text);
END;

CREATE TRIGGER IF NOT EXISTS rag_chunks_ad AFTER DELETE ON rag_chunks BEGIN
    INSERT INTO rag_chunks_fts(rag_chunks_fts, rowid, video_title, verbatim_quote, normalized_text)
    VALUES ('delete', old.id, old.video_title, old.verbatim_quote, old.normalized_text);
END;

CREATE INDEX IF NOT EXISTS idx_fills_symbol_date ON fills(symbol, trade_date);
CREATE INDEX IF NOT EXISTS idx_cash_ledger_bucket_date ON cash_ledger(account_bucket, occurred_at);
CREATE INDEX IF NOT EXISTS idx_proposals_status ON order_proposals(status, created_at);
CREATE INDEX IF NOT EXISTS idx_market_bars_symbol_date ON market_bars(symbol, bar_date);
CREATE INDEX IF NOT EXISTS idx_market_snapshots_symbol_date ON market_snapshots(symbol, as_of_date);
CREATE INDEX IF NOT EXISTS idx_rag_chunks_video ON rag_chunks(video_id);
