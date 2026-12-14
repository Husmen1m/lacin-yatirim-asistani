#![forbid(unsafe_code)]

pub mod config;
pub mod models;
pub mod seed;

use std::path::Path;
use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use domain::{
    AssetClass, AuditEvent, CashBucket, CashEntryType, CashLedgerEntry, Currency, Fill, Money,
    OrderProposal, ProposalKind, ProposalStatus, PsychologyCheck, Quantity, RuleEvidenceRef, Side,
    Symbol,
};
use engine::{AuditChain, AuditHashFields};
use ledger::Ledger;
use rust_decimal::Decimal;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row, Sqlite, SqlitePool, Transaction};
use thiserror::Error;
use uuid::Uuid;

pub use config::{AppConfig, ConfigError};
pub use models::*;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),
    #[error("domain error: {0}")]
    Domain(#[from] domain::DomainError),
    #[error("ledger error: {0}")]
    Ledger(#[from] ledger::LedgerError),
    #[error("engine error: {0}")]
    Engine(#[from] engine::EngineError),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid data in column `{column}`: {detail}")]
    InvalidData {
        column: &'static str,
        detail: String,
    },
    #[error("validation error: {0}")]
    Validation(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("decimal arithmetic overflow")]
    ArithmeticOverflow,
}

#[derive(Debug, Clone)]
pub struct Store {
    pool: SqlitePool,
}

impl Store {
    pub async fn connect(db_path: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = db_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let opts = SqliteConnectOptions::new()
            .filename(db_path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(std::time::Duration::from_secs(5))
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(opts)
            .await?;
        MIGRATOR.run(&pool).await?;
        Ok(Self { pool })
    }

    pub async fn connect_in_memory() -> Result<Self, StoreError> {
        let opts = SqliteConnectOptions::new()
            .filename(":memory:")
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await?;
        MIGRATOR.run(&pool).await?;
        Ok(Self { pool })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub async fn upsert_setting(&self, key: &str, value_json: &str) -> Result<(), StoreError> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        )
        .bind(key)
        .bind(value_json)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_setting(&self, key: &str) -> Result<Option<String>, StoreError> {
        let row = sqlx::query("SELECT value_json FROM settings WHERE key = ?1")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|r| r.get::<String, _>(0)))
    }

    pub async fn insert_cash_entry(
        &self,
        input: NewCashEntry,
        actor: &str,
    ) -> Result<CashLedgerRow, StoreError> {
        if input.usd_try_rate <= Decimal::ZERO {
            return Err(StoreError::Validation(
                "usd_try_rate must be strictly positive".to_owned(),
            ));
        }
        if input.amount.is_zero() {
            return Err(StoreError::Validation("amount cannot be zero".to_owned()));
        }

        let normalized_amount = match input.entry_type {
            CashEntryType::Withdrawal
            | CashEntryType::BuySettlement
            | CashEntryType::Fee
            | CashEntryType::Tax
            | CashEntryType::TransferOut => -input.amount.abs(),
            CashEntryType::Deposit
            | CashEntryType::SellSettlement
            | CashEntryType::DividendIncome
            | CashEntryType::CouponIncome
            | CashEntryType::TransferIn => input.amount.abs(),
        };

        let amount_usd = match input.currency {
            Currency::Usd => normalized_amount.round_dp(4),
            Currency::Try => normalized_amount
                .checked_div(input.usd_try_rate)
                .ok_or(StoreError::ArithmeticOverflow)?
                .round_dp(4),
        };
        let entry_uuid = format!("cash-{}", Uuid::new_v4());
        let now = Utc::now();
        let occurred_at = input.occurred_at.unwrap_or(now);

        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let id = sqlx::query(
            "INSERT INTO cash_ledger (
                entry_uuid, occurred_at, account_bucket, entry_type,
                currency, amount, usd_try_rate, amount_usd, related_fill_id, note, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9, ?10)",
        )
        .bind(&entry_uuid)
        .bind(occurred_at.to_rfc3339())
        .bind(cash_bucket_to_str(input.account_bucket))
        .bind(cash_entry_type_to_str(input.entry_type))
        .bind(currency_to_str(input.currency))
        .bind(normalized_amount.to_string())
        .bind(input.usd_try_rate.to_string())
        .bind(amount_usd.to_string())
        .bind(&input.note)
        .bind(now.to_rfc3339())
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();

        let payload = serde_json::json!({
            "entry_uuid": entry_uuid,
            "account_bucket": cash_bucket_to_str(input.account_bucket),
            "entry_type": cash_entry_type_to_str(input.entry_type),
            "currency": currency_to_str(input.currency),
            "amount": normalized_amount.to_string(),
            "amount_usd": amount_usd.to_string(),
            "usd_try_rate": input.usd_try_rate.to_string(),
            "note": input.note,
        })
        .to_string();

        append_audit_in_tx(&mut tx, "CASH_ENTRY_RECORDED", actor, &entry_uuid, &payload).await?;
        tx.commit().await?;

        Ok(CashLedgerRow {
            id,
            entry_uuid,
            occurred_at,
            account_bucket: input.account_bucket,
            entry_type: input.entry_type,
            currency: input.currency,
            amount: normalized_amount,
            usd_try_rate: input.usd_try_rate,
            amount_usd,
            related_fill_id: None,
            note: input.note,
            created_at: now,
        })
    }

    pub async fn list_cash_ledger(
        &self,
        bucket: Option<CashBucket>,
        from: Option<NaiveDate>,
        to: Option<NaiveDate>,
    ) -> Result<Vec<CashLedgerRow>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, entry_uuid, occurred_at, account_bucket, entry_type,
                    currency, amount, usd_try_rate, amount_usd, related_fill_id, note, created_at
             FROM cash_ledger
             ORDER BY occurred_at ASC, id ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let row = parse_cash_row(&r)?;
            if let Some(b) = bucket {
                if row.account_bucket != b {
                    continue;
                }
            }
            let d = row.occurred_at.date_naive();
            if let Some(f) = from {
                if d < f {
                    continue;
                }
            }
            if let Some(t) = to {
                if d > t {
                    continue;
                }
            }
            out.push(row);
        }
        Ok(out)
    }

    pub async fn insert_fill_with_settlement(
        &self,
        input: NewFillInput,
        actor: &str,
    ) -> Result<FillRow, StoreError> {
        let sym = Symbol::new(&input.symbol)?;
        if input.quantity <= Decimal::ZERO {
            return Err(StoreError::Validation(
                "quantity must be strictly positive".to_owned(),
            ));
        }
        if input.unit_price <= Decimal::ZERO {
            return Err(StoreError::Validation(
                "unit_price must be strictly positive".to_owned(),
            ));
        }
        if input.usd_try_rate <= Decimal::ZERO {
            return Err(StoreError::Validation(
                "usd_try_rate must be strictly positive".to_owned(),
            ));
        }
        if input.fee_usd < Decimal::ZERO || input.tax_usd < Decimal::ZERO {
            return Err(StoreError::Validation(
                "fee_usd and tax_usd must be non-negative".to_owned(),
            ));
        }

        let unit_cost_usd = match input.currency {
            Currency::Usd => input.unit_price.round_dp(6),
            Currency::Try => input
                .unit_price
                .checked_div(input.usd_try_rate)
                .ok_or(StoreError::ArithmeticOverflow)?
                .round_dp(6),
        };

        let fill_uuid = format!("fill-{}", Uuid::new_v4());
        let now = Utc::now();
        if input.trade_date > now.date_naive() {
            return Err(StoreError::Validation(
                "İleri tarihli işlem (trade_date > bugün) kaydedilemez.".to_owned(),
            ));
        }
        let executed_at = input.executed_at.unwrap_or(now);

        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;

        // Validate against current ledger inside write transaction (prevents oversell TOCTOU)
        let mut ledger = load_ledger_in_tx(&mut tx).await?;
        let domain_fill = Fill {
            fill_id: fill_uuid.clone(),
            trade_date: input.trade_date,
            executed_at,
            symbol: sym.clone(),
            asset_class: input.asset_class,
            side: input.side,
            quantity: Quantity::new_positive(input.quantity)?,
            unit_price: Money::new(input.unit_price, input.currency),
            usd_try_rate: input.usd_try_rate,
            unit_cost_usd,
            fee_usd: input.fee_usd,
            tax_usd: input.tax_usd,
            target_exit_mult: input.target_exit_mult,
            proposal_id: input.proposal_uuid.clone(),
            note: input.note.clone(),
        };
        let bucket = input
            .settlement_bucket
            .unwrap_or_else(|| default_bucket_for_asset(input.asset_class));
        let cash_entry_uuid = format!("cash-{}", Uuid::new_v4());
        ledger.record_fill_with_settlement(domain_fill, bucket, cash_entry_uuid.clone())?;
        let _ = ledger.derive_positions(
            now.date_naive(),
            &std::collections::BTreeMap::new(),
            Decimal::new(3, 2),
        )?;

        let gross_usd = input
            .quantity
            .checked_mul(unit_cost_usd)
            .ok_or(StoreError::ArithmeticOverflow)?;
        let overhead_usd = input
            .fee_usd
            .checked_add(input.tax_usd)
            .ok_or(StoreError::ArithmeticOverflow)?;
        let (cash_type, signed_usd) = match input.side {
            Side::Buy => (
                CashEntryType::BuySettlement,
                -(gross_usd
                    .checked_add(overhead_usd)
                    .ok_or(StoreError::ArithmeticOverflow)?),
            ),
            Side::Sell => (
                CashEntryType::SellSettlement,
                gross_usd
                    .checked_sub(overhead_usd)
                    .ok_or(StoreError::ArithmeticOverflow)?,
            ),
        };

        if let Some(ref prop_id) = input.proposal_uuid {
            let row = sqlx::query("SELECT status FROM order_proposals WHERE proposal_uuid = ?1")
                .bind(prop_id)
                .fetch_optional(&mut *tx)
                .await?;
            match row {
                None => return Err(StoreError::NotFound(format!("proposal `{prop_id}`"))),
                Some(r) => {
                    let status: String = r.get(0);
                    if status != "APPROVED" {
                        return Err(StoreError::Conflict(format!(
                            "Teklif `{prop_id}` yalnızca APPROVED durumunda işleme dönüştürülebilir (mevcut: {status})."
                        )));
                    }
                }
            }
        }

        let fill_id = sqlx::query(
            "INSERT INTO fills (
                fill_uuid, trade_date, executed_at, symbol, asset_class, side,
                quantity, unit_price, currency, usd_try_rate, unit_cost_usd,
                fee_usd, tax_usd, target_exit_mult, proposal_uuid, note, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        )
        .bind(&fill_uuid)
        .bind(input.trade_date.format("%Y-%m-%d").to_string())
        .bind(executed_at.to_rfc3339())
        .bind(sym.as_str())
        .bind(asset_class_to_str(input.asset_class))
        .bind(side_to_str(input.side))
        .bind(input.quantity.to_string())
        .bind(input.unit_price.to_string())
        .bind(currency_to_str(input.currency))
        .bind(input.usd_try_rate.to_string())
        .bind(unit_cost_usd.to_string())
        .bind(input.fee_usd.to_string())
        .bind(input.tax_usd.to_string())
        .bind(input.target_exit_mult.map(|d| d.to_string()))
        .bind(&input.proposal_uuid)
        .bind(&input.note)
        .bind(now.to_rfc3339())
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();

        sqlx::query(
            "INSERT INTO cash_ledger (
                entry_uuid, occurred_at, account_bucket, entry_type,
                currency, amount, usd_try_rate, amount_usd, related_fill_id, note, created_at
             ) VALUES (?1, ?2, ?3, ?4, 'USD', ?5, ?6, ?7, ?8, ?9, ?10)",
        )
        .bind(&cash_entry_uuid)
        .bind(executed_at.to_rfc3339())
        .bind(cash_bucket_to_str(bucket))
        .bind(cash_entry_type_to_str(cash_type))
        .bind(signed_usd.to_string())
        .bind(input.usd_try_rate.to_string())
        .bind(signed_usd.to_string())
        .bind(fill_id)
        .bind(format!("Settlement for fill {fill_uuid}"))
        .bind(now.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        if let Some(ref prop_id) = input.proposal_uuid {
            sqlx::query(
                "UPDATE order_proposals SET status = 'EXECUTED', decided_at = COALESCE(decided_at, ?1)
                 WHERE proposal_uuid = ?2",
            )
            .bind(now.to_rfc3339())
            .bind(prop_id)
            .execute(&mut *tx)
            .await?;
        }

        let payload = serde_json::json!({
            "fill_uuid": fill_uuid,
            "symbol": sym.as_str(),
            "asset_class": asset_class_to_str(input.asset_class),
            "side": side_to_str(input.side),
            "quantity": input.quantity.to_string(),
            "unit_cost_usd": unit_cost_usd.to_string(),
            "settlement_usd": signed_usd.to_string(),
            "bucket": cash_bucket_to_str(bucket),
            "proposal_uuid": input.proposal_uuid,
        })
        .to_string();

        append_audit_in_tx(&mut tx, "FILL_RECORDED", actor, &fill_uuid, &payload).await?;
        tx.commit().await?;

        Ok(FillRow {
            id: fill_id,
            fill_uuid,
            trade_date: input.trade_date,
            executed_at,
            symbol: sym.as_str().to_owned(),
            asset_class: input.asset_class,
            side: input.side,
            quantity: input.quantity,
            unit_price: input.unit_price,
            currency: input.currency,
            usd_try_rate: input.usd_try_rate,
            unit_cost_usd,
            fee_usd: input.fee_usd,
            tax_usd: input.tax_usd,
            target_exit_mult: input.target_exit_mult,
            proposal_uuid: input.proposal_uuid,
            note: input.note,
            created_at: now,
        })
    }

    pub async fn list_fills(
        &self,
        symbol: Option<&str>,
        asset_class: Option<AssetClass>,
    ) -> Result<Vec<FillRow>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, fill_uuid, trade_date, executed_at, symbol, asset_class, side,
                    quantity, unit_price, currency, usd_try_rate, unit_cost_usd,
                    fee_usd, tax_usd, target_exit_mult, proposal_uuid, note, created_at
             FROM fills
             ORDER BY trade_date ASC, executed_at ASC, id ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let sym_filter = symbol.map(|s| s.trim().to_uppercase());
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let row = parse_fill_row(&r)?;
            if let Some(ref sf) = sym_filter {
                if !sf.is_empty() && row.symbol != *sf {
                    continue;
                }
            }
            if let Some(ac) = asset_class {
                if row.asset_class != ac {
                    continue;
                }
            }
            out.push(row);
        }
        Ok(out)
    }

    pub async fn load_ledger(&self) -> Result<Ledger, StoreError> {
        let mut conn = self.pool.acquire().await?;
        load_ledger_on_conn(&mut conn).await
    }

    pub async fn delete_demo_bars_for_symbol(&self, symbol: &str) -> Result<u64, StoreError> {
        let res = sqlx::query("DELETE FROM market_bars WHERE symbol = ?1 AND source = 'seed-demo'")
            .bind(symbol.trim().to_uppercase())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    pub async fn upsert_market_snapshot(&self, snap: &MarketSnapshotRow) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO market_snapshots (
                as_of_date, symbol, asset_class, price_usd, price_try, usd_try_rate, monthly_return, source
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(as_of_date, symbol) DO UPDATE SET
                asset_class = excluded.asset_class,
                price_usd = excluded.price_usd,
                price_try = excluded.price_try,
                usd_try_rate = excluded.usd_try_rate,
                monthly_return = excluded.monthly_return,
                source = excluded.source",
        )
        .bind(snap.as_of_date.format("%Y-%m-%d").to_string())
        .bind(&snap.symbol)
        .bind(asset_class_to_str(snap.asset_class))
        .bind(snap.price_usd.to_string())
        .bind(snap.price_try.to_string())
        .bind(snap.usd_try_rate.to_string())
        .bind(snap.monthly_return.map(|d| d.to_string()))
        .bind(&snap.source)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_latest_market_snapshots(&self) -> Result<Vec<MarketSnapshotRow>, StoreError> {
        let rows = sqlx::query(
            "SELECT s.as_of_date, s.symbol, s.asset_class, s.price_usd, s.price_try,
                    s.usd_try_rate, s.monthly_return, s.source
             FROM market_snapshots s
             INNER JOIN (
                 SELECT symbol, MAX(as_of_date) AS max_date
                 FROM market_snapshots
                 GROUP BY symbol
             ) latest ON s.symbol = latest.symbol AND s.as_of_date = latest.max_date
             ORDER BY s.symbol ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(MarketSnapshotRow {
                as_of_date: parse_date(&r.get::<String, _>(0), "as_of_date")?,
                symbol: r.get(1),
                asset_class: str_to_asset_class(&r.get::<String, _>(2))?,
                price_usd: parse_decimal(&r.get::<String, _>(3), "price_usd")?,
                price_try: parse_decimal(&r.get::<String, _>(4), "price_try")?,
                usd_try_rate: parse_decimal(&r.get::<String, _>(5), "usd_try_rate")?,
                monthly_return: r
                    .get::<Option<String>, _>(6)
                    .map(|s| parse_decimal(&s, "monthly_return"))
                    .transpose()?,
                source: r.get(7),
            });
        }
        Ok(out)
    }

    pub async fn latest_usd_try_rate(&self) -> Result<Decimal, StoreError> {
        let row = sqlx::query(
            "SELECT usd_try_rate FROM market_snapshots ORDER BY as_of_date DESC, id DESC LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await?;
        if let Some(r) = row {
            return parse_decimal(&r.get::<String, _>(0), "usd_try_rate");
        }
        Ok(Decimal::new(4450, 2))
    }

    pub async fn upsert_market_bar(&self, bar: &MarketBarRow) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO market_bars (
                bar_date, symbol, asset_class, open_usd, high_usd, low_usd, close_usd,
                usd_try_rate, source, fetched_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(symbol, bar_date) DO UPDATE SET
                asset_class = excluded.asset_class,
                open_usd = excluded.open_usd,
                high_usd = excluded.high_usd,
                low_usd = excluded.low_usd,
                close_usd = excluded.close_usd,
                usd_try_rate = excluded.usd_try_rate,
                source = excluded.source,
                fetched_at = excluded.fetched_at",
        )
        .bind(bar.bar_date.format("%Y-%m-%d").to_string())
        .bind(&bar.symbol)
        .bind(asset_class_to_str(bar.asset_class))
        .bind(bar.open_usd.to_string())
        .bind(bar.high_usd.to_string())
        .bind(bar.low_usd.to_string())
        .bind(bar.close_usd.to_string())
        .bind(bar.usd_try_rate.to_string())
        .bind(&bar.source)
        .bind(bar.fetched_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn upsert_market_bars_batch(&self, bars: &[MarketBarRow]) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        for bar in bars {
            sqlx::query(
                "INSERT INTO market_bars (
                    bar_date, symbol, asset_class, open_usd, high_usd, low_usd, close_usd,
                    usd_try_rate, source, fetched_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(symbol, bar_date) DO UPDATE SET
                    asset_class = excluded.asset_class,
                    open_usd = excluded.open_usd,
                    high_usd = excluded.high_usd,
                    low_usd = excluded.low_usd,
                    close_usd = excluded.close_usd,
                    usd_try_rate = excluded.usd_try_rate,
                    source = excluded.source,
                    fetched_at = excluded.fetched_at",
            )
            .bind(bar.bar_date.format("%Y-%m-%d").to_string())
            .bind(&bar.symbol)
            .bind(asset_class_to_str(bar.asset_class))
            .bind(bar.open_usd.to_string())
            .bind(bar.high_usd.to_string())
            .bind(bar.low_usd.to_string())
            .bind(bar.close_usd.to_string())
            .bind(bar.usd_try_rate.to_string())
            .bind(&bar.source)
            .bind(bar.fetched_at.to_rfc3339())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn list_market_bars(&self, symbol: &str) -> Result<Vec<MarketBarRow>, StoreError> {
        let rows = sqlx::query(
            "SELECT bar_date, symbol, asset_class, open_usd, high_usd, low_usd, close_usd,
                    usd_try_rate, source, fetched_at
             FROM market_bars
             WHERE symbol = ?1
             ORDER BY bar_date ASC",
        )
        .bind(symbol.trim().to_uppercase())
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(MarketBarRow {
                bar_date: parse_date(&r.get::<String, _>(0), "bar_date")?,
                symbol: r.get(1),
                asset_class: str_to_asset_class(&r.get::<String, _>(2))?,
                open_usd: parse_decimal(&r.get::<String, _>(3), "open_usd")?,
                high_usd: parse_decimal(&r.get::<String, _>(4), "high_usd")?,
                low_usd: parse_decimal(&r.get::<String, _>(5), "low_usd")?,
                close_usd: parse_decimal(&r.get::<String, _>(6), "close_usd")?,
                usd_try_rate: parse_decimal(&r.get::<String, _>(7), "usd_try_rate")?,
                source: r.get(8),
                fetched_at: parse_dt(&r.get::<String, _>(9), "fetched_at")?,
            });
        }
        Ok(out)
    }

    pub async fn list_all_bar_symbols(&self) -> Result<Vec<String>, StoreError> {
        let rows = sqlx::query("SELECT DISTINCT symbol FROM market_bars ORDER BY symbol ASC")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.into_iter().map(|r| r.get::<String, _>(0)).collect())
    }

    pub async fn upsert_watchlist(&self, item: &WatchlistRow) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO watchlists (
                symbol, asset_class, category, target_buy_usd, base_monthly_qty,
                target_exit_mult, note, enabled, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(symbol) DO UPDATE SET
                asset_class = excluded.asset_class,
                category = excluded.category,
                target_buy_usd = excluded.target_buy_usd,
                base_monthly_qty = excluded.base_monthly_qty,
                target_exit_mult = excluded.target_exit_mult,
                note = excluded.note,
                enabled = excluded.enabled,
                updated_at = excluded.updated_at",
        )
        .bind(&item.symbol)
        .bind(asset_class_to_str(item.asset_class))
        .bind(&item.category)
        .bind(item.target_buy_usd.map(|d| d.to_string()))
        .bind(item.base_monthly_qty.map(|d| d.to_string()))
        .bind(item.target_exit_mult.map(|d| d.to_string()))
        .bind(&item.note)
        .bind(if item.enabled { 1_i64 } else { 0_i64 })
        .bind(item.updated_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete_watchlist(&self, symbol: &str) -> Result<(), StoreError> {
        let sym = symbol.trim().to_uppercase();
        sqlx::query("DELETE FROM watchlists WHERE symbol = ?1")
            .bind(&sym)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn list_watchlists(&self) -> Result<Vec<WatchlistRow>, StoreError> {
        let rows = sqlx::query(
            "SELECT symbol, asset_class, category, target_buy_usd, base_monthly_qty,
                    target_exit_mult, note, enabled, updated_at
             FROM watchlists
             WHERE enabled = 1
             ORDER BY asset_class ASC, symbol ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(WatchlistRow {
                symbol: r.get(0),
                asset_class: str_to_asset_class(&r.get::<String, _>(1))?,
                category: r.get(2),
                target_buy_usd: r
                    .get::<Option<String>, _>(3)
                    .map(|s| parse_decimal(&s, "target_buy_usd"))
                    .transpose()?,
                base_monthly_qty: r
                    .get::<Option<String>, _>(4)
                    .map(|s| parse_decimal(&s, "base_monthly_qty"))
                    .transpose()?,
                target_exit_mult: r
                    .get::<Option<String>, _>(5)
                    .map(|s| parse_decimal(&s, "target_exit_mult"))
                    .transpose()?,
                note: r.get(6),
                enabled: r.get::<i64, _>(7) != 0,
                updated_at: parse_dt(&r.get::<String, _>(8), "updated_at")?,
            });
        }
        Ok(out)
    }

    pub async fn list_bes_rebalances(
        &self,
        calendar_year: i32,
    ) -> Result<Vec<BesRebalanceRow>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, account_name, calendar_year, occurred_at, from_allocation, to_allocation, note
             FROM bes_rebalance_events
             WHERE calendar_year = ?1
             ORDER BY occurred_at DESC",
        )
        .bind(calendar_year)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(BesRebalanceRow {
                id: r.get(0),
                account_name: r.get(1),
                calendar_year: r.get(2),
                occurred_at: parse_dt(&r.get::<String, _>(3), "occurred_at")?,
                from_allocation: r.get(4),
                to_allocation: r.get(5),
                note: r.get(6),
            });
        }
        Ok(out)
    }

    pub async fn insert_bes_rebalance(
        &self,
        input: NewBesRebalance,
        actor: &str,
    ) -> Result<BesRebalanceRow, StoreError> {
        self.insert_bes_rebalance_with_limit(input, None, actor)
            .await
    }

    pub async fn insert_bes_rebalance_with_limit(
        &self,
        input: NewBesRebalance,
        max_per_year: Option<u32>,
        actor: &str,
    ) -> Result<BesRebalanceRow, StoreError> {
        if input.account_name.trim().is_empty() {
            return Err(StoreError::Validation(
                "account_name cannot be empty".to_owned(),
            ));
        }
        let now = Utc::now();
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(limit) = max_per_year {
            let count_row =
                sqlx::query("SELECT COUNT(*) FROM bes_rebalance_events WHERE calendar_year = ?1")
                    .bind(input.calendar_year)
                    .fetch_one(&mut *tx)
                    .await?;
            let used: i64 = count_row.get(0);
            if used >= i64::from(limit) {
                return Err(StoreError::Validation(format!(
                    "Yıllık BES fon dağılım değişikliği limiti ({limit}) doldu (R-07-02)."
                )));
            }
        }
        let id = sqlx::query(
            "INSERT INTO bes_rebalance_events (
                account_name, calendar_year, occurred_at, from_allocation, to_allocation, note
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .bind(&input.account_name)
        .bind(input.calendar_year)
        .bind(now.to_rfc3339())
        .bind(&input.from_allocation)
        .bind(&input.to_allocation)
        .bind(&input.note)
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();

        let payload = serde_json::json!({
            "id": id,
            "account_name": input.account_name,
            "calendar_year": input.calendar_year,
            "from_allocation": input.from_allocation,
            "to_allocation": input.to_allocation,
            "note": input.note,
        })
        .to_string();
        append_audit_in_tx(
            &mut tx,
            "BES_REBALANCE_RECORDED",
            actor,
            &format!("bes-{id}"),
            &payload,
        )
        .await?;
        tx.commit().await?;

        Ok(BesRebalanceRow {
            id,
            account_name: input.account_name,
            calendar_year: input.calendar_year,
            occurred_at: now,
            from_allocation: input.from_allocation,
            to_allocation: input.to_allocation,
            note: input.note,
        })
    }

    pub async fn insert_proposal(
        &self,
        proposal: &OrderProposal,
        actor: &str,
    ) -> Result<ProposalRecord, StoreError> {
        let mut tx = self.pool.begin().await?;
        let rec = insert_proposal_in_tx(&mut tx, proposal, actor).await?;
        tx.commit().await?;
        Ok(rec)
    }

    pub async fn list_proposals(
        &self,
        status: Option<ProposalStatus>,
    ) -> Result<Vec<ProposalRecord>, StoreError> {
        let rows = sqlx::query(
            "SELECT proposal_uuid, created_at, status, proposal_kind, symbol, asset_class,
                    suggested_qty, suggested_amount_usd, triggered_rule_ids, evidence_json,
                    psychology_checks, rationale, decided_at, decision_note
             FROM order_proposals
             ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let rec = parse_proposal_row(&r)?;
            if let Some(st) = status {
                if rec.status != st {
                    continue;
                }
            }
            out.push(rec);
        }
        Ok(out)
    }

    pub async fn get_proposal(&self, uuid: &str) -> Result<Option<ProposalRecord>, StoreError> {
        let row = sqlx::query(
            "SELECT proposal_uuid, created_at, status, proposal_kind, symbol, asset_class,
                    suggested_qty, suggested_amount_usd, triggered_rule_ids, evidence_json,
                    psychology_checks, rationale, decided_at, decision_note
             FROM order_proposals
             WHERE proposal_uuid = ?1",
        )
        .bind(uuid)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|r| parse_proposal_row(&r)).transpose()
    }

    pub async fn approve_proposal(
        &self,
        uuid: &str,
        acks: Vec<PsychologyCheck>,
        decision_note: Option<String>,
        actor: &str,
    ) -> Result<ProposalRecord, StoreError> {
        if acks.is_empty() || acks.iter().any(|c| !c.acknowledged) {
            return Err(StoreError::Validation(
                "Tüm psikoloji kontrol soruları açıkça onaylanmalıdır (acknowledged: true)."
                    .to_owned(),
            ));
        }

        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let row = sqlx::query(
            "SELECT proposal_uuid, created_at, status, proposal_kind, symbol, asset_class,
                    suggested_qty, suggested_amount_usd, triggered_rule_ids, evidence_json,
                    psychology_checks, rationale, decided_at, decision_note
             FROM order_proposals
             WHERE proposal_uuid = ?1",
        )
        .bind(uuid)
        .fetch_optional(&mut *tx)
        .await?;

        let mut rec = match row {
            Some(r) => parse_proposal_row(&r)?,
            None => return Err(StoreError::NotFound(format!("proposal `{uuid}`"))),
        };
        if rec.status != ProposalStatus::Pending {
            return Err(StoreError::Conflict(format!(
                "proposal `{uuid}` is already in status {:?}",
                rec.status
            )));
        }
        for req_chk in &rec.psychology_checks {
            let matched = acks
                .iter()
                .any(|a| a.question.trim() == req_chk.question.trim() && a.acknowledged);
            if !matched {
                return Err(StoreError::Validation(format!(
                    "Zorunlu psikoloji kontrol sorusu onaylanmadı: {}",
                    req_chk.question
                )));
            }
        }
        let canonical_acks: Vec<PsychologyCheck> = rec
            .psychology_checks
            .iter()
            .map(|q| PsychologyCheck {
                question: q.question.clone(),
                acknowledged: true,
            })
            .collect();

        let now = Utc::now();
        let acks_json = serde_json::to_string(&canonical_acks)?;
        sqlx::query(
            "UPDATE order_proposals
             SET status = 'APPROVED', psychology_checks = ?1, decided_at = ?2, decision_note = ?3
             WHERE proposal_uuid = ?4",
        )
        .bind(&acks_json)
        .bind(now.to_rfc3339())
        .bind(&decision_note)
        .bind(uuid)
        .execute(&mut *tx)
        .await?;

        let payload = serde_json::json!({
            "proposal_uuid": uuid,
            "symbol": rec.symbol,
            "status": "APPROVED",
            "psychology_checks": canonical_acks,
            "decision_note": decision_note,
            "manual_execution_only": true
        })
        .to_string();
        append_audit_in_tx(&mut tx, "PROPOSAL_APPROVED", actor, uuid, &payload).await?;
        tx.commit().await?;

        rec.status = ProposalStatus::Approved;
        rec.psychology_checks = canonical_acks;
        rec.decided_at = Some(now);
        rec.decision_note = decision_note;
        Ok(rec)
    }

    pub async fn reject_proposal(
        &self,
        uuid: &str,
        decision_note: String,
        actor: &str,
    ) -> Result<ProposalRecord, StoreError> {
        if decision_note.trim().is_empty() {
            return Err(StoreError::Validation(
                "Reddetme gerekçesi (decision_note) boş olamaz.".to_owned(),
            ));
        }

        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let row = sqlx::query(
            "SELECT proposal_uuid, created_at, status, proposal_kind, symbol, asset_class,
                    suggested_qty, suggested_amount_usd, triggered_rule_ids, evidence_json,
                    psychology_checks, rationale, decided_at, decision_note
             FROM order_proposals
             WHERE proposal_uuid = ?1",
        )
        .bind(uuid)
        .fetch_optional(&mut *tx)
        .await?;

        let mut rec = match row {
            Some(r) => parse_proposal_row(&r)?,
            None => return Err(StoreError::NotFound(format!("proposal `{uuid}`"))),
        };
        if rec.status != ProposalStatus::Pending {
            return Err(StoreError::Conflict(format!(
                "proposal `{uuid}` is already in status {:?}",
                rec.status
            )));
        }

        let now = Utc::now();
        sqlx::query(
            "UPDATE order_proposals
             SET status = 'REJECTED', decided_at = ?1, decision_note = ?2
             WHERE proposal_uuid = ?3",
        )
        .bind(now.to_rfc3339())
        .bind(&decision_note)
        .bind(uuid)
        .execute(&mut *tx)
        .await?;

        let payload = serde_json::json!({
            "proposal_uuid": uuid,
            "symbol": rec.symbol,
            "status": "REJECTED",
            "decision_note": decision_note,
        })
        .to_string();
        append_audit_in_tx(&mut tx, "PROPOSAL_REJECTED", actor, uuid, &payload).await?;
        tx.commit().await?;

        rec.status = ProposalStatus::Rejected;
        rec.decided_at = Some(now);
        rec.decision_note = Some(decision_note);
        Ok(rec)
    }

    pub async fn append_audit_event(
        &self,
        event_type: &str,
        actor: &str,
        entity_ref: &str,
        payload_json: &str,
    ) -> Result<AuditEvent, StoreError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let ev = append_audit_in_tx(&mut tx, event_type, actor, entity_ref, payload_json).await?;
        tx.commit().await?;
        Ok(ev)
    }

    pub async fn list_audit_log(&self) -> Result<Vec<AuditEvent>, StoreError> {
        let rows = sqlx::query(
            "SELECT seq, event_uuid, occurred_at, event_type, actor, entity_ref, payload_json, prev_hash, entry_hash
             FROM audit_log
             ORDER BY seq ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let seq_i64: i64 = r.get(0);
            let seq = u64::try_from(seq_i64).map_err(|_| StoreError::InvalidData {
                column: "seq",
                detail: seq_i64.to_string(),
            })?;
            out.push(AuditEvent {
                seq,
                event_id: r.get(1),
                occurred_at: parse_dt(&r.get::<String, _>(2), "occurred_at")?,
                event_type: r.get(3),
                actor: r.get(4),
                entity_ref: r.get(5),
                payload_json: r.get(6),
                prev_hash: r.get(7),
                entry_hash: r.get(8),
            });
        }
        Ok(out)
    }

    pub async fn verify_audit_chain(&self) -> Result<AuditChainStatus, StoreError> {
        let events = self.list_audit_log().await?;
        let latest_hash = events
            .last()
            .map(|e| e.entry_hash.clone())
            .unwrap_or_else(|| AuditChain::GENESIS_HASH.to_owned());
        match AuditChain::verify(&events) {
            Ok(()) => Ok(AuditChainStatus {
                chain_valid: true,
                total_events: events.len(),
                latest_hash,
                error_message: None,
            }),
            Err(err) => Ok(AuditChainStatus {
                chain_valid: false,
                total_events: events.len(),
                latest_hash,
                error_message: Some(err.to_string()),
            }),
        }
    }
}

pub(crate) async fn insert_proposal_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    proposal: &OrderProposal,
    actor: &str,
) -> Result<ProposalRecord, StoreError> {
    let rules_json = serde_json::to_string(&proposal.triggered_rule_ids)?;
    let ev_json = serde_json::to_string(&proposal.evidence)?;
    let psych_json = serde_json::to_string(&proposal.psychology_checks)?;

    sqlx::query(
        "INSERT OR REPLACE INTO order_proposals (
            proposal_uuid, created_at, status, proposal_kind, symbol, asset_class,
            suggested_qty, suggested_amount_usd, triggered_rule_ids, evidence_json,
            psychology_checks, rationale, decided_at, decision_note
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, NULL, NULL)",
    )
    .bind(&proposal.proposal_id)
    .bind(proposal.created_at.to_rfc3339())
    .bind(proposal_status_to_str(proposal.status))
    .bind(proposal_kind_to_str(proposal.kind))
    .bind(proposal.symbol.as_str())
    .bind(asset_class_to_str(proposal.asset_class))
    .bind(proposal.suggested_qty.map(|q| q.value().to_string()))
    .bind(proposal.suggested_amount_usd.map(|d| d.to_string()))
    .bind(&rules_json)
    .bind(&ev_json)
    .bind(&psych_json)
    .bind(&proposal.rationale)
    .execute(&mut **tx)
    .await?;

    let payload = serde_json::json!({
        "proposal_uuid": proposal.proposal_id,
        "kind": proposal_kind_to_str(proposal.kind),
        "symbol": proposal.symbol.as_str(),
        "triggered_rule_ids": proposal.triggered_rule_ids,
    })
    .to_string();
    append_audit_in_tx(
        tx,
        "PROPOSAL_CREATED",
        actor,
        &proposal.proposal_id,
        &payload,
    )
    .await?;

    Ok(ProposalRecord {
        proposal_uuid: proposal.proposal_id.clone(),
        created_at: proposal.created_at,
        status: proposal.status,
        proposal_kind: proposal.kind,
        symbol: proposal.symbol.as_str().to_owned(),
        asset_class: proposal.asset_class,
        suggested_qty: proposal.suggested_qty.map(|q| q.value()),
        suggested_amount_usd: proposal.suggested_amount_usd,
        triggered_rule_ids: proposal.triggered_rule_ids.clone(),
        evidence: proposal.evidence.clone(),
        psychology_checks: proposal.psychology_checks.clone(),
        rationale: proposal.rationale.clone(),
        decided_at: None,
        decision_note: None,
    })
}

pub(crate) async fn append_audit_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    event_type: &str,
    actor: &str,
    entity_ref: &str,
    payload_json: &str,
) -> Result<AuditEvent, StoreError> {
    let last = sqlx::query("SELECT seq, entry_hash FROM audit_log ORDER BY seq DESC LIMIT 1")
        .fetch_optional(&mut **tx)
        .await?;

    let (next_seq, prev_hash) = match last {
        Some(r) => {
            let prev_seq: i64 = r.get(0);
            let prev_u64 = u64::try_from(prev_seq).map_err(|_| StoreError::InvalidData {
                column: "seq",
                detail: prev_seq.to_string(),
            })?;
            (prev_u64 + 1, r.get::<String, _>(1))
        }
        None => (1_u64, AuditChain::GENESIS_HASH.to_owned()),
    };

    let event_uuid = format!("evt-{}", Uuid::new_v4());
    let occurred_at = Utc::now();
    let ts_str = occurred_at.to_rfc3339();

    let entry_hash = AuditChain::compute_entry_hash(AuditHashFields {
        seq: next_seq,
        event_id: &event_uuid,
        occurred_at_rfc3339: &ts_str,
        event_type,
        actor,
        entity_ref,
        payload_json,
        prev_hash: &prev_hash,
    });

    let seq_i64 = i64::try_from(next_seq).map_err(|_| StoreError::ArithmeticOverflow)?;
    sqlx::query(
        "INSERT INTO audit_log (
            seq, event_uuid, occurred_at, event_type, actor, entity_ref, payload_json, prev_hash, entry_hash
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )
    .bind(seq_i64)
    .bind(&event_uuid)
    .bind(&ts_str)
    .bind(event_type)
    .bind(actor)
    .bind(entity_ref)
    .bind(payload_json)
    .bind(&prev_hash)
    .bind(&entry_hash)
    .execute(&mut **tx)
    .await?;

    Ok(AuditEvent {
        seq: next_seq,
        event_id: event_uuid,
        occurred_at,
        event_type: event_type.to_owned(),
        actor: actor.to_owned(),
        entity_ref: entity_ref.to_owned(),
        payload_json: payload_json.to_owned(),
        prev_hash,
        entry_hash,
    })
}

fn default_bucket_for_asset(asset_class: AssetClass) -> CashBucket {
    match asset_class {
        AssetClass::Bes => CashBucket::BesCash,
        AssetClass::Gold | AssetClass::Silver | AssetClass::Platinum | AssetClass::Eurobond => {
            CashBucket::OpportunityFund
        }
        AssetClass::BistEquity | AssetClass::Fund | AssetClass::Cash => CashBucket::BrokerCash,
    }
}

fn parse_cash_row(r: &sqlx::sqlite::SqliteRow) -> Result<CashLedgerRow, StoreError> {
    Ok(CashLedgerRow {
        id: r.get(0),
        entry_uuid: r.get(1),
        occurred_at: parse_dt(&r.get::<String, _>(2), "occurred_at")?,
        account_bucket: str_to_cash_bucket(&r.get::<String, _>(3))?,
        entry_type: str_to_cash_entry_type(&r.get::<String, _>(4))?,
        currency: str_to_currency(&r.get::<String, _>(5))?,
        amount: parse_decimal(&r.get::<String, _>(6), "amount")?,
        usd_try_rate: parse_decimal(&r.get::<String, _>(7), "usd_try_rate")?,
        amount_usd: parse_decimal(&r.get::<String, _>(8), "amount_usd")?,
        related_fill_id: r.get(9),
        note: r.get(10),
        created_at: parse_dt(&r.get::<String, _>(11), "created_at")?,
    })
}

fn parse_fill_row(r: &sqlx::sqlite::SqliteRow) -> Result<FillRow, StoreError> {
    Ok(FillRow {
        id: r.get(0),
        fill_uuid: r.get(1),
        trade_date: parse_date(&r.get::<String, _>(2), "trade_date")?,
        executed_at: parse_dt(&r.get::<String, _>(3), "executed_at")?,
        symbol: r.get(4),
        asset_class: str_to_asset_class(&r.get::<String, _>(5))?,
        side: str_to_side(&r.get::<String, _>(6))?,
        quantity: parse_decimal(&r.get::<String, _>(7), "quantity")?,
        unit_price: parse_decimal(&r.get::<String, _>(8), "unit_price")?,
        currency: str_to_currency(&r.get::<String, _>(9))?,
        usd_try_rate: parse_decimal(&r.get::<String, _>(10), "usd_try_rate")?,
        unit_cost_usd: parse_decimal(&r.get::<String, _>(11), "unit_cost_usd")?,
        fee_usd: parse_decimal(&r.get::<String, _>(12), "fee_usd")?,
        tax_usd: parse_decimal(&r.get::<String, _>(13), "tax_usd")?,
        target_exit_mult: r
            .get::<Option<String>, _>(14)
            .map(|s| parse_decimal(&s, "target_exit_mult"))
            .transpose()?,
        proposal_uuid: r.get(15),
        note: r.get(16),
        created_at: parse_dt(&r.get::<String, _>(17), "created_at")?,
    })
}

fn parse_proposal_row(r: &sqlx::sqlite::SqliteRow) -> Result<ProposalRecord, StoreError> {
    let triggered_rule_ids: Vec<String> = serde_json::from_str(&r.get::<String, _>(8))?;
    let evidence: Vec<RuleEvidenceRef> = serde_json::from_str(&r.get::<String, _>(9))?;
    let psychology_checks: Vec<PsychologyCheck> = serde_json::from_str(&r.get::<String, _>(10))?;
    Ok(ProposalRecord {
        proposal_uuid: r.get(0),
        created_at: parse_dt(&r.get::<String, _>(1), "created_at")?,
        status: str_to_proposal_status(&r.get::<String, _>(2))?,
        proposal_kind: str_to_proposal_kind(&r.get::<String, _>(3))?,
        symbol: r.get(4),
        asset_class: str_to_asset_class(&r.get::<String, _>(5))?,
        suggested_qty: r
            .get::<Option<String>, _>(6)
            .map(|s| parse_decimal(&s, "suggested_qty"))
            .transpose()?,
        suggested_amount_usd: r
            .get::<Option<String>, _>(7)
            .map(|s| parse_decimal(&s, "suggested_amount_usd"))
            .transpose()?,
        triggered_rule_ids,
        evidence,
        psychology_checks,
        rationale: r.get(11),
        decided_at: r
            .get::<Option<String>, _>(12)
            .map(|s| parse_dt(&s, "decided_at"))
            .transpose()?,
        decision_note: r.get(13),
    })
}

fn parse_decimal(raw: &str, column: &'static str) -> Result<Decimal, StoreError> {
    Decimal::from_str(raw.trim()).map_err(|e| StoreError::InvalidData {
        column,
        detail: e.to_string(),
    })
}

fn parse_date(raw: &str, column: &'static str) -> Result<NaiveDate, StoreError> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").map_err(|e| StoreError::InvalidData {
        column,
        detail: e.to_string(),
    })
}

fn parse_dt(raw: &str, column: &'static str) -> Result<DateTime<Utc>, StoreError> {
    DateTime::parse_from_rfc3339(raw.trim())
        .map(|d| d.with_timezone(&Utc))
        .map_err(|e| StoreError::InvalidData {
            column,
            detail: e.to_string(),
        })
}

pub fn cash_bucket_to_str(b: CashBucket) -> &'static str {
    match b {
        CashBucket::DailyCash => "DAILY_CASH",
        CashBucket::EmergencyShort => "EMERGENCY_SHORT",
        CashBucket::EmergencyLong => "EMERGENCY_LONG",
        CashBucket::OpportunityFund => "OPPORTUNITY_FUND",
        CashBucket::BrokerCash => "BROKER_CASH",
        CashBucket::BesCash => "BES_CASH",
        CashBucket::EurobondCoupon => "EUROBOND_COUPON",
    }
}

pub fn str_to_cash_bucket(s: &str) -> Result<CashBucket, StoreError> {
    match s {
        "DAILY_CASH" => Ok(CashBucket::DailyCash),
        "EMERGENCY_SHORT" => Ok(CashBucket::EmergencyShort),
        "EMERGENCY_LONG" => Ok(CashBucket::EmergencyLong),
        "OPPORTUNITY_FUND" => Ok(CashBucket::OpportunityFund),
        "BROKER_CASH" => Ok(CashBucket::BrokerCash),
        "BES_CASH" => Ok(CashBucket::BesCash),
        "EUROBOND_COUPON" => Ok(CashBucket::EurobondCoupon),
        _ => Err(StoreError::InvalidData {
            column: "account_bucket",
            detail: s.to_owned(),
        }),
    }
}

pub fn cash_entry_type_to_str(t: CashEntryType) -> &'static str {
    match t {
        CashEntryType::Deposit => "DEPOSIT",
        CashEntryType::Withdrawal => "WITHDRAWAL",
        CashEntryType::BuySettlement => "BUY_SETTLEMENT",
        CashEntryType::SellSettlement => "SELL_SETTLEMENT",
        CashEntryType::CouponIncome => "COUPON_INCOME",
        CashEntryType::DividendIncome => "DIVIDEND_INCOME",
        CashEntryType::Fee => "FEE",
        CashEntryType::Tax => "TAX",
        CashEntryType::TransferIn => "TRANSFER_IN",
        CashEntryType::TransferOut => "TRANSFER_OUT",
    }
}

pub fn str_to_cash_entry_type(s: &str) -> Result<CashEntryType, StoreError> {
    match s {
        "DEPOSIT" => Ok(CashEntryType::Deposit),
        "WITHDRAWAL" => Ok(CashEntryType::Withdrawal),
        "BUY_SETTLEMENT" => Ok(CashEntryType::BuySettlement),
        "SELL_SETTLEMENT" => Ok(CashEntryType::SellSettlement),
        "COUPON_INCOME" => Ok(CashEntryType::CouponIncome),
        "DIVIDEND_INCOME" => Ok(CashEntryType::DividendIncome),
        "FEE" => Ok(CashEntryType::Fee),
        "TAX" => Ok(CashEntryType::Tax),
        "TRANSFER_IN" => Ok(CashEntryType::TransferIn),
        "TRANSFER_OUT" => Ok(CashEntryType::TransferOut),
        _ => Err(StoreError::InvalidData {
            column: "entry_type",
            detail: s.to_owned(),
        }),
    }
}

pub fn currency_to_str(c: Currency) -> &'static str {
    match c {
        Currency::Try => "TRY",
        Currency::Usd => "USD",
    }
}

pub fn str_to_currency(s: &str) -> Result<Currency, StoreError> {
    match s {
        "TRY" => Ok(Currency::Try),
        "USD" => Ok(Currency::Usd),
        _ => Err(StoreError::InvalidData {
            column: "currency",
            detail: s.to_owned(),
        }),
    }
}

pub fn asset_class_to_str(a: AssetClass) -> &'static str {
    match a {
        AssetClass::BistEquity => "BIST_EQUITY",
        AssetClass::Fund => "FUND",
        AssetClass::Bes => "BES",
        AssetClass::Gold => "GOLD",
        AssetClass::Silver => "SILVER",
        AssetClass::Platinum => "PLATINUM",
        AssetClass::Eurobond => "EUROBOND",
        AssetClass::Cash => "CASH",
    }
}

pub fn str_to_asset_class(s: &str) -> Result<AssetClass, StoreError> {
    match s {
        "BIST_EQUITY" => Ok(AssetClass::BistEquity),
        "FUND" => Ok(AssetClass::Fund),
        "BES" => Ok(AssetClass::Bes),
        "GOLD" => Ok(AssetClass::Gold),
        "SILVER" => Ok(AssetClass::Silver),
        "PLATINUM" => Ok(AssetClass::Platinum),
        "EUROBOND" => Ok(AssetClass::Eurobond),
        "CASH" => Ok(AssetClass::Cash),
        _ => Err(StoreError::InvalidData {
            column: "asset_class",
            detail: s.to_owned(),
        }),
    }
}

pub fn side_to_str(s: Side) -> &'static str {
    match s {
        Side::Buy => "BUY",
        Side::Sell => "SELL",
    }
}

pub fn str_to_side(s: &str) -> Result<Side, StoreError> {
    match s {
        "BUY" => Ok(Side::Buy),
        "SELL" => Ok(Side::Sell),
        _ => Err(StoreError::InvalidData {
            column: "side",
            detail: s.to_owned(),
        }),
    }
}

pub fn proposal_status_to_str(s: ProposalStatus) -> &'static str {
    match s {
        ProposalStatus::Pending => "PENDING",
        ProposalStatus::Approved => "APPROVED",
        ProposalStatus::Rejected => "REJECTED",
        ProposalStatus::Executed => "EXECUTED",
        ProposalStatus::Expired => "EXPIRED",
    }
}

pub fn str_to_proposal_status(s: &str) -> Result<ProposalStatus, StoreError> {
    match s {
        "PENDING" => Ok(ProposalStatus::Pending),
        "APPROVED" => Ok(ProposalStatus::Approved),
        "REJECTED" => Ok(ProposalStatus::Rejected),
        "EXECUTED" => Ok(ProposalStatus::Executed),
        "EXPIRED" => Ok(ProposalStatus::Expired),
        _ => Err(StoreError::InvalidData {
            column: "status",
            detail: s.to_owned(),
        }),
    }
}

pub fn proposal_kind_to_str(k: ProposalKind) -> &'static str {
    match k {
        ProposalKind::HunterBuy => "HUNTER_BUY",
        ProposalKind::StagedSell => "STAGED_SELL",
        ProposalKind::BasketTransfer => "BASKET_TRANSFER",
        ProposalKind::FundMonthlyAlloc => "FUND_MONTHLY_ALLOC",
        ProposalKind::BesRebalance => "BES_REBALANCE",
        ProposalKind::MetalParity => "METAL_PARITY",
        ProposalKind::EurobondCouponSplit => "EUROBOND_COUPON_SPLIT",
        ProposalKind::ReserveAlert => "RESERVE_ALERT",
    }
}

pub fn str_to_proposal_kind(s: &str) -> Result<ProposalKind, StoreError> {
    match s {
        "HUNTER_BUY" => Ok(ProposalKind::HunterBuy),
        "STAGED_SELL" => Ok(ProposalKind::StagedSell),
        "BASKET_TRANSFER" => Ok(ProposalKind::BasketTransfer),
        "FUND_MONTHLY_ALLOC" => Ok(ProposalKind::FundMonthlyAlloc),
        "BES_REBALANCE" => Ok(ProposalKind::BesRebalance),
        "METAL_PARITY" => Ok(ProposalKind::MetalParity),
        "EUROBOND_COUPON_SPLIT" => Ok(ProposalKind::EurobondCouponSplit),
        "RESERVE_ALERT" => Ok(ProposalKind::ReserveAlert),
        _ => Err(StoreError::InvalidData {
            column: "proposal_kind",
            detail: s.to_owned(),
        }),
    }
}

async fn load_ledger_in_tx(tx: &mut Transaction<'_, Sqlite>) -> Result<Ledger, StoreError> {
    load_ledger_on_conn(tx).await
}

async fn load_ledger_on_conn(conn: &mut sqlx::SqliteConnection) -> Result<Ledger, StoreError> {
    let fill_rows = sqlx::query(
        "SELECT id, fill_uuid, trade_date, executed_at, symbol, asset_class, side,
                quantity, unit_price, currency, usd_try_rate, unit_cost_usd,
                fee_usd, tax_usd, target_exit_mult, proposal_uuid, note, created_at
         FROM fills
         ORDER BY trade_date ASC, executed_at ASC, id ASC",
    )
    .fetch_all(&mut *conn)
    .await?;

    let cash_rows = sqlx::query(
        "SELECT id, entry_uuid, occurred_at, account_bucket, entry_type,
                currency, amount, usd_try_rate, amount_usd, related_fill_id, note, created_at
         FROM cash_ledger
         ORDER BY occurred_at ASC, id ASC",
    )
    .fetch_all(&mut *conn)
    .await?;

    let mut fill_id_map = std::collections::BTreeMap::new();
    let mut ledger = Ledger::new();
    for r in fill_rows {
        let f = parse_fill_row(&r)?;
        fill_id_map.insert(f.id, f.fill_uuid.clone());
        ledger.append_fill(Fill {
            fill_id: f.fill_uuid,
            trade_date: f.trade_date,
            executed_at: f.executed_at,
            symbol: Symbol::new(&f.symbol)?,
            asset_class: f.asset_class,
            side: f.side,
            quantity: Quantity::new_positive(f.quantity)?,
            unit_price: Money::new(f.unit_price, f.currency),
            usd_try_rate: f.usd_try_rate,
            unit_cost_usd: f.unit_cost_usd,
            fee_usd: f.fee_usd,
            tax_usd: f.tax_usd,
            target_exit_mult: f.target_exit_mult,
            proposal_id: f.proposal_uuid,
            note: f.note,
        })?;
    }
    for r in cash_rows {
        let c = parse_cash_row(&r)?;
        let related = c
            .related_fill_id
            .and_then(|fid| fill_id_map.get(&fid).cloned());
        ledger.append_cash(CashLedgerEntry {
            entry_id: c.entry_uuid,
            occurred_at: c.occurred_at,
            bucket: c.account_bucket,
            entry_type: c.entry_type,
            amount: Money::new(c.amount, c.currency),
            usd_try_rate: c.usd_try_rate,
            amount_usd: c.amount_usd,
            related_fill_id: related,
            note: c.note,
        })?;
    }
    Ok(ledger)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    const DEMO_TOML: &str = include_str!("../../../config/demo.toml");
    const RULES_YAML: &str = include_str!("../../../rules/lacin-rules-v1.yaml");

    fn dec(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap_or(Decimal::ZERO)
    }

    #[tokio::test]
    async fn demo_seed_and_audit_chain_verification() -> Result<(), Box<dyn std::error::Error>> {
        let store = Store::connect_in_memory().await?;
        let cfg = AppConfig::from_toml_str(DEMO_TOML)?;
        let catalog = rules::RuleCatalog::from_yaml_str(RULES_YAML)?;

        let seeded = seed::seed_demo_if_empty(&store, &cfg, &catalog).await?;
        assert!(seeded, "first run should seed demo database");

        let seeded_again = seed::seed_demo_if_empty(&store, &cfg, &catalog).await?;
        assert!(!seeded_again, "second run must be idempotent");

        let audit = store.verify_audit_chain().await?;
        assert!(
            audit.chain_valid,
            "audit chain failed: {:?}",
            audit.error_message
        );
        assert!(audit.total_events >= 10);

        let fills = store.list_fills(None, None).await?;
        assert!(fills.len() >= 10);

        let proposals = store.list_proposals(Some(ProposalStatus::Pending)).await?;
        assert!(!proposals.is_empty());

        // Approve first proposal and re-verify audit chain
        let p0 = &proposals[0];
        let acks: Vec<PsychologyCheck> = p0
            .psychology_checks
            .iter()
            .map(|c| PsychologyCheck {
                question: c.question.clone(),
                acknowledged: true,
            })
            .collect();
        let approved = store
            .approve_proposal(
                &p0.proposal_uuid,
                acks,
                Some("Planlı onay".to_owned()),
                "user",
            )
            .await?;
        assert_eq!(approved.status, ProposalStatus::Approved);

        let audit_after = store.verify_audit_chain().await?;
        assert!(audit_after.chain_valid);
        assert_eq!(audit_after.total_events, audit.total_events + 1);

        // Verify ledger reconciliation succeeds with 0 mismatch
        let ledger = store.load_ledger().await?;
        let buckets = ledger.reconcile_cash()?;
        assert!(buckets.contains_key(&CashBucket::OpportunityFund));
        assert!(
            buckets
                .get(&CashBucket::EmergencyShort)
                .copied()
                .unwrap_or(Decimal::ZERO)
                >= dec("2500")
        );
        Ok(())
    }

    #[tokio::test]
    async fn try_fill_reconciles_without_settlement_mismatch_and_guards_edges(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let store = Store::connect_in_memory().await?;
        store
            .insert_cash_entry(
                NewCashEntry {
                    occurred_at: None,
                    account_bucket: CashBucket::OpportunityFund,
                    entry_type: CashEntryType::Deposit,
                    currency: Currency::Usd,
                    amount: dec("1000"),
                    usd_try_rate: dec("44.50"),
                    note: "Initial deposit".to_owned(),
                },
                "test",
            )
            .await?;

        // Positive WITHDRAWAL must be stored negative and reduce balance
        let wd = store
            .insert_cash_entry(
                NewCashEntry {
                    occurred_at: None,
                    account_bucket: CashBucket::OpportunityFund,
                    entry_type: CashEntryType::Withdrawal,
                    currency: Currency::Usd,
                    amount: dec("100"),
                    usd_try_rate: dec("44.50"),
                    note: "Positive withdrawal input".to_owned(),
                },
                "test",
            )
            .await?;
        assert_eq!(wd.amount_usd, dec("-100"));

        // TRY fill with non-terminating USD division (10 @ 100.00 TRY, fx = 44.50)
        let today = Utc::now().date_naive();
        store
            .insert_fill_with_settlement(
                NewFillInput {
                    trade_date: today,
                    executed_at: None,
                    symbol: "EREGL".to_owned(),
                    asset_class: AssetClass::BistEquity,
                    side: Side::Buy,
                    quantity: dec("10"),
                    unit_price: dec("100.00"),
                    currency: Currency::Try,
                    usd_try_rate: dec("44.50"),
                    fee_usd: Decimal::ZERO,
                    tax_usd: Decimal::ZERO,
                    target_exit_mult: None,
                    settlement_bucket: Some(CashBucket::OpportunityFund),
                    proposal_uuid: None,
                    note: "TRY fill test".to_owned(),
                },
                "test",
            )
            .await?;

        let ledger = store.load_ledger().await?;
        let buckets = ledger.reconcile_cash()?;
        assert!(buckets.contains_key(&CashBucket::OpportunityFund));

        // Future trade_date must be rejected
        let future = today + chrono::Duration::days(10);
        let err = store
            .insert_fill_with_settlement(
                NewFillInput {
                    trade_date: future,
                    executed_at: None,
                    symbol: "EREGL".to_owned(),
                    asset_class: AssetClass::BistEquity,
                    side: Side::Buy,
                    quantity: dec("1"),
                    unit_price: dec("100.00"),
                    currency: Currency::Try,
                    usd_try_rate: dec("44.50"),
                    fee_usd: Decimal::ZERO,
                    tax_usd: Decimal::ZERO,
                    target_exit_mult: None,
                    settlement_bucket: Some(CashBucket::OpportunityFund),
                    proposal_uuid: None,
                    note: "Future fill".to_owned(),
                },
                "test",
            )
            .await;
        assert!(err.is_err());
        Ok(())
    }
}
