use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use cofestory_server::{ServerMode, ServerSecurityOptions, build_router_with_security, tls};
use cofestory_storage::{
    AiProviderEndpoints, AiService, GoogleOAuthEndpoints, PlatformSecretStore, SqliteRepository,
    SyncManager, handle_mcp_request,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tracing_subscriber::EnvFilter;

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

    if is_mcp_stdio {
        tracing::info!("CofeStory MCP stdio server started (db={db_url})");
        let stdin = BufReader::new(tokio::io::stdin());
        let mut lines = stdin.lines();
        let mut stdout = tokio::io::stdout();
        while let Some(line) = lines.next_line().await? {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let payload: serde_json::Value = match serde_json::from_str(trimmed) {
                Ok(v) => v,
                Err(err) => {
                    let resp = serde_json::json!({
                        "jsonrpc": "2.0",
                        "id": null,
                        "error": { "code": -32700, "message": format!("Parse error: {err}") }
                    });
                    stdout.write_all(resp.to_string().as_bytes()).await?;
                    stdout.write_all(b"\n").await?;
                    stdout.flush().await?;
                    continue;
                }
            };
            let result = handle_mcp_request(&repo, &payload).await;
            if result.mutated {
                sync.trigger_on_save_if_enabled();
            }
            if let Some(resp) = result.response {
                stdout.write_all(resp.to_string().as_bytes()).await?;
                stdout.write_all(b"\n").await?;
                stdout.flush().await?;
            }
        }
        return Ok(());
    }

    let ai = Arc::new(AiService::new(
        Arc::clone(&repo),
        secrets,
        AiProviderEndpoints::default(),
    ));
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
    let allow_insecure_remote_mcp = std::env::var("COFESTORY_MCP_ALLOW_INSECURE_HTTP")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"));
    let tls_paths = tls::TlsPaths::from_env().map_err(anyhow::Error::msg)?;
    let tls_enabled = tls_paths.is_some();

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
        },
    );
    let addr: SocketAddr = bind_raw
        .parse()
        .with_context(|| format!("invalid COFESTORY_BIND address: {bind_raw}"))?;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind TCP listener on {addr}"))?;

    if let Some(paths) = tls_paths {
        let acceptor = tls::load_tls_acceptor(&paths.cert_path, &paths.key_path)?;
        tracing::info!(
            "CofeStory server listening on https://{addr} (mode={}, db={db_url}, tls=native)",
            server_mode.as_str()
        );
        tls::serve_tls(listener, acceptor, app, shutdown_signal()).await?;
    } else {
        tracing::info!(
            "CofeStory server listening on http://{addr} (mode={}, db={db_url}, tls=proxy-or-local)",
            server_mode.as_str()
        );
        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal())
            .await?;
    }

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
