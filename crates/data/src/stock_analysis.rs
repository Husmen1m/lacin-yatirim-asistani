#![forbid(unsafe_code)]

use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use domain::AssetClass;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use store::{MarketBarRow, Store};

use crate::indicators::{compute_ema, compute_kama, compute_window_peak_trough, WindowPeakTrough};
use crate::quality::{check_series_quality, DataQualityReport};
use crate::{DataError, MarketDataService};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum MarketKind {
    Auto,
    Bist,
    Us,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewsHeadline {
    pub title: String,
    pub publisher: String,
    pub link: String,
    pub published_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FundamentalSnapshot {
    pub company_name: Option<String>,
    pub exchange: Option<String>,
    pub currency: Option<String>,
    pub sector: Option<String>,
    pub industry: Option<String>,
    pub market_cap_usd: Option<Decimal>,
    pub trailing_pe: Option<Decimal>,
    pub forward_pe: Option<Decimal>,
    pub price_to_book: Option<Decimal>,
    pub ev_to_ebitda: Option<Decimal>,
    pub dividend_yield_pct: Option<Decimal>,
    pub profit_margin_pct: Option<Decimal>,
    pub operating_margin_pct: Option<Decimal>,
    pub roe_pct: Option<Decimal>,
    pub debt_to_equity: Option<Decimal>,
    pub revenue_growth_pct: Option<Decimal>,
    pub earnings_growth_pct: Option<Decimal>,
    pub free_cash_flow_usd: Option<Decimal>,
    pub analyst_target_mean: Option<Decimal>,
    pub analyst_recommendation: Option<String>,
    pub analyst_count: Option<u32>,
    pub fifty_two_week_high: Option<Decimal>,
    pub fifty_two_week_low: Option<Decimal>,
    pub data_note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockDossier {
    pub symbol: String,
    pub yahoo_ticker: String,
    pub market: String,
    pub as_of_date: NaiveDate,
    pub quote_time_utc: Option<String>,
    pub source: String,
    pub close_usd: Decimal,
    pub close_native: Decimal,
    pub native_currency: String,
    pub usd_try_rate: Decimal,
    pub change_1d_pct: Option<Decimal>,
    pub change_1m_pct: Option<Decimal>,
    pub change_3m_pct: Option<Decimal>,
    pub volume: Option<i64>,
    pub range_1y: Option<WindowPeakTrough>,
    pub range_5y: Option<WindowPeakTrough>,
    pub range_all: Option<WindowPeakTrough>,
    pub ema_25: Option<Decimal>,
    pub ema_50: Option<Decimal>,
    pub ema_100: Option<Decimal>,
    pub ema_200: Option<Decimal>,
    pub kama: Option<Decimal>,
    pub in_accumulation_zone: bool,
    pub accumulation_reasons: Vec<String>,
    pub target_buy_usd: Option<Decimal>,
    pub quality: DataQualityReport,
    pub sparkline_usd: Vec<Decimal>,
    pub fundamentals: FundamentalSnapshot,
    pub recent_news: Vec<NewsHeadline>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketPulseItem {
    pub symbol: String,
    pub label: String,
    pub price: Decimal,
    pub unit: String,
    pub change_1d_pct: Option<Decimal>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketPulse {
    pub fetched_at_utc: String,
    pub usd_try: Decimal,
    pub xau_usd: Decimal,
    pub xag_usd: Decimal,
    pub xpt_usd: Decimal,
    pub xau_xag_ratio: Decimal,
    pub xpt_xau_ratio: Decimal,
    pub gram_gold_try: Decimal,
    pub items: Vec<MarketPulseItem>,
}

const KNOWN_BIST_TICKERS: &[&str] = &[
    "EREGL", "AKSEN", "SASA", "TUPRS", "THYAO", "SISE", "ASELS", "KCHOL", "BIMAS", "GARAN",
    "AKBNK", "YKBNK", "ISCTR", "SAHOL", "FROTO", "TOASO", "PGSUS", "TCELL", "TTKOM", "PETKM",
    "HEKTS", "ASTOR", "ENKAI", "MGROS", "ARCLK", "VESTL", "KONTR", "MIATK", "DOAS", "KOZAL",
    "GUBRF", "EKGYO", "HALKB", "VAKBN", "TTRAK", "CCOLA", "AEFES", "ULKER", "ALARK", "ODAS",
    "OYAKC", "CIMSA", "AKSA", "BRSAN", "KRDMD", "ISMEN", "GESAN", "EUPWR", "YEOTK", "SMRTG",
];

fn parse_json_decimal(v: &serde_json::Value) -> Option<Decimal> {
    if v.is_null() {
        return None;
    }
    if let Some(raw) = v.get("raw") {
        return parse_json_decimal(raw);
    }
    let s = v.to_string();
    let trimmed = s.trim_matches('"').trim();
    if trimmed.is_empty() || trimmed == "null" {
        return None;
    }
    Decimal::from_str(trimmed).ok()
}

fn parse_json_string(v: &serde_json::Value) -> Option<String> {
    v.as_str()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn pct_change(latest: Decimal, earlier: Decimal) -> Option<Decimal> {
    if earlier <= Decimal::ZERO {
        return None;
    }
    Some(
        ((latest - earlier)
            .checked_div(earlier)?
            .checked_mul(Decimal::from(100))?)
        .round_dp(2),
    )
}

#[derive(Debug, Clone)]
struct LiveDailyQuote {
    price: Decimal,
    change_1d_pct: Option<Decimal>,
    volume: Option<i64>,
    quote_time_utc: Option<String>,
}

impl MarketDataService {
    /// Fetches live market pulse: USD/TRY, BIST 100, S&P 500, XAU, XAG, XPT, Gram Gold TRY.
    pub async fn fetch_live_market_pulse(&self, store: &Store) -> MarketPulse {
        let fallback_fx = store
            .latest_usd_try_rate()
            .await
            .unwrap_or_else(|_| Decimal::new(4450, 2));

        let (fx_q, xu100_q, spx_q, xau_q, xag_q, xpt_q) = if !self.offline_mode {
            tokio::join!(
                self.fetch_yahoo_daily_quote("TRY=X"),
                self.fetch_yahoo_daily_quote("XU100.IS"),
                self.fetch_yahoo_daily_quote("^GSPC"),
                self.fetch_yahoo_daily_quote("GC=F"),
                self.fetch_yahoo_daily_quote("SI=F"),
                self.fetch_yahoo_daily_quote("PL=F"),
            )
        } else {
            (None, None, None, None, None, None)
        };

        let usd_try = fx_q.as_ref().map(|q| q.price).unwrap_or(fallback_fx);
        let xau_usd = xau_q
            .as_ref()
            .map(|q| q.price)
            .unwrap_or_else(|| Decimal::from(3140));
        let xag_usd = xag_q
            .as_ref()
            .map(|q| q.price)
            .unwrap_or_else(|| Decimal::new(3320, 2));
        let xpt_usd = xpt_q
            .as_ref()
            .map(|q| q.price)
            .unwrap_or_else(|| Decimal::from(1290));

        let xau_xag_ratio = xau_usd
            .checked_div(xag_usd)
            .unwrap_or(Decimal::ZERO)
            .round_dp(2);
        let xpt_xau_ratio = xpt_usd
            .checked_div(xau_usd)
            .unwrap_or(Decimal::ZERO)
            .round_dp(4);
        // 1 troy oz = 31.1034768 grams
        let oz_to_g = Decimal::new(311035, 4);
        let gram_gold_try = xau_usd
            .checked_div(oz_to_g)
            .and_then(|g| g.checked_mul(usd_try))
            .unwrap_or(Decimal::ZERO)
            .round_dp(2);

        let mut items = vec![MarketPulseItem {
            symbol: "USDTRY".to_owned(),
            label: "USD/TRY".to_owned(),
            price: usd_try.round_dp(4),
            unit: "₺".to_owned(),
            change_1d_pct: fx_q.as_ref().and_then(|q| q.change_1d_pct),
            source: if fx_q.is_some() {
                "canlı".to_owned()
            } else {
                "önbellek".to_owned()
            },
        }];

        if let Some(ref q) = xu100_q {
            items.push(MarketPulseItem {
                symbol: "XU100".to_owned(),
                label: "BIST 100".to_owned(),
                price: q.price.round_dp(2),
                unit: "puan".to_owned(),
                change_1d_pct: q.change_1d_pct,
                source: "canlı".to_owned(),
            });
        }
        if let Some(ref q) = spx_q {
            items.push(MarketPulseItem {
                symbol: "SP500".to_owned(),
                label: "S&P 500".to_owned(),
                price: q.price.round_dp(2),
                unit: "puan".to_owned(),
                change_1d_pct: q.change_1d_pct,
                source: "canlı".to_owned(),
            });
        }
        items.push(MarketPulseItem {
            symbol: "XAUUSD".to_owned(),
            label: "Ons Altın".to_owned(),
            price: xau_usd.round_dp(2),
            unit: "$".to_owned(),
            change_1d_pct: xau_q.as_ref().and_then(|q| q.change_1d_pct),
            source: if xau_q.is_some() {
                "canlı".to_owned()
            } else {
                "önbellek".to_owned()
            },
        });
        items.push(MarketPulseItem {
            symbol: "GAU".to_owned(),
            label: "Gram Altın".to_owned(),
            price: gram_gold_try,
            unit: "₺".to_owned(),
            change_1d_pct: xau_q.as_ref().and_then(|q| q.change_1d_pct),
            source: if xau_q.is_some() && fx_q.is_some() {
                "canlı".to_owned()
            } else {
                "önbellek".to_owned()
            },
        });
        items.push(MarketPulseItem {
            symbol: "XAGUSD".to_owned(),
            label: "Ons Gümüş".to_owned(),
            price: xag_usd.round_dp(2),
            unit: "$".to_owned(),
            change_1d_pct: xag_q.as_ref().and_then(|q| q.change_1d_pct),
            source: if xag_q.is_some() {
                "canlı".to_owned()
            } else {
                "önbellek".to_owned()
            },
        });
        items.push(MarketPulseItem {
            symbol: "XPTUSD".to_owned(),
            label: "Ons Platin".to_owned(),
            price: xpt_usd.round_dp(2),
            unit: "$".to_owned(),
            change_1d_pct: xpt_q.as_ref().and_then(|q| q.change_1d_pct),
            source: if xpt_q.is_some() {
                "canlı".to_owned()
            } else {
                "önbellek".to_owned()
            },
        });

        MarketPulse {
            fetched_at_utc: Utc::now().to_rfc3339(),
            usd_try: usd_try.round_dp(4),
            xau_usd: xau_usd.round_dp(2),
            xag_usd: xag_usd.round_dp(2),
            xpt_usd: xpt_usd.round_dp(2),
            xau_xag_ratio,
            xpt_xau_ratio,
            gram_gold_try,
            items,
        }
    }

    async fn fetch_yahoo_daily_quote(&self, ticker: &str) -> Option<LiveDailyQuote> {
        let url = format!(
            "https://query1.finance.yahoo.com/v8/finance/chart/{ticker}?range=5d&interval=1d"
        );
        let resp = self.client.get(&url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body: serde_json::Value = resp.json().await.ok()?;
        let meta = body.get("chart")?.get("result")?.get(0)?.get("meta")?;
        let price = meta
            .get("regularMarketPrice")
            .and_then(parse_json_decimal)
            .filter(|d| *d > Decimal::ZERO)?;
        let prev = meta
            .get("chartPreviousClose")
            .or_else(|| meta.get("previousClose"))
            .and_then(parse_json_decimal)
            .filter(|d| *d > Decimal::ZERO);
        let change_1d_pct = prev.and_then(|p| pct_change(price, p));
        let volume = meta.get("regularMarketVolume").and_then(|v| v.as_i64());
        let quote_time_utc = meta
            .get("regularMarketTime")
            .and_then(|v| v.as_i64())
            .and_then(|ts| DateTime::from_timestamp(ts, 0))
            .map(|dt| dt.to_rfc3339());

        Some(LiveDailyQuote {
            price,
            change_1d_pct,
            volume,
            quote_time_utc,
        })
    }

    /// Fetches a complete live + multi-year USD technical, fundamental, and news dossier for ANY BIST or US stock.
    pub async fn fetch_stock_dossier(
        &self,
        store: &Store,
        raw_symbol: &str,
        market: MarketKind,
        as_of: NaiveDate,
    ) -> Result<StockDossier, DataError> {
        let cleaned = raw_symbol.trim().to_uppercase();
        let (base_symbol, resolved_market, yahoo_ticker) =
            resolve_ticker(&cleaned, market, store).await;

        let mut usd_try = store.latest_usd_try_rate().await?;
        let watchlists = store.list_watchlists().await?;
        let target_buy_usd = watchlists
            .iter()
            .find(|w| w.symbol == base_symbol)
            .and_then(|w| w.target_buy_usd);

        let mut live_meta_fundamentals = FundamentalSnapshot {
            data_note: "Yerel önbellek verisi kullanıldı.".to_owned(),
            ..FundamentalSnapshot::default()
        };
        let mut change_1d_pct = None;
        let mut volume = None;
        let mut quote_time_utc = None;
        let mut recent_news = Vec::new();

        let (bars, source, native_currency, close_native) = if !self.offline_mode {
            // Fetch live FX, daily quote, 5Y weekly history, fundamentals, and recent news in parallel!
            let (fx_opt, daily_opt, weekly_opt, news_list) = tokio::join!(
                self.fetch_yahoo_daily_quote("TRY=X"),
                self.fetch_yahoo_daily_quote(&yahoo_ticker),
                self.fetch_yahoo_weekly_bars(&yahoo_ticker, &base_symbol, resolved_market, usd_try),
                self.fetch_recent_news(&base_symbol, &yahoo_ticker, resolved_market),
            );
            if let Some(ref fx_q) = fx_opt {
                usd_try = fx_q.price;
            }
            recent_news = news_list;

            if let Some(ref dq) = daily_opt {
                change_1d_pct = dq.change_1d_pct;
                volume = dq.volume;
                quote_time_utc = dq.quote_time_utc.clone();
            }

            match weekly_opt {
                Some((mut fetched_bars, meta_fund, nat_curr, mut nat_close))
                    if !fetched_bars.is_empty() =>
                {
                    live_meta_fundamentals = meta_fund;
                    if let Some(ref dq) = daily_opt {
                        nat_close = dq.price;
                        let div_fx = if nat_curr == "TRY" && usd_try > Decimal::ZERO {
                            usd_try
                        } else {
                            Decimal::ONE
                        };
                        let live_usd = (dq.price / div_fx).round_dp(4);
                        if let Some(last_b) = fetched_bars.last_mut() {
                            last_b.close_usd = live_usd;
                            last_b.usd_try_rate = usd_try.round_dp(4);
                        }
                    }
                    if let Some(enriched) = self
                        .fetch_yahoo_fundamentals(&yahoo_ticker, resolved_market, usd_try)
                        .await
                    {
                        merge_fundamentals(&mut live_meta_fundamentals, enriched);
                    }
                    let _ = store.delete_demo_bars_for_symbol(&base_symbol).await;
                    let _ = store.upsert_market_bars_batch(&fetched_bars).await;
                    (fetched_bars, "yahoo-live".to_owned(), nat_curr, nat_close)
                }
                _ => {
                    let cached = store.list_market_bars(&base_symbol).await?;
                    let nat_curr = if resolved_market == "BIST" {
                        "TRY".to_owned()
                    } else {
                        "USD".to_owned()
                    };
                    let nat_close = cached
                        .last()
                        .map(|b| {
                            if resolved_market == "BIST" {
                                (b.close_usd * b.usd_try_rate).round_dp(2)
                            } else {
                                b.close_usd.round_dp(4)
                            }
                        })
                        .unwrap_or(Decimal::ZERO);
                    (cached, "local-cache".to_owned(), nat_curr, nat_close)
                }
            }
        } else {
            let cached = store.list_market_bars(&base_symbol).await?;
            let nat_curr = if resolved_market == "BIST" {
                "TRY".to_owned()
            } else {
                "USD".to_owned()
            };
            let nat_close = cached
                .last()
                .map(|b| {
                    if resolved_market == "BIST" {
                        (b.close_usd * b.usd_try_rate).round_dp(2)
                    } else {
                        b.close_usd.round_dp(4)
                    }
                })
                .unwrap_or(Decimal::ZERO);
            (
                cached,
                "local-cache-offline".to_owned(),
                nat_curr,
                nat_close,
            )
        };

        let quality = check_series_quality(&base_symbol, &bars, as_of, 21, Decimal::new(75, 2));
        let closes: Vec<Decimal> = bars.iter().map(|b| b.close_usd).collect();

        let (close_usd, bar_date, final_fx) = match bars.last() {
            Some(last) => (last.close_usd.round_dp(4), last.bar_date, last.usd_try_rate),
            None => (Decimal::ZERO, as_of, usd_try),
        };

        let ema_25 = compute_ema(&closes, 25);
        let ema_50 = compute_ema(&closes, 50);
        let ema_100 = compute_ema(&closes, 100);
        let ema_200 = compute_ema(&closes, 200);
        let kama = compute_kama(&closes, 10, 2, 30);

        let range_1y = compute_window_peak_trough(&bars, "1Y", as_of, Some(365));
        let range_5y = compute_window_peak_trough(&bars, "5Y", as_of, Some(1825));
        let range_all = compute_window_peak_trough(&bars, "All", as_of, None);

        let change_1m_pct = if closes.len() >= 5 {
            pct_change(closes[closes.len() - 1], closes[closes.len() - 5])
        } else {
            None
        };
        let change_3m_pct = if closes.len() >= 13 {
            pct_change(closes[closes.len() - 1], closes[closes.len() - 13])
        } else {
            None
        };

        let mut reasons = Vec::new();
        if let Some(ref r5) = range_5y {
            if r5.distance_from_peak_pct <= Decimal::from(-35) {
                reasons.push(format!(
                    "5Y USD zirvesinden %{} iskontolu (<= -%35 toplama eşiği)",
                    r5.distance_from_peak_pct.abs()
                ));
            }
        }
        if let Some(e200) = ema_200 {
            if close_usd > Decimal::ZERO && close_usd <= e200 {
                reasons.push(format!("USD fiyat (${close_usd}) <= EMA200 (${e200})"));
            }
        }
        if let Some(k) = kama {
            if close_usd > Decimal::ZERO && close_usd <= k {
                reasons.push(format!("USD fiyat (${close_usd}) <= KAMA (${k})"));
            }
        }
        if let Some(t) = target_buy_usd {
            if close_usd > Decimal::ZERO && close_usd <= t {
                reasons.push(format!("Hedef USD alım bandı (${t}) içinde/altında"));
            }
        }
        let in_accumulation_zone = !quality.safe_halt && reasons.len() >= 2;

        let spark_start = closes.len().saturating_sub(52);
        let sparkline_usd = closes[spark_start..].to_vec();

        Ok(StockDossier {
            symbol: base_symbol,
            yahoo_ticker,
            market: resolved_market.to_owned(),
            as_of_date: bar_date,
            quote_time_utc,
            source,
            close_usd,
            close_native: close_native.round_dp(4),
            native_currency,
            usd_try_rate: final_fx.round_dp(4),
            change_1d_pct,
            change_1m_pct,
            change_3m_pct,
            volume,
            range_1y,
            range_5y,
            range_all,
            ema_25,
            ema_50,
            ema_100,
            ema_200,
            kama,
            in_accumulation_zone,
            accumulation_reasons: reasons,
            target_buy_usd,
            quality,
            sparkline_usd,
            fundamentals: live_meta_fundamentals,
            recent_news,
        })
    }

    async fn fetch_recent_news(
        &self,
        base_symbol: &str,
        yahoo_ticker: &str,
        market: &str,
    ) -> Vec<NewsHeadline> {
        let mut headlines = Vec::new();
        // 1) Yahoo Finance Search News
        let yf_url = format!(
            "https://query1.finance.yahoo.com/v1/finance/search?q={yahoo_ticker}&quotesCount=1&newsCount=5"
        );
        if let Ok(resp) = self.client.get(&yf_url).send().await {
            if resp.status().is_success() {
                if let Ok(body) = resp.json::<serde_json::Value>().await {
                    if let Some(arr) = body.get("news").and_then(|n| n.as_array()) {
                        for item in arr.iter().take(5) {
                            let title = item
                                .get("title")
                                .and_then(parse_json_string)
                                .unwrap_or_default();
                            let link = item
                                .get("link")
                                .and_then(parse_json_string)
                                .unwrap_or_default();
                            if title.is_empty() || link.is_empty() {
                                continue;
                            }
                            let publisher = item
                                .get("publisher")
                                .and_then(parse_json_string)
                                .unwrap_or_else(|| "Yahoo Finance".to_owned());
                            let published_at = item
                                .get("providerPublishTime")
                                .and_then(|v| v.as_i64())
                                .and_then(|ts| DateTime::from_timestamp(ts, 0))
                                .map(|dt| dt.format("%Y-%m-%d %H:%M UTC").to_string())
                                .unwrap_or_default();
                            headlines.push(NewsHeadline {
                                title,
                                publisher,
                                link,
                                published_at,
                            });
                        }
                    }
                }
            }
        }

        // 2) For BIST stocks (or if Yahoo returned few headlines), also pull Turkish Google News RSS (KAP / bilanço / hisse haberleri)
        if headlines.len() < 3 || market == "BIST" {
            let rss_q = if market == "BIST" {
                format!("{base_symbol}+hisse+OR+KAP+OR+bilanco")
            } else {
                format!("{base_symbol}+stock+earnings")
            };
            let rss_url = if market == "BIST" {
                format!("https://news.google.com/rss/search?q={rss_q}&hl=tr&gl=TR&ceid=TR:tr")
            } else {
                format!("https://news.google.com/rss/search?q={rss_q}&hl=en-US&gl=US&ceid=US:en")
            };
            if let Ok(resp) = self.client.get(&rss_url).send().await {
                if resp.status().is_success() {
                    if let Ok(xml) = resp.text().await {
                        for item in parse_rss_items(&xml, 5) {
                            if !headlines.iter().any(|h| h.title == item.title) {
                                headlines.push(item);
                            }
                            if headlines.len() >= 6 {
                                break;
                            }
                        }
                    }
                }
            }
        }

        headlines
    }

    async fn fetch_yahoo_weekly_bars(
        &self,
        yahoo_ticker: &str,
        base_symbol: &str,
        market: &str,
        fallback_fx: Decimal,
    ) -> Option<(Vec<MarketBarRow>, FundamentalSnapshot, String, Decimal)> {
        let url = format!(
            "https://query1.finance.yahoo.com/v8/finance/chart/{yahoo_ticker}?range=5y&interval=1wk"
        );
        let resp = self.client.get(&url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body: serde_json::Value = resp.json().await.ok()?;
        let result = body.get("chart")?.get("result")?.get(0)?;
        let meta = result.get("meta")?;
        let timestamps = result.get("timestamp")?.as_array()?;
        let quote = result.get("indicators")?.get("quote")?.get(0)?;
        let opens = quote.get("open")?.as_array()?;
        let highs = quote.get("high")?.as_array()?;
        let lows = quote.get("low")?.as_array()?;
        let closes = quote.get("close")?.as_array()?;

        let native_currency =
            parse_json_string(meta.get("currency").unwrap_or(&serde_json::Value::Null))
                .unwrap_or_else(|| {
                    if market == "BIST" {
                        "TRY".to_owned()
                    } else {
                        "USD".to_owned()
                    }
                });

        let fx_by_week: std::collections::BTreeMap<NaiveDate, Decimal> = if native_currency == "TRY"
        {
            self.fetch_yahoo_fx_weekly_map().await.unwrap_or_default()
        } else {
            std::collections::BTreeMap::new()
        };

        let now = Utc::now();
        let mut bars = Vec::with_capacity(timestamps.len());
        let earliest_fx = fx_by_week
            .values()
            .next()
            .copied()
            .filter(|d| *d > Decimal::ZERO)
            .unwrap_or(fallback_fx);
        let mut last_fx = earliest_fx;
        let mut last_native_close = Decimal::ZERO;

        for (idx, ts_val) in timestamps.iter().enumerate() {
            let Some(ts) = ts_val.as_i64() else {
                continue;
            };
            let Some(dt) = DateTime::from_timestamp(ts, 0) else {
                continue;
            };
            let date = dt.date_naive();
            let Some(c_raw) = closes.get(idx).and_then(parse_json_decimal) else {
                continue;
            };
            if c_raw <= Decimal::ZERO {
                continue;
            }
            let o_raw = opens
                .get(idx)
                .and_then(parse_json_decimal)
                .filter(|d| *d > Decimal::ZERO)
                .unwrap_or(c_raw);
            let h_raw = highs
                .get(idx)
                .and_then(parse_json_decimal)
                .filter(|d| *d > Decimal::ZERO)
                .unwrap_or(c_raw)
                .max(o_raw)
                .max(c_raw);
            let l_raw = lows
                .get(idx)
                .and_then(parse_json_decimal)
                .filter(|d| *d > Decimal::ZERO)
                .unwrap_or(c_raw)
                .min(o_raw)
                .min(c_raw);

            last_native_close = c_raw;

            let fx = if native_currency == "TRY" {
                let matched = fx_by_week
                    .range(..=date)
                    .next_back()
                    .map(|(_, v)| *v)
                    .unwrap_or(last_fx);
                if matched > Decimal::ZERO {
                    last_fx = matched;
                }
                last_fx
            } else {
                fallback_fx
            };

            let div_fx = if native_currency == "TRY" {
                fx
            } else {
                Decimal::ONE
            };
            if div_fx <= Decimal::ZERO {
                continue;
            }

            let open_usd = (o_raw / div_fx).round_dp(4);
            let high_usd = (h_raw / div_fx).round_dp(4);
            let low_usd = (l_raw / div_fx).round_dp(4);
            let close_usd = (c_raw / div_fx).round_dp(4);

            bars.push(MarketBarRow {
                bar_date: date,
                symbol: base_symbol.to_owned(),
                asset_class: AssetClass::BistEquity,
                open_usd,
                high_usd: high_usd.max(low_usd),
                low_usd: low_usd.min(high_usd),
                close_usd,
                usd_try_rate: fx.round_dp(4),
                source: "yahoo-live".to_owned(),
                fetched_at: now,
            });
        }

        let live_px = meta
            .get("regularMarketPrice")
            .and_then(parse_json_decimal)
            .filter(|d| *d > Decimal::ZERO)
            .unwrap_or(last_native_close);

        let fund = FundamentalSnapshot {
            company_name: meta
                .get("longName")
                .or_else(|| meta.get("shortName"))
                .and_then(parse_json_string),
            exchange: meta.get("fullExchangeName").and_then(parse_json_string),
            currency: Some(native_currency.clone()),
            fifty_two_week_high: meta.get("fiftyTwoWeekHigh").and_then(parse_json_decimal),
            fifty_two_week_low: meta.get("fiftyTwoWeekLow").and_then(parse_json_decimal),
            data_note: "Canlı 5 yıllık haftalık + günlük Yahoo Finance verisi çekildi.".to_owned(),
            ..FundamentalSnapshot::default()
        };

        Some((bars, fund, native_currency, live_px))
    }

    async fn fetch_yahoo_fx_weekly_map(
        &self,
    ) -> Option<std::collections::BTreeMap<NaiveDate, Decimal>> {
        let url = "https://query1.finance.yahoo.com/v8/finance/chart/TRY=X?range=5y&interval=1wk";
        let resp = self.client.get(url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body: serde_json::Value = resp.json().await.ok()?;
        let result = body.get("chart")?.get("result")?.get(0)?;
        let timestamps = result.get("timestamp")?.as_array()?;
        let closes = result
            .get("indicators")?
            .get("quote")?
            .get(0)?
            .get("close")?
            .as_array()?;

        let mut map = std::collections::BTreeMap::new();
        for (idx, ts_val) in timestamps.iter().enumerate() {
            if let (Some(ts), Some(px)) = (
                ts_val.as_i64(),
                closes.get(idx).and_then(parse_json_decimal),
            ) {
                if px > Decimal::ZERO {
                    if let Some(dt) = DateTime::from_timestamp(ts, 0) {
                        map.insert(dt.date_naive(), px);
                    }
                }
            }
        }
        Some(map)
    }

    async fn fetch_yahoo_fundamentals(
        &self,
        yahoo_ticker: &str,
        market: &str,
        usd_try: Decimal,
    ) -> Option<FundamentalSnapshot> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(6))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
            .build()
            .ok()?;

        let init = client.get("https://fc.yahoo.com").send().await.ok()?;
        let mut cookie_parts = Vec::new();
        for hv in init.headers().get_all(reqwest::header::SET_COOKIE) {
            if let Ok(s) = hv.to_str() {
                if let Some(first) = s.split(';').next() {
                    cookie_parts.push(first.to_owned());
                }
            }
        }
        if cookie_parts.is_empty() {
            return None;
        }
        let cookie_header = cookie_parts.join("; ");
        let crumb_resp = client
            .get("https://query2.finance.yahoo.com/v1/test/getcrumb")
            .header(reqwest::header::COOKIE, &cookie_header)
            .send()
            .await
            .ok()?;
        if !crumb_resp.status().is_success() {
            return None;
        }
        let crumb = crumb_resp.text().await.ok()?.trim().to_owned();
        if crumb.is_empty() || crumb.contains('<') {
            return None;
        }

        let resp = client
            .get(format!(
                "https://query2.finance.yahoo.com/v10/finance/quoteSummary/{yahoo_ticker}"
            ))
            .query(&[
                (
                    "modules",
                    "assetProfile,summaryDetail,defaultKeyStatistics,financialData",
                ),
                ("crumb", crumb.as_str()),
            ])
            .header(reqwest::header::COOKIE, &cookie_header)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body: serde_json::Value = resp.json().await.ok()?;
        let res = body.get("quoteSummary")?.get("result")?.get(0)?;
        let profile = res.get("assetProfile");
        let summary = res.get("summaryDetail");
        let stats = res.get("defaultKeyStatistics");
        let fin = res.get("financialData");

        let fin_currency = fin
            .and_then(|f| f.get("financialCurrency"))
            .and_then(parse_json_string);
        let reports_in_usd = fin_currency.as_deref() == Some("USD");

        let market_cap_to_usd = |raw: Option<Decimal>| {
            raw.map(|v| {
                if market == "BIST" && usd_try > Decimal::ZERO {
                    (v / usd_try).round_dp(0)
                } else {
                    v.round_dp(0)
                }
            })
        };
        let fcf_to_usd = |raw: Option<Decimal>| {
            raw.map(|v| {
                if market == "BIST" && !reports_in_usd && usd_try > Decimal::ZERO {
                    (v / usd_try).round_dp(0)
                } else {
                    v.round_dp(0)
                }
            })
        };
        let to_pct = |v: Option<Decimal>| v.map(|d| (d * Decimal::from(100)).round_dp(2));

        let raw_pb = stats
            .and_then(|s| s.get("priceToBook"))
            .and_then(parse_json_decimal)
            .map(|d| {
                if market == "BIST"
                    && reports_in_usd
                    && usd_try > Decimal::from(5)
                    && d > Decimal::from(5)
                {
                    (d / usd_try).round_dp(2)
                } else {
                    d.round_dp(2)
                }
            });
        let raw_ev_ebitda = stats
            .and_then(|s| s.get("enterpriseToEbitda"))
            .and_then(parse_json_decimal)
            .map(|d| {
                if market == "BIST"
                    && reports_in_usd
                    && usd_try > Decimal::from(5)
                    && d > Decimal::from(25)
                {
                    (d / usd_try).round_dp(2)
                } else {
                    d.round_dp(2)
                }
            });

        let analyst_count = fin
            .and_then(|f| f.get("numberOfAnalystOpinions"))
            .and_then(|v| v.get("raw").and_then(|r| r.as_u64()).or_else(|| v.as_u64()))
            .and_then(|n| u32::try_from(n).ok());

        Some(FundamentalSnapshot {
            company_name: None,
            exchange: None,
            currency: fin_currency,
            sector: profile
                .and_then(|p| p.get("sector"))
                .and_then(parse_json_string),
            industry: profile
                .and_then(|p| p.get("industry"))
                .and_then(parse_json_string),
            market_cap_usd: market_cap_to_usd(
                summary
                    .and_then(|s| s.get("marketCap"))
                    .and_then(parse_json_decimal),
            ),
            trailing_pe: summary
                .and_then(|s| s.get("trailingPE"))
                .and_then(parse_json_decimal)
                .map(|d| d.round_dp(2)),
            forward_pe: summary
                .and_then(|s| s.get("forwardPE"))
                .and_then(parse_json_decimal)
                .map(|d| d.round_dp(2)),
            price_to_book: raw_pb,
            ev_to_ebitda: raw_ev_ebitda,
            dividend_yield_pct: to_pct(
                summary
                    .and_then(|s| s.get("dividendYield"))
                    .and_then(parse_json_decimal),
            ),
            profit_margin_pct: to_pct(
                fin.and_then(|f| f.get("profitMargins"))
                    .and_then(parse_json_decimal),
            ),
            operating_margin_pct: to_pct(
                fin.and_then(|f| f.get("operatingMargins"))
                    .and_then(parse_json_decimal),
            ),
            roe_pct: to_pct(
                fin.and_then(|f| f.get("returnOnEquity"))
                    .and_then(parse_json_decimal),
            ),
            debt_to_equity: fin
                .and_then(|f| f.get("debtToEquity"))
                .and_then(parse_json_decimal)
                .map(|d| d.round_dp(2)),
            revenue_growth_pct: to_pct(
                fin.and_then(|f| f.get("revenueGrowth"))
                    .and_then(parse_json_decimal),
            ),
            earnings_growth_pct: to_pct(
                fin.and_then(|f| f.get("earningsGrowth"))
                    .and_then(parse_json_decimal),
            ),
            free_cash_flow_usd: fcf_to_usd(
                fin.and_then(|f| f.get("freeCashflow"))
                    .and_then(parse_json_decimal),
            ),
            analyst_target_mean: fin
                .and_then(|f| f.get("targetMeanPrice"))
                .and_then(parse_json_decimal)
                .map(|d| d.round_dp(2)),
            analyst_recommendation: fin
                .and_then(|f| f.get("recommendationKey"))
                .and_then(parse_json_string),
            analyst_count,
            fifty_two_week_high: None,
            fifty_two_week_low: None,
            data_note:
                "Canlı Yahoo Finance fiyat, bilanço, nakit akışı ve analist hedefleri çekildi."
                    .to_owned(),
        })
    }
}

fn parse_rss_items(xml: &str, max_items: usize) -> Vec<NewsHeadline> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<item>") {
        let after = &rest[start + 6..];
        let Some(end) = after.find("</item>") else {
            break;
        };
        let block = &after[..end];
        rest = &after[end + 7..];

        let title = extract_xml_tag(block, "title").unwrap_or_default();
        let link = extract_xml_tag(block, "link").unwrap_or_default();
        let pub_date = extract_xml_tag(block, "pubDate").unwrap_or_default();
        let source =
            extract_xml_tag(block, "source").unwrap_or_else(|| "Google Haberler".to_owned());

        if !title.is_empty() && !link.is_empty() {
            out.push(NewsHeadline {
                title,
                publisher: source,
                link,
                published_at: pub_date,
            });
        }
        if out.len() >= max_items {
            break;
        }
    }
    out
}

fn extract_xml_tag(block: &str, tag: &str) -> Option<String> {
    let open_prefix = format!("<{tag}");
    let s = block.find(&open_prefix)?;
    let after_open = &block[s + open_prefix.len()..];
    let gt = after_open.find('>')?;
    let body_start = &after_open[gt + 1..];
    let close = format!("</{tag}>");
    let end = body_start.find(&close)?;
    let raw = body_start[..end].trim();
    let unescaped = raw
        .trim_start_matches("<![CDATA[")
        .trim_end_matches("]]>")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">");
    Some(unescaped.trim().to_owned())
}

fn merge_fundamentals(base: &mut FundamentalSnapshot, extra: FundamentalSnapshot) {
    if extra.sector.is_some() {
        base.sector = extra.sector;
    }
    if extra.industry.is_some() {
        base.industry = extra.industry;
    }
    if extra.market_cap_usd.is_some() {
        base.market_cap_usd = extra.market_cap_usd;
    }
    if extra.trailing_pe.is_some() {
        base.trailing_pe = extra.trailing_pe;
    }
    if extra.forward_pe.is_some() {
        base.forward_pe = extra.forward_pe;
    }
    if extra.price_to_book.is_some() {
        base.price_to_book = extra.price_to_book;
    }
    if extra.ev_to_ebitda.is_some() {
        base.ev_to_ebitda = extra.ev_to_ebitda;
    }
    if extra.dividend_yield_pct.is_some() {
        base.dividend_yield_pct = extra.dividend_yield_pct;
    }
    if extra.profit_margin_pct.is_some() {
        base.profit_margin_pct = extra.profit_margin_pct;
    }
    if extra.operating_margin_pct.is_some() {
        base.operating_margin_pct = extra.operating_margin_pct;
    }
    if extra.roe_pct.is_some() {
        base.roe_pct = extra.roe_pct;
    }
    if extra.debt_to_equity.is_some() {
        base.debt_to_equity = extra.debt_to_equity;
    }
    if extra.revenue_growth_pct.is_some() {
        base.revenue_growth_pct = extra.revenue_growth_pct;
    }
    if extra.earnings_growth_pct.is_some() {
        base.earnings_growth_pct = extra.earnings_growth_pct;
    }
    if extra.free_cash_flow_usd.is_some() {
        base.free_cash_flow_usd = extra.free_cash_flow_usd;
    }
    if extra.analyst_target_mean.is_some() {
        base.analyst_target_mean = extra.analyst_target_mean;
    }
    if extra.analyst_recommendation.is_some() {
        base.analyst_recommendation = extra.analyst_recommendation;
    }
    if extra.analyst_count.is_some() {
        base.analyst_count = extra.analyst_count;
    }
    base.data_note = extra.data_note;
}

async fn resolve_ticker(
    cleaned: &str,
    market: MarketKind,
    store: &Store,
) -> (String, &'static str, String) {
    if let Some(stripped) = cleaned.strip_suffix(".IS") {
        return (stripped.to_owned(), "BIST", cleaned.to_owned());
    }
    match market {
        MarketKind::Bist => (cleaned.to_owned(), "BIST", format!("{cleaned}.IS")),
        MarketKind::Us => (cleaned.to_owned(), "US", cleaned.to_owned()),
        MarketKind::Auto => {
            let in_local_bist = KNOWN_BIST_TICKERS.contains(&cleaned)
                || store
                    .list_watchlists()
                    .await
                    .map(|ws| {
                        ws.iter()
                            .any(|w| w.symbol == cleaned && w.asset_class == AssetClass::BistEquity)
                    })
                    .unwrap_or(false);
            if in_local_bist {
                (cleaned.to_owned(), "BIST", format!("{cleaned}.IS"))
            } else {
                (cleaned.to_owned(), "US", cleaned.to_owned())
            }
        }
    }
}
