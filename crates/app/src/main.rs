#![forbid(unsafe_code)]

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use api::{build_api_router, AppState};
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Router;
use clap::Parser;
use data::MarketDataService;
use rules::RuleCatalog;
use rust_embed::Embed;
use store::{AppConfig, Store};
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing::{info, warn};

#[derive(Embed)]
#[folder = "../../web/dist"]
struct WebAssets;

#[derive(Debug, Parser)]
#[command(
    name = "lacin-yatirim-asistani",
    about = "Laçin Yatırım Asistanı — Tek Binary Kişisel Portföy Karar Destek Sistemi & Yerel Kanıtlı RAG"
)]
struct Cli {
    /// Path to profile TOML configuration (e.g. config/demo.toml)
    #[arg(long, default_value = "config/demo.toml")]
    config: PathBuf,

    /// Path to SQLite database file
    #[arg(long, default_value = "data/lacin.sqlite")]
    db: PathBuf,

    /// Path to canonical rules YAML
    #[arg(long, default_value = "rules/lacin-rules-v1.yaml")]
    rules_path: PathBuf,

    /// Directory containing local transcript JSON files (481 videos)
    #[arg(long, default_value = "data/sources/lacin-arikan")]
    transcripts_dir: PathBuf,

    /// Seed realistic multi-year demo portfolio if database is empty
    #[arg(long, default_value_t = false)]
    seed_demo: bool,

    /// Disable live external HTTP adapter fetches (use local cache only)
    #[arg(long, default_value_t = false)]
    offline: bool,

    /// Bind host address
    #[arg(long, default_value = "127.0.0.1")]
    host: String,

    /// Bind TCP port
    #[arg(long, default_value_t = 3080)]
    port: u16,
}

async fn static_handler(uri: Uri) -> Response {
    let raw_path = uri.path().trim_start_matches('/');
    let path = if raw_path.is_empty() {
        "index.html"
    } else {
        raw_path
    };

    if let Some(file) = WebAssets::get(path) {
        let mime = mime_guess::from_path(path).first_or_octet_stream();
        return (
            [(header::CONTENT_TYPE, mime.as_ref().to_owned())],
            file.data.into_owned(),
        )
            .into_response();
    }

    // SPA fallback to index.html for client-side routes (never for /api/*)
    if !path.starts_with("api/") {
        if let Some(index) = WebAssets::get("index.html") {
            return (
                [(header::CONTENT_TYPE, "text/html; charset=utf-8".to_owned())],
                index.data.into_owned(),
            )
                .into_response();
        }
    }

    (StatusCode::NOT_FOUND, "Not Found").into_response()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();

    let config = AppConfig::from_file(&cli.config)?;
    let rules_yaml = std::fs::read_to_string(&cli.rules_path)?;
    let catalog = RuleCatalog::from_yaml_str(&rules_yaml)?;
    info!(
        profile = %config.profile.name,
        rules_count = catalog.rules.len(),
        "Loaded canonical rules and profile config"
    );

    let store = Store::connect(&cli.db).await?;
    info!(db = %cli.db.display(), "SQLite WAL database initialized");

    if cli.seed_demo {
        let seeded = store::seed::seed_demo_if_empty(&store, &config, &catalog).await?;
        if seeded {
            info!("Demo portfolio, historical market bars, and initial proposals seeded");
        } else {
            info!("Database already contains entries; skipping demo seed");
        }
    }

    if cli.transcripts_dir.exists() {
        match rag::index_transcripts_dir(store.pool(), &cli.transcripts_dir).await {
            Ok(stats) => {
                info!(
                    indexed_videos = stats.indexed_videos,
                    indexed_chunks = stats.indexed_chunks,
                    newly_indexed = stats.newly_indexed_videos,
                    "Local SQLite FTS5 transcript index ready"
                );
            }
            Err(err) => {
                warn!(error = %err, "Failed to index local transcripts directory");
            }
        }
    } else {
        warn!(dir = %cli.transcripts_dir.display(), "Transcripts directory not found; RAG index empty");
    }

    let audit_status = store.verify_audit_chain().await?;
    info!(
        chain_valid = audit_status.chain_valid,
        events = audit_status.total_events,
        "Audit log SHA-256 hash chain checked"
    );

    let council_cfg = api::council::CouncilConfig::discover(cli.offline);
    info!(
        dexter_proxy = %council_cfg.dexter_proxy_url,
        has_gemini_key = council_cfg.gemini_api_key.is_some(),
        has_local_dexter_cli = council_cfg.dexter_cli_dir.is_some(),
        "Dual-Analyst Council (Laçin + Dexter) configured"
    );

    let state = AppState {
        store,
        catalog: Arc::new(catalog),
        config: Arc::new(config),
        market: Arc::new(MarketDataService::new(cli.offline)),
        council: Arc::new(council_cfg),
    };

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(|origin, _| {
            let Ok(s) = origin.to_str() else {
                return false;
            };
            s == "http://127.0.0.1"
                || s == "http://localhost"
                || s.starts_with("http://127.0.0.1:")
                || s.starts_with("http://localhost:")
        }))
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .merge(build_api_router(state))
        .fallback(static_handler)
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    let addr: SocketAddr = format!("{}:{}", cli.host, cli.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    info!("Laçin Yatırım Asistanı listening on http://{}", addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    ctrl_c.await;
    info!("Shutdown signal received, stopping server gracefully");
}
