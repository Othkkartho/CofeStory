use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use anyhow::Context;
use cofestory_server::build_router_with_sync;
use cofestory_storage::{GoogleOAuthEndpoints, PlatformSecretStore, SqliteRepository, SyncManager};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("cofestory_server=info,tower_http=info")),
        )
        .init();

    let bind_raw = std::env::var("COFESTORY_BIND").unwrap_or_else(|_| "0.0.0.0:3000".to_string());
    let db_path =
        std::env::var("COFESTORY_DB_PATH").unwrap_or_else(|_| "./data/cofestory.db".to_string());
    let db_url = if db_path.starts_with("sqlite:") {
        db_path.clone()
    } else {
        format!("sqlite://{db_path}")
    };

    let repo = Arc::new(
        SqliteRepository::connect(&db_url)
            .await
            .with_context(|| format!("failed to open SQLite database at {db_url}"))?,
    );
    let data_dir = Path::new(
        db_path
            .strip_prefix("sqlite://")
            .or_else(|| db_path.strip_prefix("sqlite:"))
            .unwrap_or(&db_path),
    )
    .parent()
    .filter(|p| !p.as_os_str().is_empty())
    .unwrap_or_else(|| Path::new("./data"));
    let secrets = Arc::new(PlatformSecretStore::new(data_dir));
    let sync = Arc::new(SyncManager::new(
        Arc::clone(&repo),
        secrets,
        GoogleOAuthEndpoints::default(),
    ));

    let app = build_router_with_sync(repo, sync);
    let addr: SocketAddr = bind_raw
        .parse()
        .with_context(|| format!("invalid COFESTORY_BIND address: {bind_raw}"))?;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind TCP listener on {addr}"))?;

    tracing::info!("CofeStory server listening on http://{addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
