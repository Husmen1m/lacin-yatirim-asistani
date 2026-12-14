#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::str::FromStr;

use chrono::{Duration, NaiveDate, TimeZone, Utc};
use domain::{AssetClass, CashBucket, CashEntryType, Currency, FixedClock, Quantity, Side, Symbol};
use engine::{
    evaluate_hunter_gatherer_buy, evaluate_metal_parities, evaluate_staged_sell_and_transfer,
    HunterBuyInput, WatchlistDiscountCandidate,
};
use rules::RuleCatalog;
use rust_decimal::Decimal;

use crate::{
    AppConfig, MarketBarRow, MarketSnapshotRow, NewBesRebalance, NewCashEntry, NewFillInput, Store,
    StoreError, WatchlistRow,
};

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap_or(Decimal::ZERO)
}

fn utc_date(y: i32, m: u32, d: u32) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, 10, 0, 0)
        .single()
        .unwrap_or(chrono::DateTime::<Utc>::UNIX_EPOCH)
}

fn naive(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap_or(NaiveDate::MIN)
}

/// Seeds realistic multi-year demo portfolio, historical bars (for EMA/KAMA & 1Y/5Y/All),
/// watchlists, BES history, and initial engine proposals if the database is empty.
pub async fn seed_demo_if_empty(
    store: &Store,
    cfg: &AppConfig,
    catalog: &RuleCatalog,
) -> Result<bool, StoreError> {
    let existing_fills = store.list_fills(None, None).await?;
    let existing_cash = store.list_cash_ledger(None, None, None).await?;
    if !existing_fills.is_empty() || !existing_cash.is_empty() {
        return Ok(false);
    }

    let now = Utc::now();
    let as_of = now.date_naive();
    let usd_try = dec("44.50");

    // 1. Persist profile settings
    let cfg_json = serde_json::to_string(cfg)?;
    store.upsert_setting("app_config", &cfg_json).await?;
    store
        .upsert_setting("profile_name", &serde_json::to_string(&cfg.profile.name)?)
        .await?;

    // 2. Watchlists (BIST equities from demo.toml + extra radar tickers + 9 TEFAS funds)
    let extra_bist = [
        (
            "TUPRS",
            "3.60",
            "40",
            "3.0",
            "Rafineri döngü lideri (yükseliş fazı)",
        ),
        ("THYAO", "7.80", "25", "3.0", "Havacılık döngüsel büyüme"),
        (
            "SISE",
            "1.15",
            "120",
            "3.0",
            "Sanayi iskontolu yatay toplama",
        ),
    ];
    for item in &cfg.watchlist.bist {
        store
            .upsert_watchlist(&WatchlistRow {
                symbol: item.symbol.clone(),
                asset_class: AssetClass::BistEquity,
                category: "bist_core".to_owned(),
                target_buy_usd: Some(item.target_buy_usd),
                base_monthly_qty: Some(item.base_monthly_qty),
                target_exit_mult: Some(item.target_exit_multiple),
                note: "demo.toml çekirdek izleme listesi".to_owned(),
                enabled: true,
                updated_at: now,
            })
            .await?;
    }
    for (sym, tgt, qty, mult, note) in extra_bist {
        store
            .upsert_watchlist(&WatchlistRow {
                symbol: sym.to_owned(),
                asset_class: AssetClass::BistEquity,
                category: "bist_radar".to_owned(),
                target_buy_usd: Some(dec(tgt)),
                base_monthly_qty: Some(dec(qty)),
                target_exit_mult: Some(dec(mult)),
                note: note.to_owned(),
                enabled: true,
                updated_at: now,
            })
            .await?;
    }
    for f in &cfg.watchlist.funds {
        store
            .upsert_watchlist(&WatchlistRow {
                symbol: f.symbol.clone(),
                asset_class: AssetClass::Fund,
                category: f.category.clone(),
                target_buy_usd: None,
                base_monthly_qty: None,
                target_exit_mult: None,
                note: "9 fonluk aylık tersine-düşüş sepeti".to_owned(),
                enabled: true,
                updated_at: now,
            })
            .await?;
    }

    // 3. Initial Cash Deposits across all 7 buckets (targeting realistic ~$155k net worth & ~1/3 balance)
    struct SeedDeposit {
        dt: chrono::DateTime<Utc>,
        bucket: CashBucket,
        etype: CashEntryType,
        amt: &'static str,
        fx: &'static str,
        note: &'static str,
    }
    let deposits = [
        SeedDeposit {
            dt: utc_date(2023, 1, 10),
            bucket: CashBucket::DailyCash,
            etype: CashEntryType::Deposit,
            amt: "1800.00",
            fx: "18.80",
            note: "Günlük nakit tamponu",
        },
        SeedDeposit {
            dt: utc_date(2023, 1, 10),
            bucket: CashBucket::EmergencyShort,
            etype: CashEntryType::Deposit,
            amt: "2600.00",
            fx: "18.80",
            note: "Kısa dönem acil durum fonu (R-03-01)",
        },
        SeedDeposit {
            dt: utc_date(2023, 1, 10),
            bucket: CashBucket::EmergencyLong,
            etype: CashEntryType::Deposit,
            amt: "9000.00",
            fx: "18.80",
            note: "6 aylık uzun dönem acil durum fonu (R-03-01)",
        },
        SeedDeposit {
            dt: utc_date(2023, 1, 15),
            bucket: CashBucket::OpportunityFund,
            etype: CashEntryType::Deposit,
            amt: "86000.00",
            fx: "18.80",
            note: "Yedek akçe (Fırsat Fonu) ve reel varlık sermayesi",
        },
        SeedDeposit {
            dt: utc_date(2023, 1, 15),
            bucket: CashBucket::BrokerCash,
            etype: CashEntryType::Deposit,
            amt: "44000.00",
            fx: "18.80",
            note: "BIST hisse ve TEFAS fon yatırım sermayesi",
        },
        SeedDeposit {
            dt: utc_date(2023, 2, 1),
            bucket: CashBucket::BesCash,
            etype: CashEntryType::Deposit,
            amt: "11500.00",
            fx: "19.00",
            note: "4 BES hesabı birikimi + %20 devlet katkısı",
        },
        SeedDeposit {
            dt: utc_date(2025, 9, 15),
            bucket: CashBucket::EurobondCoupon,
            etype: CashEntryType::CouponIncome,
            amt: "840.00",
            fx: "41.20",
            note: "TR 2034 Eurobond 6 aylık kupon tahsilatı (R-09-01)",
        },
        SeedDeposit {
            dt: utc_date(2026, 3, 15),
            bucket: CashBucket::EurobondCoupon,
            etype: CashEntryType::CouponIncome,
            amt: "840.00",
            fx: "43.10",
            note: "TR 2034 Eurobond 6 aylık kupon tahsilatı (R-09-01)",
        },
    ];

    for d in deposits {
        store
            .insert_cash_entry(
                NewCashEntry {
                    occurred_at: Some(d.dt),
                    account_bucket: d.bucket,
                    entry_type: d.etype,
                    currency: Currency::Usd,
                    amount: dec(d.amt),
                    usd_try_rate: dec(d.fx),
                    note: d.note.to_owned(),
                },
                "seed-demo",
            )
            .await?;
    }

    // 4. Multi-year Fills (with real USD costs, fees, partial staged sell, and diverse asset classes)
    let fills: Vec<NewFillInput> = vec![
        // EREGL: accumulated in 2023-2024 around $0.85-$1.05, now $0.82 (accumulation dip!)
        NewFillInput {
            trade_date: naive(2023, 4, 12),
            executed_at: Some(utc_date(2023, 4, 12)),
            symbol: "EREGL".to_owned(),
            asset_class: AssetClass::BistEquity,
            side: Side::Buy,
            quantity: dec("4000"),
            unit_price: dec("20.50"),
            currency: Currency::Try,
            usd_try_rate: dec("19.35"),
            fee_usd: dec("8.47"),
            tax_usd: dec("0.42"),
            target_exit_mult: Some(dec("3.0")),
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::BrokerCash),
            note: "Avcı-Toplayıcı 1. kademe alış".to_owned(),
        },
        NewFillInput {
            trade_date: naive(2024, 2, 18),
            executed_at: Some(utc_date(2024, 2, 18)),
            symbol: "EREGL".to_owned(),
            asset_class: AssetClass::BistEquity,
            side: Side::Buy,
            quantity: dec("5000"),
            unit_price: dec("28.40"),
            currency: Currency::Try,
            usd_try_rate: dec("30.80"),
            fee_usd: dec("9.22"),
            tax_usd: dec("0.46"),
            target_exit_mult: Some(dec("3.0")),
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::BrokerCash),
            note: "Dolar bazlı dip bandında 2. kademe toplama".to_owned(),
        },
        // AKSEN: target $1.50, current $1.14 (-24% deep discount -> Hunter Buy 1.25x)
        NewFillInput {
            trade_date: naive(2024, 5, 20),
            executed_at: Some(utc_date(2024, 5, 20)),
            symbol: "AKSEN".to_owned(),
            asset_class: AssetClass::BistEquity,
            side: Side::Buy,
            quantity: dec("3500"),
            unit_price: dec("41.60"),
            currency: Currency::Try,
            usd_try_rate: dec("32.25"),
            fee_usd: dec("9.03"),
            tax_usd: dec("0.45"),
            target_exit_mult: Some(dec("3.0")),
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::BrokerCash),
            note: "Enerji döngü dibinde ilk kademe".to_owned(),
        },
        // SASA: target $0.06, current $0.041 (-31.6% deep discount -> Hunter Buy 1.40x)
        NewFillInput {
            trade_date: naive(2025, 1, 14),
            executed_at: Some(utc_date(2025, 1, 14)),
            symbol: "SASA".to_owned(),
            asset_class: AssetClass::BistEquity,
            side: Side::Buy,
            quantity: dec("60000"),
            unit_price: dec("1.75"),
            currency: Currency::Try,
            usd_try_rate: dec("35.40"),
            fee_usd: dec("5.93"),
            tax_usd: dec("0.30"),
            target_exit_mult: Some(dec("3.5")),
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::BrokerCash),
            note: "Yatay taban avcı-toplayıcı girişi".to_owned(),
        },
        // TUPRS: bought cheap in 2023 at $2.05, rallied to $6.85 -> >3x real multiple -> Staged Sell + Zero Cost ready!
        NewFillInput {
            trade_date: naive(2023, 3, 8),
            executed_at: Some(utc_date(2023, 3, 8)),
            symbol: "TUPRS".to_owned(),
            asset_class: AssetClass::BistEquity,
            side: Side::Buy,
            quantity: dec("2500"),
            unit_price: dec("38.95"),
            currency: Currency::Try,
            usd_try_rate: dec("19.00"),
            fee_usd: dec("10.25"),
            tax_usd: dec("0.51"),
            target_exit_mult: Some(dec("3.0")),
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::BrokerCash),
            note: "2023 dip bölgesinde toplama".to_owned(),
        },
        NewFillInput {
            trade_date: naive(2025, 11, 10),
            executed_at: Some(utc_date(2025, 11, 10)),
            symbol: "TUPRS".to_owned(),
            asset_class: AssetClass::BistEquity,
            side: Side::Sell,
            quantity: dec("250"),
            unit_price: dec("260.00"),
            currency: Currency::Try,
            usd_try_rate: dec("41.80"),
            fee_usd: dec("3.11"),
            tax_usd: dec("0.16"),
            target_exit_mult: None,
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::BrokerCash),
            note: "1. kademeli satış (%10) — kâr realizasyonu".to_owned(),
        },
        // THYAO: bought in 2023, already achieved Zero Cost after staged sells!
        NewFillInput {
            trade_date: naive(2023, 2, 15),
            executed_at: Some(utc_date(2023, 2, 15)),
            symbol: "THYAO".to_owned(),
            asset_class: AssetClass::BistEquity,
            side: Side::Buy,
            quantity: dec("1000"),
            unit_price: dec("66.00"),
            currency: Currency::Try,
            usd_try_rate: dec("18.85"),
            fee_usd: dec("7.00"),
            tax_usd: dec("0.35"),
            target_exit_mult: Some(dec("3.0")),
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::BrokerCash),
            note: "Uzun vade havacılık birikimi".to_owned(),
        },
        NewFillInput {
            trade_date: naive(2025, 6, 20),
            executed_at: Some(utc_date(2025, 6, 20)),
            symbol: "THYAO".to_owned(),
            asset_class: AssetClass::BistEquity,
            side: Side::Sell,
            quantity: dec("450"),
            unit_price: dec("360.00"),
            currency: Currency::Try,
            usd_try_rate: dec("39.50"),
            fee_usd: dec("8.20"),
            tax_usd: dec("0.41"),
            target_exit_mult: None,
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::BrokerCash),
            note: "Kademeli satış sonrası SIFIR MALİYET elde edildi (R-06-02)".to_owned(),
        },
        // TEFAS Funds (subset of 9-fund basket held)
        NewFillInput {
            trade_date: naive(2024, 1, 15),
            executed_at: Some(utc_date(2024, 1, 15)),
            symbol: "FON_TEMETTU_1".to_owned(),
            asset_class: AssetClass::Fund,
            side: Side::Buy,
            quantity: dec("1200"),
            unit_price: dec("3.50"),
            currency: Currency::Usd,
            usd_try_rate: dec("30.10"),
            fee_usd: dec("0"),
            tax_usd: dec("0"),
            target_exit_mult: None,
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::BrokerCash),
            note: "9 fon aylık birikim sepeti".to_owned(),
        },
        NewFillInput {
            trade_date: naive(2024, 3, 15),
            executed_at: Some(utc_date(2024, 3, 15)),
            symbol: "FON_HISSE_1".to_owned(),
            asset_class: AssetClass::Fund,
            side: Side::Buy,
            quantity: dec("900"),
            unit_price: dec("4.20"),
            currency: Currency::Usd,
            usd_try_rate: dec("32.00"),
            fee_usd: dec("0"),
            tax_usd: dec("0"),
            target_exit_mult: None,
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::BrokerCash),
            note: "9 fon aylık birikim sepeti".to_owned(),
        },
        NewFillInput {
            trade_date: naive(2024, 6, 15),
            executed_at: Some(utc_date(2024, 6, 15)),
            symbol: "FON_KIYMETLI_1".to_owned(),
            asset_class: AssetClass::Fund,
            side: Side::Buy,
            quantity: dec("800"),
            unit_price: dec("3.80"),
            currency: Currency::Usd,
            usd_try_rate: dec("32.60"),
            fee_usd: dec("0"),
            tax_usd: dec("0"),
            target_exit_mult: None,
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::BrokerCash),
            note: "Kıymetli madenler fonu".to_owned(),
        },
        // BES positions
        NewFillInput {
            trade_date: naive(2023, 6, 1),
            executed_at: Some(utc_date(2023, 6, 1)),
            symbol: "BES_HISSE".to_owned(),
            asset_class: AssetClass::Bes,
            side: Side::Buy,
            quantity: dec("4000"),
            unit_price: dec("1.50"),
            currency: Currency::Usd,
            usd_try_rate: dec("21.50"),
            fee_usd: dec("0"),
            tax_usd: dec("0"),
            target_exit_mult: None,
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::BesCash),
            note: "BES 4 hesap hisse fonu payı".to_owned(),
        },
        NewFillInput {
            trade_date: naive(2023, 6, 1),
            executed_at: Some(utc_date(2023, 6, 1)),
            symbol: "BES_ALTIN".to_owned(),
            asset_class: AssetClass::Bes,
            side: Side::Buy,
            quantity: dec("2500"),
            unit_price: dec("1.80"),
            currency: Currency::Usd,
            usd_try_rate: dec("21.50"),
            fee_usd: dec("0"),
            tax_usd: dec("0"),
            target_exit_mult: None,
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::BesCash),
            note: "BES altın fonu payı".to_owned(),
        },
        // Precious Metals (Real Assets bucket)
        NewFillInput {
            trade_date: naive(2023, 5, 10),
            executed_at: Some(utc_date(2023, 5, 10)),
            symbol: "XAU_GRAM".to_owned(),
            asset_class: AssetClass::Gold,
            side: Side::Buy,
            quantity: dec("210"),
            unit_price: dec("64.50"),
            currency: Currency::Usd,
            usd_try_rate: dec("19.60"),
            fee_usd: dec("40.00"),
            tax_usd: dec("0"),
            target_exit_mult: None,
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::OpportunityFund),
            note: "Fiziki & banka gram altın çekirdek birikimi".to_owned(),
        },
        NewFillInput {
            trade_date: naive(2024, 4, 10),
            executed_at: Some(utc_date(2024, 4, 10)),
            symbol: "XAG_GRAM".to_owned(),
            asset_class: AssetClass::Silver,
            side: Side::Buy,
            quantity: dec("7500"),
            unit_price: dec("0.92"),
            currency: Currency::Usd,
            usd_try_rate: dec("32.30"),
            fee_usd: dec("20.00"),
            tax_usd: dec("0"),
            target_exit_mult: None,
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::OpportunityFund),
            note: "XAU/XAG parite kademeli gümüş birikimi".to_owned(),
        },
        NewFillInput {
            trade_date: naive(2024, 9, 10),
            executed_at: Some(utc_date(2024, 9, 10)),
            symbol: "XPT_GRAM".to_owned(),
            asset_class: AssetClass::Platinum,
            side: Side::Buy,
            quantity: dec("140"),
            unit_price: dec("31.50"),
            currency: Currency::Usd,
            usd_try_rate: dec("34.10"),
            fee_usd: dec("12.00"),
            tax_usd: dec("0"),
            target_exit_mult: None,
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::OpportunityFund),
            note: "XPT/XAU dip rasyoda platin birikimi (R-08-02)".to_owned(),
        },
        // Eurobond (Real Assets / USD Income)
        NewFillInput {
            trade_date: naive(2024, 3, 12),
            executed_at: Some(utc_date(2024, 3, 12)),
            symbol: "TR_EUROBOND_2034".to_owned(),
            asset_class: AssetClass::Eurobond,
            side: Side::Buy,
            quantity: dec("20"),
            unit_price: dec("985.00"),
            currency: Currency::Usd,
            usd_try_rate: dec("32.10"),
            fee_usd: dec("25.00"),
            tax_usd: dec("0"),
            target_exit_mult: None,
            proposal_uuid: None,
            settlement_bucket: Some(CashBucket::OpportunityFund),
            note: "T.C. 2034 USD Eurobond (%8.4 kupon)".to_owned(),
        },
    ];

    for f in fills {
        store.insert_fill_with_settlement(f, "seed-demo").await?;
    }

    // 5. Seed BES rebalance history (2 of 3 used this calendar year)
    let cur_year = chrono::Datelike::year(&as_of);
    store
        .insert_bes_rebalance(
            NewBesRebalance {
                account_name: "BES-Hesap-1 (Emeklilik)".to_owned(),
                calendar_year: cur_year,
                from_allocation: r#"{"altin":60,"hisse":40}"#.to_owned(),
                to_allocation: r#"{"altin":45,"hisse":55}"#.to_owned(),
                note: "BIST dolar bazlı geri çekilmede kademeli hisse artırımı".to_owned(),
            },
            "seed-demo",
        )
        .await?;
    store
        .insert_bes_rebalance(
            NewBesRebalance {
                account_name: "BES-Hesap-2 (Eş/Çocuk)".to_owned(),
                calendar_year: cur_year,
                from_allocation: r#"{"doviz":50,"hisse":50}"#.to_owned(),
                to_allocation: r#"{"altin":40,"hisse":60}"#.to_owned(),
                note: "Yıllık 2. dağılım değişikliği (maks. 3 kuralına uyumlu)".to_owned(),
            },
            "seed-demo",
        )
        .await?;

    // 6. Generate 265 weekly bars (~5.1 years) for BIST radar tickers, metals, USDTRY, and funds
    let bars = build_demo_market_bars(as_of, now);
    store.upsert_market_bars_batch(&bars).await?;

    // 7. Seed latest market snapshots (including 9-fund monthly returns & live spot prices)
    let snapshots: Vec<(&str, AssetClass, &str, Option<&str>)> = vec![
        ("EREGL", AssetClass::BistEquity, "0.82", Some("-0.045")),
        ("AKSEN", AssetClass::BistEquity, "1.14", Some("-0.072")),
        ("SASA", AssetClass::BistEquity, "0.041", Some("-0.095")),
        ("TUPRS", AssetClass::BistEquity, "6.85", Some("0.068")),
        ("THYAO", AssetClass::BistEquity, "9.40", Some("0.032")),
        ("SISE", AssetClass::BistEquity, "0.94", Some("-0.051")),
        ("USDTRY", AssetClass::Cash, "1.00", Some("0.012")),
        ("XAUUSD", AssetClass::Gold, "3140.00", Some("0.024")),
        ("XAGUSD", AssetClass::Silver, "33.20", Some("-0.018")),
        ("XPTUSD", AssetClass::Platinum, "1290.00", Some("-0.032")),
        ("XAU_GRAM", AssetClass::Gold, "100.95", Some("0.024")),
        ("XAG_GRAM", AssetClass::Silver, "1.067", Some("-0.018")),
        ("XPT_GRAM", AssetClass::Platinum, "41.47", Some("-0.032")),
        ("BES_HISSE", AssetClass::Bes, "2.15", Some("-0.028")),
        ("BES_ALTIN", AssetClass::Bes, "2.82", Some("0.024")),
        (
            "TR_EUROBOND_2034",
            AssetClass::Eurobond,
            "1012.00",
            Some("0.008"),
        ),
        // 9 TEFAS funds with spread of monthly returns for R-07-01 inverse-drop weighting
        ("FON_TEMETTU_1", AssetClass::Fund, "4.12", Some("-0.084")),
        ("FON_TEMETTU_2", AssetClass::Fund, "3.85", Some("-0.056")),
        ("FON_HISSE_1", AssetClass::Fund, "5.10", Some("-0.068")),
        ("FON_HISSE_2", AssetClass::Fund, "4.74", Some("-0.031")),
        ("FON_SERBEST_1", AssetClass::Fund, "6.20", Some("0.012")),
        ("FON_SERBEST_2", AssetClass::Fund, "5.65", Some("-0.014")),
        ("FON_DOVIZ_1", AssetClass::Fund, "2.95", Some("0.026")),
        ("FON_KIYMETLI_1", AssetClass::Fund, "5.40", Some("0.048")),
        ("FON_KARMA_1", AssetClass::Fund, "4.30", Some("0.069")),
    ];

    let mut px_map: BTreeMap<Symbol, Decimal> = BTreeMap::new();
    for (sym, ac, px_s, mret) in &snapshots {
        let px_usd = dec(px_s);
        let px_try = (px_usd * usd_try).round_dp(4);
        store
            .upsert_market_snapshot(&MarketSnapshotRow {
                as_of_date: as_of,
                symbol: (*sym).to_owned(),
                asset_class: *ac,
                price_usd: px_usd,
                price_try: px_try,
                usd_try_rate: usd_try,
                monthly_return: mret.map(dec),
                source: "demo-seed".to_owned(),
            })
            .await?;
        if let Ok(s) = Symbol::new(sym) {
            px_map.insert(s, px_usd);
        }
    }

    // 8. Generate initial PENDING OrderProposals via deterministic Rust engine
    let clock = FixedClock::new(now);
    let ledger = store.load_ledger().await?;
    let positions =
        ledger.derive_positions(as_of, &px_map, cfg.valuation.annual_usd_inflation_rate)?;

    // Hunter-Gatherer proposals for EREGL, AKSEN, SASA
    for (idx, item) in cfg.watchlist.bist.iter().enumerate() {
        let sym = Symbol::new(&item.symbol)?;
        if let Some(curr) = px_map.get(&sym).copied() {
            let res = evaluate_hunter_gatherer_buy(
                &HunterBuyInput {
                    symbol: sym,
                    asset_class: AssetClass::BistEquity,
                    current_usd: curr,
                    target_buy_usd: item.target_buy_usd,
                    base_monthly_qty: Quantity::new_positive(item.base_monthly_qty)?,
                },
                catalog,
                &clock,
                format!("prop-demo-hunter-{}", idx + 1),
            )?;
            if let Some(prop) = res.proposal {
                store.insert_proposal(&prop, "engine").await?;
            }
        }
    }

    // Staged Sell + Sepetten Sepete for TUPRS (which is >3x real multiple!)
    if let Some(tuprs) = positions.iter().find(|p| p.symbol.as_str() == "TUPRS") {
        let wl: Vec<WatchlistDiscountCandidate> = cfg
            .watchlist
            .bist
            .iter()
            .filter_map(|w| {
                let s = Symbol::new(&w.symbol).ok()?;
                let px = px_map.get(&s).copied()?;
                Some(WatchlistDiscountCandidate {
                    symbol: s,
                    asset_class: AssetClass::BistEquity,
                    current_usd: px,
                    target_buy_usd: w.target_buy_usd,
                })
            })
            .collect();
        let eff_fee = cfg.valuation.default_commission_rate
            * (Decimal::ONE + cfg.valuation.default_bsmv_rate);
        if let Some(plan) = evaluate_staged_sell_and_transfer(
            tuprs,
            Quantity::new_positive(dec("2500"))?,
            1,
            eff_fee,
            &wl,
            catalog,
            &clock,
            "prop-demo-sell-tuprs".to_owned(),
            "prop-demo-xfer-sasa".to_owned(),
        )? {
            store.insert_proposal(&plan.sell_proposal, "engine").await?;
            if let Some(xfer) = plan.transfer_proposal {
                store.insert_proposal(&xfer, "engine").await?;
            }
        }
    }

    // Metal parity proposals (XAU/XAG = 94.58 >= 90 alert, XPT/XAU = 0.4108 <= 0.45 accumulate)
    let metal_props = evaluate_metal_parities(
        dec("3140.00"),
        dec("33.20"),
        dec("1290.00"),
        catalog,
        &clock,
        "prop-demo-metal",
    )?;
    for mp in metal_props {
        store.insert_proposal(&mp, "engine").await?;
    }

    Ok(true)
}

/// Deterministic 265-week (5+ year) synthetic historical USD market series with realistic cycles
/// so EMA 25/50/100/200, KAMA, and 1Y/5Y/All peak-trough analytics work immediately offline.
fn build_demo_market_bars(
    as_of: NaiveDate,
    fetched_at: chrono::DateTime<Utc>,
) -> Vec<MarketBarRow> {
    struct SeriesSpec {
        symbol: &'static str,
        asset_class: AssetClass,
        // Keyframe USD prices across 6 epochs: 5y ago, 4y ago, 3y ago, 2y ago, 1y ago, today
        keyframes: [&'static str; 6],
        osc_bps: i64, // small deterministic weekly cycle amplitude in basis points
    }

    let specs = [
        SeriesSpec {
            symbol: "EREGL",
            asset_class: AssetClass::BistEquity,
            keyframes: ["1.95", "2.45", "1.40", "1.18", "0.96", "0.82"],
            osc_bps: 420,
        },
        SeriesSpec {
            symbol: "AKSEN",
            asset_class: AssetClass::BistEquity,
            keyframes: ["1.45", "2.80", "1.90", "1.52", "1.30", "1.14"],
            osc_bps: 480,
        },
        SeriesSpec {
            symbol: "SASA",
            asset_class: AssetClass::BistEquity,
            keyframes: ["0.080", "0.185", "0.110", "0.072", "0.054", "0.041"],
            osc_bps: 550,
        },
        SeriesSpec {
            symbol: "TUPRS",
            asset_class: AssetClass::BistEquity,
            keyframes: ["2.10", "3.20", "4.10", "4.85", "5.90", "6.85"],
            osc_bps: 360,
        },
        SeriesSpec {
            symbol: "THYAO",
            asset_class: AssetClass::BistEquity,
            keyframes: ["2.40", "5.80", "7.40", "8.60", "8.90", "9.40"],
            osc_bps: 390,
        },
        SeriesSpec {
            symbol: "SISE",
            asset_class: AssetClass::BistEquity,
            keyframes: ["1.20", "2.05", "1.65", "1.34", "1.08", "0.94"],
            osc_bps: 350,
        },
        SeriesSpec {
            symbol: "XAUUSD",
            asset_class: AssetClass::Gold,
            keyframes: ["1820.0", "1850.0", "2040.0", "2420.0", "2840.0", "3140.0"],
            osc_bps: 180,
        },
        SeriesSpec {
            symbol: "XAGUSD",
            asset_class: AssetClass::Silver,
            keyframes: ["23.5", "21.0", "24.0", "29.5", "32.0", "33.2"],
            osc_bps: 320,
        },
        SeriesSpec {
            symbol: "XPTUSD",
            asset_class: AssetClass::Platinum,
            keyframes: ["1040.0", "980.0", "960.0", "1020.0", "1140.0", "1290.0"],
            osc_bps: 260,
        },
    ];

    let total_weeks: i64 = 265;
    let start_date = as_of - Duration::days(total_weeks * 7);
    let fx_start = dec("13.50");
    let fx_end = dec("44.50");
    let total_dec = Decimal::from(total_weeks);

    let mut out = Vec::with_capacity(specs.len() * (total_weeks as usize + 1));

    for spec in &specs {
        let kf: [Decimal; 6] = [
            dec(spec.keyframes[0]),
            dec(spec.keyframes[1]),
            dec(spec.keyframes[2]),
            dec(spec.keyframes[3]),
            dec(spec.keyframes[4]),
            dec(spec.keyframes[5]),
        ];

        for w in 0..=total_weeks {
            let d = start_date + Duration::days(w * 7);
            let frac = Decimal::from(w) / total_dec;
            let fx = (fx_start + (fx_end - fx_start) * frac).round_dp(4);

            // Piece-wise linear interpolation across 5 segments (each 53 weeks)
            let seg = ((w * 5) / total_weeks).min(4) as usize;
            let seg_start_w = (seg as i64) * total_weeks / 5;
            let seg_end_w = ((seg as i64) + 1) * total_weeks / 5;
            let seg_len = (seg_end_w - seg_start_w).max(1);
            let local_t = Decimal::from(w - seg_start_w) / Decimal::from(seg_len);
            let base = kf[seg] + (kf[seg + 1] - kf[seg]) * local_t;

            // Deterministic triangular wave oscillation (pure integer/Decimal — zero f64!)
            let phase = (w % 16) - 8; // -8..7
            let tri = Decimal::from(4 - phase.abs()) / Decimal::from(4); // -1..+1
            let wave = if w == total_weeks {
                Decimal::ZERO
            } else {
                tri * Decimal::new(spec.osc_bps, 4)
            };

            let close = (base * (Decimal::ONE + wave))
                .max(Decimal::new(1, 4))
                .round_dp(4);
            let spread = Decimal::new(18, 3); // 1.8% intrabar range
            let high = (close * (Decimal::ONE + spread)).round_dp(4);
            let low = (close * (Decimal::ONE - spread))
                .max(Decimal::new(1, 4))
                .round_dp(4);
            let open = ((high + low) / Decimal::from(2)).round_dp(4);

            out.push(MarketBarRow {
                bar_date: d,
                symbol: spec.symbol.to_owned(),
                asset_class: spec.asset_class,
                open_usd: open,
                high_usd: high,
                low_usd: low,
                close_usd: close,
                usd_try_rate: fx,
                source: "demo-seed".to_owned(),
                fetched_at,
            });
        }
    }

    out
}
