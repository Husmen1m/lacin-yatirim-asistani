#![forbid(unsafe_code)]

use std::path::Path;

use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RagError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json parse error in `{file}`: {source}")]
    Json {
        file: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("query cannot be empty")]
    EmptyQuery,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RagIndexStats {
    pub indexed_videos: i64,
    pub indexed_chunks: i64,
    pub newly_indexed_videos: usize,
}

/// Strictly verbatim evidence hit from a local transcript JSON — ZERO fabrication.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RagHit {
    pub video_id: String,
    pub video_title: String,
    pub published_at: String,
    pub published_date: String,
    pub timestamp: String,
    pub start_seconds: i64,
    pub youtube_url: String,
    pub verbatim_quote: String,
    pub relevance_score: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RagSearchResponse {
    pub query: String,
    pub total_hits: usize,
    pub indexed_videos: i64,
    pub indexed_chunks: i64,
    pub zero_fabrication_notice: String,
    pub hits: Vec<RagHit>,
}

#[derive(Debug, Deserialize)]
struct TranscriptFile {
    #[serde(default)]
    video_id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    published_date: String,
    #[serde(default)]
    transcript: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedParagraph {
    pub timestamp_label: String,
    pub start_seconds: i64,
    pub verbatim_quote: String,
}

/// Normalizes Turkish diacritics and casing so queries like "sifir maliyet" and "sıfır maliyet"
/// both match exact verbatim paragraphs cleanly.
pub fn normalize_turkish(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            'ç' | 'Ç' => out.push('c'),
            'ğ' | 'Ğ' => out.push('g'),
            'ı' | 'I' | 'İ' => out.push('i'),
            'ö' | 'Ö' => out.push('o'),
            'ş' | 'Ş' => out.push('s'),
            'ü' | 'Ü' => out.push('u'),
            c if c.is_ascii_alphanumeric() => out.push(c.to_ascii_lowercase()),
            c if c.is_alphanumeric() => {
                for lc in c.to_lowercase() {
                    out.push(lc);
                }
            }
            _ => out.push(' '),
        }
    }
    out
}

/// Parses `[MM:SS]` or `[HH:MM:SS]` timestamp label into total seconds.
pub fn parse_timestamp_seconds(label: &str) -> Option<i64> {
    let inner = label.trim().trim_start_matches('[').trim_end_matches(']');
    let parts: Vec<&str> = inner.split(':').collect();
    match parts.as_slice() {
        [mm, ss] => {
            let m: i64 = mm.parse().ok()?;
            let s: i64 = ss.parse().ok()?;
            if m >= 0 && (0..60).contains(&s) {
                Some(m * 60 + s)
            } else {
                None
            }
        }
        [hh, mm, ss] => {
            let h: i64 = hh.parse().ok()?;
            let m: i64 = mm.parse().ok()?;
            let s: i64 = ss.parse().ok()?;
            if h >= 0 && (0..60).contains(&m) && (0..60).contains(&s) {
                Some(h * 3600 + m * 60 + s)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Formats seconds as `[MM:SS]` (or `[HH:MM:SS]` when >= 1 hour).
pub fn format_timestamp_label(seconds: i64) -> String {
    let s = seconds.max(0);
    let hours = s / 3600;
    let mins = (s % 3600) / 60;
    let secs = s % 60;
    if hours > 0 {
        format!("[{hours:02}:{mins:02}:{secs:02}]")
    } else {
        format!("[{mins:02}:{secs:02}]")
    }
}

/// Splits a raw transcript text into timestamped verbatim paragraphs.
pub fn parse_transcript_paragraphs(transcript: &str) -> Vec<ParsedParagraph> {
    let mut paragraphs = Vec::new();
    let mut last_seconds: i64 = 0;

    for raw_block in transcript.split("\n\n") {
        let block = raw_block.trim();
        if block.is_empty() {
            continue;
        }
        let (ts_label, secs, body) = if block.starts_with('[') {
            if let Some(close_idx) = block.find(']') {
                let candidate = &block[..=close_idx];
                if let Some(parsed) = parse_timestamp_seconds(candidate) {
                    last_seconds = parsed;
                    let rest = block[close_idx + 1..].trim();
                    let label = format_timestamp_label(parsed);
                    (label, parsed, rest)
                } else {
                    (format_timestamp_label(last_seconds), last_seconds, block)
                }
            } else {
                (format_timestamp_label(last_seconds), last_seconds, block)
            }
        } else {
            (format_timestamp_label(last_seconds), last_seconds, block)
        };

        if !body.is_empty() {
            paragraphs.push(ParsedParagraph {
                timestamp_label: ts_label,
                start_seconds: secs,
                verbatim_quote: body.to_owned(),
            });
        }
    }
    paragraphs
}

pub fn build_youtube_timestamp_url(video_id: &str, start_seconds: i64) -> String {
    format!("https://youtu.be/{video_id}?t={}", start_seconds.max(0))
}

/// Returns current indexed video & chunk counts in SQLite.
pub async fn index_stats(pool: &SqlitePool) -> Result<RagIndexStats, RagError> {
    let row = sqlx::query("SELECT COUNT(DISTINCT video_id), COUNT(*) FROM rag_chunks")
        .fetch_one(pool)
        .await?;
    Ok(RagIndexStats {
        indexed_videos: row.get(0),
        indexed_chunks: row.get(1),
        newly_indexed_videos: 0,
    })
}

/// Indexes all transcript JSON files in `transcripts_dir` into SQLite FTS5.
/// Idempotent: skips already-indexed video_ids so startup is instant once indexed.
pub async fn index_transcripts_dir(
    pool: &SqlitePool,
    transcripts_dir: &Path,
) -> Result<RagIndexStats, RagError> {
    if !transcripts_dir.exists() {
        return index_stats(pool).await;
    }

    let existing_rows = sqlx::query("SELECT DISTINCT video_id FROM rag_chunks")
        .fetch_all(pool)
        .await?;
    let mut existing: std::collections::HashSet<String> = existing_rows
        .into_iter()
        .map(|r| r.get::<String, _>(0))
        .collect();

    let mut json_files = Vec::new();
    for entry in std::fs::read_dir(transcripts_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            json_files.push(path);
        }
    }
    json_files.sort();

    let mut newly_indexed_videos = 0_usize;
    let mut tx = pool.begin().await?;

    for path in json_files {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if stem == "catalog" || existing.contains(stem) {
            continue;
        }

        let raw = std::fs::read_to_string(&path)?;
        let tf: TranscriptFile = match serde_json::from_str(&raw) {
            Ok(doc) => doc,
            Err(_) => continue,
        };
        if tf.video_id.trim().is_empty() || tf.transcript.trim().is_empty() {
            continue;
        }
        if existing.contains(&tf.video_id) {
            continue;
        }

        let paragraphs = parse_transcript_paragraphs(&tf.transcript);
        let pub_date = if tf.published_date.is_empty() && tf.published_at.len() >= 10 {
            tf.published_at[..10].to_owned()
        } else {
            tf.published_date.clone()
        };

        for p in paragraphs {
            let yt_url = build_youtube_timestamp_url(&tf.video_id, p.start_seconds);
            let norm = format!(
                "{} {}",
                normalize_turkish(&tf.title),
                normalize_turkish(&p.verbatim_quote)
            );
            sqlx::query(
                "INSERT OR IGNORE INTO rag_chunks (
                    video_id, video_title, published_at, published_date,
                    timestamp_label, start_seconds, youtube_url, verbatim_quote, normalized_text
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )
            .bind(&tf.video_id)
            .bind(&tf.title)
            .bind(&tf.published_at)
            .bind(&pub_date)
            .bind(&p.timestamp_label)
            .bind(p.start_seconds)
            .bind(&yt_url)
            .bind(&p.verbatim_quote)
            .bind(&norm)
            .execute(&mut *tx)
            .await?;
        }

        existing.insert(tf.video_id);
        newly_indexed_videos += 1;
    }

    tx.commit().await?;
    let mut stats = index_stats(pool).await?;
    stats.newly_indexed_videos = newly_indexed_videos;
    Ok(stats)
}

fn build_fts_query(raw_query: &str, use_or: bool) -> Option<String> {
    let norm = normalize_turkish(raw_query);
    let tokens: Vec<String> = norm
        .split_whitespace()
        .filter(|t| t.len() >= 2)
        .take(10)
        .map(|t| format!("\"{t}\"*"))
        .collect();
    if tokens.is_empty() {
        return None;
    }
    let sep = if use_or { " OR " } else { " AND " };
    Some(tokens.join(sep))
}

/// Executes local SQLite FTS5 search returning strictly verbatim quotes + timestamps + YouTube links.
pub async fn search_transcripts(
    pool: &SqlitePool,
    query: &str,
    limit: usize,
) -> Result<RagSearchResponse, RagError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(RagError::EmptyQuery);
    }

    let capped_limit = i64::try_from(limit.clamp(1, 50)).unwrap_or(10);
    let stats = index_stats(pool).await?;

    let mut rows = Vec::new();
    if let Some(and_q) = build_fts_query(trimmed, false) {
        rows = query_fts_rows(pool, &and_q, capped_limit).await?;
    }
    // If strict AND yields no results for multi-word query, fall back to OR ranked by BM25.
    if rows.is_empty() {
        if let Some(or_q) = build_fts_query(trimmed, true) {
            rows = query_fts_rows(pool, &or_q, capped_limit).await?;
        }
    }

    let mut hits = Vec::with_capacity(rows.len());
    for r in rows {
        let score_milli: i64 = r.get(7);
        let score_whole = score_milli / 1000;
        let score_frac = (score_milli % 1000).abs();
        hits.push(RagHit {
            video_id: r.get(0),
            video_title: r.get(1),
            published_at: r.get(2),
            published_date: r.get(3),
            timestamp: r.get(4),
            start_seconds: r.get(5),
            youtube_url: r.get(6),
            verbatim_quote: r.get(8),
            relevance_score: format!("{score_whole}.{score_frac:03}"),
        });
    }

    Ok(RagSearchResponse {
        query: trimmed.to_owned(),
        total_hits: hits.len(),
        indexed_videos: stats.indexed_videos,
        indexed_chunks: stats.indexed_chunks,
        zero_fabrication_notice:
            "Sıfır uydurma: Tüm yanıtlar yalnızca yerel 481 transkript arşivinden birebir zaman damgalı alıntılardır; al/sat kararı üretmez."
                .to_owned(),
        hits,
    })
}

async fn query_fts_rows(
    pool: &SqlitePool,
    fts_expr: &str,
    limit: i64,
) -> Result<Vec<sqlx::sqlite::SqliteRow>, RagError> {
    // Score is cast to INTEGER in SQLite to maintain zero f64 in Rust production code.
    let rows = sqlx::query(
        "SELECT c.video_id, c.video_title, c.published_at, c.published_date,
                c.timestamp_label, c.start_seconds, c.youtube_url,
                CAST(ROUND(bm25(rag_chunks_fts) * -1000) AS INTEGER) AS score_milli,
                c.verbatim_quote
         FROM rag_chunks_fts
         INNER JOIN rag_chunks c ON c.id = rag_chunks_fts.rowid
         WHERE rag_chunks_fts MATCH ?1
         ORDER BY bm25(rag_chunks_fts) ASC
         LIMIT ?2",
    )
    .bind(fts_expr)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_paragraphs_timestamps_and_turkish_folding() {
        let sample = "[00:02] Selamlar millet.\n\n[08:29] Uzun süre avlayıp toplayabiliyorsan avcı toplayıcı strateji gerçek tüyo budur.\n\n[01:02:05] Sıfır maliyet ve yedek akçe.";
        let parsed = parse_transcript_paragraphs(sample);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].start_seconds, 2);
        assert_eq!(parsed[1].timestamp_label, "[08:29]");
        assert_eq!(parsed[1].start_seconds, 509);
        assert_eq!(parsed[2].start_seconds, 3725);
        assert_eq!(
            build_youtube_timestamp_url("-2j5AMhUUMo", 509),
            "https://youtu.be/-2j5AMhUUMo?t=509"
        );
        assert_eq!(
            normalize_turkish("Sıfır Maliyet & Yedek Akçe"),
            "sifir maliyet   yedek akce"
        );
    }

    #[tokio::test]
    async fn fts5_indexes_and_returns_verbatim_quotes_with_links(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let store = store::Store::connect_in_memory().await?;
        // Index one real transcript file via a temp dir or directly test the workspace transcripts
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/sources/lacin-arikan");
        if dir.exists() {
            // Test indexing a subset or full dir (fast in memory!)
            let stats = index_transcripts_dir(store.pool(), &dir).await?;
            assert!(
                stats.indexed_videos >= 400,
                "expected >=400 indexed videos, got {}",
                stats.indexed_videos
            );
            assert!(stats.indexed_chunks >= 5000);

            let res = search_transcripts(store.pool(), "sifir maliyet", 5).await?;
            assert!(!res.hits.is_empty(), "expected hits for 'sifir maliyet'");
            let first = &res.hits[0];
            assert!(!first.video_id.is_empty());
            assert!(first.youtube_url.contains("?t="));
            assert!(first.timestamp.starts_with('['));
            assert!(!first.verbatim_quote.is_empty());
        }
        Ok(())
    }
}
