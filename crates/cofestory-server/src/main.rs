use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use cofestory_server::{ServerMode, ServerSecurityOptions, build_router_with_security, tls};
use cofestory_storage::{
    AiProviderEndpoints, AiService, GoogleOAuthEndpoints, PlatformSecretStore, SqliteRepository,
    SyncManager, run_mcp_stdio,
};
use tracing_subscriber::EnvFilter;

fn parse_db_arg() -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    for i in 0..args.len() {
        if args[i] == "--db"
            && let Some(val) = args.get(i + 1)
            && !val.trim().is_empty()
        {
            return Some(val.trim().to_string());
        }
        if let Some(val) = args[i].strip_prefix("--db=")
            && !val.trim().is_empty()
        {
            return Some(val.trim().to_string());
        }
    }
    None
}

fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
}

/// Opens the Web UI in the default browser. Headless hosts only get a warning.
fn open_browser(url: &str) {
    if let Err(err) = open::that_detached(url) {
        tracing::warn!("could not open a browser at {url}: {err}");
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let is_mcp_stdio = std::env::args().any(|a| a == "--mcp");
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("cofestory_server=info,tower_http=info"));
    if is_mcp_stdio {
        // Keep stdout clean for MCP JSON-RPC 2.0 frames.
        tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .with_writer(std::io::stderr)
            .init();
    } else {
        tracing_subscriber::fmt().with_env_filter(env_filter).init();
    }

    let server_mode = ServerMode::from_env().map_err(anyhow::Error::msg)?;
    let bind_raw = std::env::var("COFESTORY_BIND").unwrap_or_else(|_| "0.0.0.0:3000".to_string());
    let db_path = parse_db_arg()
        .or_else(|| std::env::var("COFESTORY_DB_PATH").ok())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "./data/cofestory.db".to_string());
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
    let clean_db_path = db_path
        .strip_prefix("sqlite://")
        .or_else(|| db_path.strip_prefix("sqlite:"))
        .unwrap_or(&db_path);
    let data_dir = Path::new(clean_db_path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("./data"));
    let secrets = Arc::new(PlatformSecretStore::new(data_dir));
    let sync = Arc::new(SyncManager::new(
        Arc::clone(&repo),
        Arc::clone(&secrets) as Arc<dyn cofestory_storage::SecretStore>,
        GoogleOAuthEndpoints::default(),
    ));
    let ai = Arc::new(AiService::new(
        Arc::clone(&repo),
        secrets,
        AiProviderEndpoints::default(),
    ));

    if is_mcp_stdio {
        tracing::info!("CofeStory MCP stdio server started (db={db_url})");
        run_mcp_stdio(repo, sync, ai)
            .await
            .map_err(|e| anyhow::anyhow!(e))?;
        return Ok(());
    }

    let api_token = std::env::var("COFESTORY_API_TOKEN")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let public_url = match std::env::var("COFESTORY_PUBLIC_URL") {
        Ok(raw) if !raw.trim().is_empty() => {
            Some(tls::parse_public_https_url(&raw).map_err(anyhow::Error::msg)?)
        }
        _ => None,
    };
    let allow_insecure_remote_mcp = env_flag("COFESTORY_MCP_ALLOW_INSECURE_HTTP");
    let should_open_browser =
        std::env::args().any(|a| a == "--open") || env_flag("COFESTORY_OPEN_BROWSER");
    let tls_paths = tls::TlsPaths::from_env().map_err(anyhow::Error::msg)?;
    let tls_enabled = tls_paths.is_some();

    let addr: SocketAddr = bind_raw
        .parse()
        .with_context(|| format!("invalid COFESTORY_BIND address: {bind_raw}"))?;
    let app = build_router_with_security(
        repo,
        Arc::clone(&sync),
        ai,
        server_mode,
        ServerSecurityOptions {
            api_token,
            tls_enabled,
            public_url,
            allow_insecure_remote_mcp,
            db_path_display: clean_db_path.to_string(),
            listen_port: addr.port(),
        },
    );
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind TCP listener on {addr}"))?;

    let browser_url = format!(
        "{}://localhost:{}",
        if tls_enabled { "https" } else { "http" },
        addr.port()
    );

    if let Some(paths) = tls_paths {
        let acceptor = tls::load_tls_acceptor(&paths.cert_path, &paths.key_path)?;
        tracing::info!(
            "CofeStory server listening on https://{addr} (TLS enabled, mode={}, db={db_url})",
            server_mode.as_str()
        );
        tracing::info!("Open CofeStory in your browser: {browser_url}");
        if should_open_browser {
            open_browser(&browser_url);
        }
        tls::serve_tls(listener, acceptor, app, shutdown_signal()).await?;
    } else {
        tracing::info!(
            "CofeStory server listening on http://{addr} (mode={}, db={db_url})",
            server_mode.as_str()
        );
        tracing::info!("Open CofeStory in your browser: {browser_url}");
        if should_open_browser {
            open_browser(&browser_url);
        }
        let (stopping_tx, stopping_rx) = tokio::sync::oneshot::channel::<()>();
        let server = axum::serve(listener, app).with_graceful_shutdown(async move {
            shutdown_signal().await;
            let _ = stopping_tx.send(());
        });
        // Open `/api/events` streams never finish on their own, so bound the graceful drain;
        // otherwise a connected browser tab would block exit and the sync-on-exit below.
        tokio::select! {
            result = server.into_future() => result?,
            () = drain_deadline(stopping_rx) => {
                tracing::info!("Closing remaining live connections");
            }
        }
    }

    let _ = tokio::time::timeout(Duration::from_secs(8), sync.sync_on_exit_if_enabled()).await;
    Ok(())
}

/// Resolves a short grace period after shutdown begins.
async fn drain_deadline(stopping: tokio::sync::oneshot::Receiver<()>) {
    if stopping.await.is_err() {
        std::future::pending::<()>().await;
    }
    tokio::time::sleep(Duration::from_secs(2)).await;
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
