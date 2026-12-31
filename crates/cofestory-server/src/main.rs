use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use cofestory_server::{ServerMode, build_router_with_options};
use cofestory_storage::{GoogleOAuthEndpoints, PlatformSecretStore, SqliteRepository, SyncManager};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("cofestory_server=info,tower_http=info"));
    tracing_subscriber::fmt().with_env_filter(env_filter).init();

    let server_mode = ServerMode::from_env().map_err(anyhow::Error::msg)?;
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
        Arc::clone(&secrets) as Arc<dyn cofestory_storage::SecretStore>,
        GoogleOAuthEndpoints::default(),
    ));

    let app = build_router_with_options(repo, Arc::clone(&sync), server_mode);
    let addr: SocketAddr = bind_raw
        .parse()
        .with_context(|| format!("invalid COFESTORY_BIND address: {bind_raw}"))?;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind TCP listener on {addr}"))?;

    tracing::info!(
        "CofeStory server listening on http://{addr} (mode={}, db={db_url})",
        server_mode.as_str()
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    let _ = tokio::time::timeout(Duration::from_secs(8), sync.sync_on_exit_if_enabled()).await;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut stream) => {
                let _ = stream.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("Shutdown signal received, stopping CofeStory server gracefully");
}
