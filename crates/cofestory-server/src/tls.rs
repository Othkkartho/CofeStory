use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;
use axum::Router;
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder as AutoServerBuilder;
use hyper_util::service::TowerToHyperService;
use rustls::ServerConfig;
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

/// Paths to the PEM-encoded TLS certificate chain and private key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsPaths {
    pub cert_path: PathBuf,
    pub key_path: PathBuf,
}

impl TlsPaths {
    /// Reads `COFESTORY_TLS_CERT_PATH` and `COFESTORY_TLS_KEY_PATH` from environment variables.
    ///
    /// Returns `Ok(None)` when neither is set; returns an explicit error if only one is set.
    pub fn from_env() -> Result<Option<Self>, String> {
        let cert = std::env::var("COFESTORY_TLS_CERT_PATH")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let key = std::env::var("COFESTORY_TLS_KEY_PATH")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        match (cert, key) {
            (None, None) => Ok(None),
            (Some(c), Some(k)) => Ok(Some(Self {
                cert_path: PathBuf::from(c),
                key_path: PathBuf::from(k),
            })),
            _ => Err(
                "Both COFESTORY_TLS_CERT_PATH and COFESTORY_TLS_KEY_PATH must be set together to enable native HTTPS."
                    .to_string(),
            ),
        }
    }
}

/// Validates and normalizes `COFESTORY_PUBLIC_URL` as an `https://` origin with a non-empty host.
pub fn parse_public_https_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    let Some(rest) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("HTTPS://"))
    else {
        return Err(format!(
            "COFESTORY_PUBLIC_URL must use https:// (got '{raw}')."
        ));
    };
    let host_part = rest.split('/').next().unwrap_or("").trim();
    if host_part.is_empty() || host_part.contains(char::is_whitespace) {
        return Err(format!(
            "COFESTORY_PUBLIC_URL must include a valid host (got '{raw}')."
        ));
    }
    Ok(format!("https://{rest}"))
}

/// Loads a PEM certificate chain and private key into a `tokio_rustls::TlsAcceptor` supporting HTTP/2 and HTTP/1.1.
pub fn load_tls_acceptor(cert_path: &Path, key_path: &Path) -> anyhow::Result<TlsAcceptor> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());

    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(cert_path)
        .with_context(|| {
            format!(
                "failed to open TLS certificate file {}",
                cert_path.display()
            )
        })?
        .collect::<Result<Vec<_>, _>>()
        .with_context(|| {
            format!(
                "failed to parse TLS certificate PEM {}",
                cert_path.display()
            )
        })?;
    if certs.is_empty() {
        anyhow::bail!(
            "no TLS certificates found in PEM file {}",
            cert_path.display()
        );
    }

    let key = PrivateKeyDer::from_pem_file(key_path)
        .with_context(|| format!("failed to load TLS private key PEM {}", key_path.display()))?;

    let mut config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .context("failed to configure rustls TLS protocol versions")?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .context("failed to build rustls ServerConfig from certificate and private key")?;
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];

    Ok(TlsAcceptor::from(Arc::new(config)))
}

/// Serves an Axum [`Router`] over native TLS (HTTP/2 and HTTP/1.1) with graceful shutdown.
pub async fn serve_tls<F>(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    app: Router,
    shutdown: F,
) -> anyhow::Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            () = &mut shutdown => {
                tracing::info!("TLS server shutdown signal received");
                break;
            }
            accept_res = listener.accept() => {
                let (tcp_stream, remote_addr) = match accept_res {
                    Ok(pair) => pair,
                    Err(err) => {
                        tracing::warn!("TCP accept error: {err}");
                        continue;
                    }
                };
                let acceptor = acceptor.clone();
                let app = app.clone();
                tokio::spawn(async move {
                    let tls_stream = match acceptor.accept(tcp_stream).await {
                        Ok(s) => s,
                        Err(err) => {
                            tracing::debug!("TLS handshake failed from {remote_addr}: {err}");
                            return;
                        }
                    };
                    let service = TowerToHyperService::new(app);
                    let builder = AutoServerBuilder::new(TokioExecutor::new());
                    if let Err(err) = builder
                        .serve_connection(TokioIo::new(tls_stream), service)
                        .await
                    {
                        tracing::debug!("TLS connection error from {remote_addr}: {err}");
                    }
                });
            }
        }
    }
    Ok(())
}
