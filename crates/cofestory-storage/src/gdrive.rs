use std::collections::HashMap;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Utc};
use cofestory_core::{GoogleDriveAuthStatus, SyncResultDto, SyncSnapshot, merge_lww};
use rand::RngCore;
use reqwest::StatusCode;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;
use zeroize::Zeroizing;

use crate::error::StorageError;
use crate::repository::StorageRepository;
use crate::secrets::{
    KEY_GOOGLE_ACCESS_TOKEN, KEY_GOOGLE_CLIENT_ID, KEY_GOOGLE_CLIENT_SECRET,
    KEY_GOOGLE_REFRESH_TOKEN, KEY_GOOGLE_TOKEN_EXPIRES_AT, SecretStore, mask_client_id,
};

/// Minimal OAuth2 scope granting access exclusively to CofeStory's hidden `appDataFolder`.
pub const DRIVE_APPDATA_SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata";

/// Snapshot filename stored inside Google Drive `appDataFolder`.
pub const APPDATA_SNAPSHOT_NAME: &str = "cofestory_snapshot.json";

/// Optional environment variable names for personal Google OAuth Desktop credentials.
pub const ENV_GOOGLE_CLIENT_ID: &str = "COFESTORY_GOOGLE_CLIENT_ID";
pub const ENV_GOOGLE_CLIENT_SECRET: &str = "COFESTORY_GOOGLE_CLIENT_SECRET";

const LOOPBACK_TIMEOUT: Duration = Duration::from_secs(180);
const TOKEN_EXPIRY_SKEW_SECS: i64 = 60;

/// Overridable Google OAuth & Drive REST endpoints (official defaults in production).
#[derive(Debug, Clone)]
pub struct GoogleOAuthEndpoints {
    pub auth_url: String,
    pub token_url: String,
    pub drive_api_base: String,
    pub drive_upload_base: String,
    pub strict_google_auth_host: bool,
}

impl Default for GoogleOAuthEndpoints {
    fn default() -> Self {
        Self {
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".to_string(),
            token_url: "https://oauth2.googleapis.com/token".to_string(),
            drive_api_base: "https://www.googleapis.com/drive/v3".to_string(),
            drive_upload_base: "https://www.googleapis.com/upload/drive/v3".to_string(),
            strict_google_auth_host: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GoogleCredentials {
    pub client_id: String,
    pub client_secret: Zeroizing<String>,
    pub from_env: bool,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct DriveFileList {
    #[serde(default)]
    files: Vec<DriveFileEntry>,
}

#[derive(Debug, Deserialize)]
struct DriveFileEntry {
    id: String,
}

#[derive(Debug, Deserialize)]
struct GoogleApiErrorEnvelope {
    #[serde(default)]
    error: Option<GoogleApiErrorBody>,
}

#[derive(Debug, Deserialize)]
struct GoogleApiErrorBody {
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    errors: Vec<GoogleApiErrorReason>,
}

#[derive(Debug, Deserialize)]
struct GoogleApiErrorReason {
    #[serde(default)]
    reason: Option<String>,
}

/// Loads personal Google OAuth credentials from `SecretStore`, falling back to env vars.
pub fn load_google_credentials(secrets: &dyn SecretStore) -> Option<GoogleCredentials> {
    if let (Ok(Some(cid)), Ok(Some(csec))) = (
        secrets.get(KEY_GOOGLE_CLIENT_ID),
        secrets.get(KEY_GOOGLE_CLIENT_SECRET),
    ) && !cid.trim().is_empty()
        && !csec.trim().is_empty()
    {
        return Some(GoogleCredentials {
            client_id: cid.trim().to_string(),
            client_secret: Zeroizing::new(csec.trim().to_string()),
            from_env: false,
        });
    }

    let env_id = std::env::var(ENV_GOOGLE_CLIENT_ID).ok()?;
    let env_sec = std::env::var(ENV_GOOGLE_CLIENT_SECRET).ok()?;
    let env_id = env_id.trim();
    let env_sec = env_sec.trim();
    if env_id.is_empty() || env_sec.is_empty() {
        return None;
    }

    Some(GoogleCredentials {
        client_id: env_id.to_string(),
        client_secret: Zeroizing::new(env_sec.to_string()),
        from_env: true,
    })
}

/// Builds a sanitized UI status object with zero secrets exposed.
pub fn build_google_auth_status(secrets: &dyn SecretStore) -> GoogleDriveAuthStatus {
    let creds = load_google_credentials(secrets);
    let stored_id = secrets
        .get(KEY_GOOGLE_CLIENT_ID)
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty());
    let stored_secret = secrets
        .get(KEY_GOOGLE_CLIENT_SECRET)
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty());
    let has_refresh = secrets
        .get(KEY_GOOGLE_REFRESH_TOKEN)
        .ok()
        .flatten()
        .is_some_and(|s| !s.trim().is_empty());
    let expires_at = secrets
        .get(KEY_GOOGLE_TOKEN_EXPIRES_AT)
        .ok()
        .flatten()
        .and_then(|raw| DateTime::parse_from_rfc3339(raw.trim()).ok())
        .map(|dt| dt.with_timezone(&Utc));

    let client_id_masked = creds
        .as_ref()
        .map(|c| mask_client_id(&c.client_id))
        .or_else(|| stored_id.as_deref().map(|s| mask_client_id(s)));

    GoogleDriveAuthStatus {
        configured: creds.is_some(),
        client_id_masked,
        has_client_secret: creds.is_some() || stored_secret.is_some(),
        from_env: creds.as_ref().is_some_and(|c| c.from_env),
        connected: has_refresh,
        secret_storage_backend: secrets.backend_label().to_string(),
        token_expires_at: expires_at,
    }
}

/// Persists personal Google OAuth client credentials into the secure `SecretStore`.
pub fn save_google_credentials(
    secrets: &dyn SecretStore,
    client_id: &str,
    client_secret: &str,
) -> Result<(), StorageError> {
    let cid = client_id.trim();
    let csec = client_secret.trim();
    if cid.is_empty() || csec.is_empty() {
        return Err(StorageError::OAuthFailed(
            "Client ID와 Client Secret을 모두 입력해 주세요.".to_string(),
        ));
    }
    secrets.set(KEY_GOOGLE_CLIENT_ID, cid)?;
    secrets.set(KEY_GOOGLE_CLIENT_SECRET, csec)?;
    Ok(())
}

/// Deletes stored Google OAuth credentials and tokens from `SecretStore`.
pub fn delete_google_credentials(secrets: &dyn SecretStore) -> Result<(), StorageError> {
    disconnect_google_tokens(secrets)?;
    secrets.delete(KEY_GOOGLE_CLIENT_ID)?;
    secrets.delete(KEY_GOOGLE_CLIENT_SECRET)?;
    Ok(())
}

/// Clears stored Google OAuth access/refresh tokens while keeping client credentials.
pub fn disconnect_google_tokens(secrets: &dyn SecretStore) -> Result<(), StorageError> {
    secrets.delete(KEY_GOOGLE_ACCESS_TOKEN)?;
    secrets.delete(KEY_GOOGLE_REFRESH_TOKEN)?;
    secrets.delete(KEY_GOOGLE_TOKEN_EXPIRES_AT)?;
    Ok(())
}

/// Runs the ephemeral loopback (`127.0.0.1:0`) OAuth2 + PKCE flow requesting ONLY
/// `https://www.googleapis.com/auth/drive.appdata`.
pub async fn connect_google_drive_loopback(
    secrets: &dyn SecretStore,
    endpoints: &GoogleOAuthEndpoints,
    open_browser: impl FnOnce(&str) -> Result<(), String>,
) -> Result<GoogleDriveAuthStatus, StorageError> {
    let creds = load_google_credentials(secrets).ok_or(StorageError::OAuthNotConfigured)?;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/oauth2/callback");

    let state = random_url_safe(32);
    let code_verifier = Zeroizing::new(random_url_safe(64));
    let code_challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(code_verifier.as_bytes()));

    let mut auth_url = Url::parse(&endpoints.auth_url)
        .map_err(|e| StorageError::OAuthFailed(format!("잘못된 인증 URL: {e}")))?;
    auth_url
        .query_pairs_mut()
        .append_pair("client_id", &creds.client_id)
        .append_pair("redirect_uri", &redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", DRIVE_APPDATA_SCOPE)
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent")
        .append_pair("state", &state)
        .append_pair("code_challenge", &code_challenge)
        .append_pair("code_challenge_method", "S256");

    let auth_url_str = auth_url.to_string();
    if endpoints.strict_google_auth_host
        && !auth_url_str.starts_with("https://accounts.google.com/")
    {
        return Err(StorageError::OAuthFailed(
            "허용되지 않은 Google 인증 호스트입니다.".to_string(),
        ));
    }

    open_browser(&auth_url_str)
        .map_err(|e| StorageError::OAuthFailed(format!("브라우저를 열지 못했습니다: {e}")))?;

    let code = await_loopback_code(listener, &state).await?;
    exchange_authorization_code(
        secrets,
        endpoints,
        &creds,
        &code,
        &code_verifier,
        &redirect_uri,
    )
    .await?;

    Ok(build_google_auth_status(secrets))
}

async fn await_loopback_code(
    listener: TcpListener,
    expected_state: &str,
) -> Result<Zeroizing<String>, StorageError> {
    let deadline = tokio::time::Instant::now() + LOOPBACK_TIMEOUT;

    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return Err(StorageError::OAuthFailed(
                "인증 대기 시간이 초과되었습니다 (3분). 다시 시도해 주세요.".to_string(),
            ));
        }

        let accept_res = tokio::time::timeout(remaining, listener.accept()).await;
        let (mut stream, _) = match accept_res {
            Ok(Ok(pair)) => pair,
            Ok(Err(err)) => return Err(StorageError::Io(err)),
            Err(_) => {
                return Err(StorageError::OAuthFailed(
                    "인증 대기 시간이 초과되었습니다 (3분). 다시 시도해 주세요.".to_string(),
                ));
            }
        };

        let mut buf = vec![0u8; 8192];
        let n = stream.read(&mut buf).await.unwrap_or(0);
        if n == 0 {
            continue;
        }
        let req_text = String::from_utf8_lossy(&buf[..n]);
        let Some(first_line) = req_text.lines().next() else {
            continue;
        };
        let mut parts = first_line.split_whitespace();
        let _method = parts.next();
        let Some(raw_target) = parts.next() else {
            continue;
        };

        if raw_target.starts_with("/favicon.ico") {
            let _ = stream
                .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                .await;
            continue;
        }

        let parsed = match Url::parse(&format!("http://127.0.0.1{raw_target}")) {
            Ok(u) => u,
            Err(_) => {
                send_html_response(
                    &mut stream,
                    400,
                    "잘못된 요청",
                    "인증 요청 형식이 올바르지 않습니다.",
                )
                .await;
                return Err(StorageError::OAuthFailed(
                    "잘못된 OAuth 콜백 요청".to_string(),
                ));
            }
        };

        if parsed.path() != "/oauth2/callback" {
            let _ = stream
                .write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n")
                .await;
            continue;
        }

        let params: HashMap<String, String> = parsed.query_pairs().into_owned().collect();
        if let Some(err_code) = params.get("error") {
            send_html_response(
                &mut stream,
                400,
                "연결 취소됨",
                "Google Drive 연결이 취소되었거나 거부되었습니다. 앱으로 돌아가 주세요.",
            )
            .await;
            return Err(StorageError::OAuthFailed(format!(
                "Google 인증 거부: {err_code}"
            )));
        }

        match params.get("state").map(String::as_str) {
            Some(s) if s == expected_state => {}
            _ => {
                send_html_response(
                    &mut stream,
                    400,
                    "보안 검증 실패",
                    "OAuth state 검증에 실패했습니다. 앱에서 다시 시도해 주세요.",
                )
                .await;
                return Err(StorageError::OAuthFailed(
                    "OAuth state 불일치 (CSRF 보호)".to_string(),
                ));
            }
        }

        let Some(code) = params.get("code").filter(|c| !c.is_empty()) else {
            send_html_response(
                &mut stream,
                400,
                "인증 코드 누락",
                "인증 코드를 받지 못했습니다. 앱에서 다시 시도해 주세요.",
            )
            .await;
            return Err(StorageError::OAuthFailed(
                "인증 코드가 비어 있습니다.".to_string(),
            ));
        };

        send_html_response(
            &mut stream,
            200,
            "Google Drive 연결 완료",
            "CofeStory와 Google Drive(drive.appdata) 연결이 완료되었습니다. 이 브라우저 창을 닫고 앱으로 돌아가 주세요.",
        )
        .await;
        return Ok(Zeroizing::new(code.to_string()));
    }
}

async fn send_html_response(
    stream: &mut tokio::net::TcpStream,
    status: u16,
    title: &str,
    message: &str,
) {
    let reason = if status == 200 { "OK" } else { "Bad Request" };
    let body = format!(
        "<!doctype html><html lang=\"ko\"><head><meta charset=\"utf-8\"><title>{title}</title>\
         <style>body{{font-family:system-ui,sans-serif;display:grid;place-items:center;min-height:100vh;\
         margin:0;background:#f6f1ea;color:#261912}}.card{{max-width:460px;padding:2rem;border-radius:16px;\
         background:#fffdf9;border:1px solid #c8b8a4;text-align:center}}h1{{margin:0 0 .75rem;font-size:1.35rem}}\
         p{{margin:0;line-height:1.6;color:#5c493d}}</style></head>\
         <body><main class=\"card\"><h1>{title}</h1><p>{message}</p></main></body></html>"
    );
    let resp = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes()).await;
    let _ = stream.flush().await;
}

async fn exchange_authorization_code(
    secrets: &dyn SecretStore,
    endpoints: &GoogleOAuthEndpoints,
    creds: &GoogleCredentials,
    code: &str,
    code_verifier: &str,
    redirect_uri: &str,
) -> Result<Zeroizing<String>, StorageError> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| StorageError::Http(e.to_string()))?;

    let resp = client
        .post(&endpoints.token_url)
        .form(&[
            ("code", code),
            ("client_id", creds.client_id.as_str()),
            ("client_secret", creds.client_secret.as_str()),
            ("redirect_uri", redirect_uri),
            ("grant_type", "authorization_code"),
            ("code_verifier", code_verifier),
        ])
        .send()
        .await
        .map_err(|e| StorageError::Http(format!("토큰 교환 요청 실패: {e}")))?;

    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        check_quota_error(status, &body)?;
        return Err(StorageError::OAuthFailed(format!(
            "토큰 교환 실패 (HTTP {}): {}",
            status.as_u16(),
            extract_google_error_message(&body)
        )));
    }

    let token_res: TokenResponse = serde_json::from_str(&body)
        .map_err(|e| StorageError::OAuthFailed(format!("토큰 응답 파싱 실패: {e}")))?;

    persist_tokens(secrets, &token_res)?;
    Ok(Zeroizing::new(token_res.access_token))
}

/// Returns a valid Google access token, silently refreshing via `refresh_token` if needed.
pub async fn ensure_valid_access_token(
    secrets: &dyn SecretStore,
    endpoints: &GoogleOAuthEndpoints,
    force_refresh: bool,
) -> Result<Zeroizing<String>, StorageError> {
    if !force_refresh
        && let (Ok(Some(token)), Ok(Some(exp_raw))) = (
            secrets.get(KEY_GOOGLE_ACCESS_TOKEN),
            secrets.get(KEY_GOOGLE_TOKEN_EXPIRES_AT),
        )
        && !token.trim().is_empty()
        && let Ok(exp_dt) = DateTime::parse_from_rfc3339(exp_raw.trim())
        && exp_dt.with_timezone(&Utc)
            > Utc::now() + chrono::Duration::seconds(TOKEN_EXPIRY_SKEW_SECS)
    {
        return Ok(token);
    }

    refresh_access_token(secrets, endpoints).await
}

async fn refresh_access_token(
    secrets: &dyn SecretStore,
    endpoints: &GoogleOAuthEndpoints,
) -> Result<Zeroizing<String>, StorageError> {
    let creds = load_google_credentials(secrets).ok_or(StorageError::OAuthNotConfigured)?;
    let refresh_token = secrets
        .get(KEY_GOOGLE_REFRESH_TOKEN)?
        .filter(|s| !s.trim().is_empty())
        .ok_or(StorageError::OAuthNotConnected)?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| StorageError::Http(e.to_string()))?;

    let resp = client
        .post(&endpoints.token_url)
        .form(&[
            ("client_id", creds.client_id.as_str()),
            ("client_secret", creds.client_secret.as_str()),
            ("refresh_token", refresh_token.as_str()),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .map_err(|e| StorageError::Http(format!("토큰 갱신 요청 실패: {e}")))?;

    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        check_quota_error(status, &body)?;
        return Err(StorageError::OAuthFailed(format!(
            "토큰 갱신 실패 (HTTP {}): {}",
            status.as_u16(),
            extract_google_error_message(&body)
        )));
    }

    let token_res: TokenResponse = serde_json::from_str(&body)
        .map_err(|e| StorageError::OAuthFailed(format!("토큰 갱신 응답 파싱 실패: {e}")))?;

    persist_tokens(secrets, &token_res)?;
    Ok(Zeroizing::new(token_res.access_token))
}

fn persist_tokens(
    secrets: &dyn SecretStore,
    token_res: &TokenResponse,
) -> Result<(), StorageError> {
    secrets.set(KEY_GOOGLE_ACCESS_TOKEN, &token_res.access_token)?;
    if let Some(ref rt) = token_res.refresh_token
        && !rt.trim().is_empty()
    {
        secrets.set(KEY_GOOGLE_REFRESH_TOKEN, rt.trim())?;
    }
    let expires_in = token_res.expires_in.unwrap_or(3600).max(60);
    let expires_at = Utc::now() + chrono::Duration::seconds(expires_in);
    secrets.set(KEY_GOOGLE_TOKEN_EXPIRES_AT, &expires_at.to_rfc3339())?;
    Ok(())
}

/// Runs a full bidirectional LWW sync exclusively inside Google Drive `appDataFolder`.
/// Retries once on HTTP 401 after forcing a silent token refresh.
pub async fn sync_google_drive_appdata(
    repo: &dyn StorageRepository,
    secrets: &dyn SecretStore,
    endpoints: &GoogleOAuthEndpoints,
) -> Result<SyncResultDto, StorageError> {
    match sync_google_drive_appdata_once(repo, secrets, endpoints, false).await {
        Err(StorageError::Http(msg)) if msg.contains("HTTP 401") => {
            sync_google_drive_appdata_once(repo, secrets, endpoints, true).await
        }
        other => other,
    }
}

async fn sync_google_drive_appdata_once(
    repo: &dyn StorageRepository,
    secrets: &dyn SecretStore,
    endpoints: &GoogleOAuthEndpoints,
    force_refresh: bool,
) -> Result<SyncResultDto, StorageError> {
    let token = ensure_valid_access_token(secrets, endpoints, force_refresh).await?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| StorageError::Http(e.to_string()))?;

    let now = Utc::now();
    let existing_id = find_appdata_snapshot_id(&client, endpoints, &token).await?;

    let remote_snapshot = match existing_id.as_deref() {
        Some(file_id) => download_appdata_snapshot(&client, endpoints, &token, file_id).await?,
        None => SyncSnapshot::empty(now),
    };

    let local_snapshot = repo.export_snapshot().await?;
    let (mut merged, report) = merge_lww(&local_snapshot, &remote_snapshot);
    merged.exported_at = now;

    repo.apply_snapshot(&merged).await?;

    let serialized = serde_json::to_vec_pretty(&merged)?;
    upload_appdata_snapshot(
        &client,
        endpoints,
        &token,
        existing_id.as_deref(),
        serialized,
    )
    .await?;

    Ok(SyncResultDto {
        synced_at: now,
        remote_path: format!("appDataFolder/{APPDATA_SNAPSHOT_NAME}"),
        report,
    })
}

async fn find_appdata_snapshot_id(
    client: &reqwest::Client,
    endpoints: &GoogleOAuthEndpoints,
    token: &str,
) -> Result<Option<String>, StorageError> {
    let url = format!("{}/files", endpoints.drive_api_base.trim_end_matches('/'));
    let q = format!("name='{APPDATA_SNAPSHOT_NAME}' and trashed=false");
    let resp = client
        .get(&url)
        .bearer_auth(token)
        .query(&[
            ("spaces", "appDataFolder"),
            ("q", q.as_str()),
            ("fields", "files(id,name)"),
            ("pageSize", "1"),
        ])
        .send()
        .await
        .map_err(|e| StorageError::Http(format!("Drive 파일 조회 실패: {e}")))?;

    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        check_quota_error(status, &body)?;
        return Err(StorageError::Http(format!(
            "Drive 파일 조회 실패 (HTTP {}): {}",
            status.as_u16(),
            extract_google_error_message(&body)
        )));
    }

    let list: DriveFileList = serde_json::from_str(&body)
        .map_err(|e| StorageError::Http(format!("Drive 파일 목록 파싱 실패: {e}")))?;
    Ok(list.files.into_iter().next().map(|f| f.id))
}

async fn download_appdata_snapshot(
    client: &reqwest::Client,
    endpoints: &GoogleOAuthEndpoints,
    token: &str,
    file_id: &str,
) -> Result<SyncSnapshot, StorageError> {
    let url = format!(
        "{}/files/{file_id}",
        endpoints.drive_api_base.trim_end_matches('/')
    );
    let resp = client
        .get(&url)
        .bearer_auth(token)
        .query(&[("alt", "media")])
        .send()
        .await
        .map_err(|e| StorageError::Http(format!("Drive 파일 다운로드 실패: {e}")))?;

    let status = resp.status();
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| StorageError::Http(format!("Drive 응답 읽기 실패: {e}")))?;
    if !status.is_success() {
        let text = String::from_utf8_lossy(&bytes);
        check_quota_error(status, &text)?;
        return Err(StorageError::Http(format!(
            "Drive 파일 다운로드 실패 (HTTP {}): {}",
            status.as_u16(),
            extract_google_error_message(&text)
        )));
    }

    serde_json::from_slice::<SyncSnapshot>(&bytes).map_err(StorageError::from)
}

async fn upload_appdata_snapshot(
    client: &reqwest::Client,
    endpoints: &GoogleOAuthEndpoints,
    token: &str,
    existing_id: Option<&str>,
    data: Vec<u8>,
) -> Result<(), StorageError> {
    let resp = match existing_id {
        Some(file_id) => {
            let url = format!(
                "{}/files/{file_id}",
                endpoints.drive_upload_base.trim_end_matches('/')
            );
            client
                .patch(&url)
                .bearer_auth(token)
                .query(&[("uploadType", "media")])
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(data)
                .send()
                .await
                .map_err(|e| StorageError::Http(format!("Drive 파일 업데이트 실패: {e}")))?
        }
        None => {
            let boundary = format!("cofestory_{}", random_url_safe(16));
            let metadata = serde_json::json!({
                "name": APPDATA_SNAPSHOT_NAME,
                "parents": ["appDataFolder"],
            });
            let mut body = Vec::new();
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{}\r\n\
                     --{boundary}\r\nContent-Type: application/json\r\n\r\n",
                    metadata
                )
                .as_bytes(),
            );
            body.extend_from_slice(&data);
            body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

            let url = format!(
                "{}/files",
                endpoints.drive_upload_base.trim_end_matches('/')
            );
            client
                .post(&url)
                .bearer_auth(token)
                .query(&[("uploadType", "multipart")])
                .header(
                    reqwest::header::CONTENT_TYPE,
                    format!("multipart/related; boundary={boundary}"),
                )
                .body(body)
                .send()
                .await
                .map_err(|e| StorageError::Http(format!("Drive 파일 생성 실패: {e}")))?
        }
    };

    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        check_quota_error(status, &body)?;
        return Err(StorageError::Http(format!(
            "Drive 파일 업로드 실패 (HTTP {}): {}",
            status.as_u16(),
            extract_google_error_message(&body)
        )));
    }
    Ok(())
}

/// Classifies HTTP 429 and quota-related HTTP 403 responses into [`StorageError::QuotaExceeded`].
pub fn check_quota_error(status: StatusCode, body: &str) -> Result<(), StorageError> {
    let code = status.as_u16();
    if code == 429 {
        return Err(StorageError::QuotaExceeded {
            status: 429,
            message: extract_google_error_message(body),
        });
    }
    if code == 403 && is_quota_403_body(body) {
        return Err(StorageError::QuotaExceeded {
            status: 403,
            message: extract_google_error_message(body),
        });
    }
    Ok(())
}

fn is_quota_403_body(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    if [
        "quotaexceeded",
        "quota exceeded",
        "dailylimitexceeded",
        "daily limit exceeded",
        "ratelimitexceeded",
        "rate limit exceeded",
        "userratelimitexceeded",
        "user rate limit exceeded",
        "storagequotaexceeded",
        "sharingratelimitexceeded",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
    {
        return true;
    }

    if let Ok(env) = serde_json::from_str::<GoogleApiErrorEnvelope>(body)
        && let Some(err) = env.error
    {
        for item in err.errors {
            if let Some(reason) = item.reason {
                let r = reason.to_ascii_lowercase();
                if r.contains("quota") || r.contains("limitexceeded") || r.contains("ratelimit") {
                    return true;
                }
            }
        }
    }
    false
}

fn extract_google_error_message(body: &str) -> String {
    if let Ok(env) = serde_json::from_str::<GoogleApiErrorEnvelope>(body)
        && let Some(err) = env.error
        && let Some(msg) = err.message
        && !msg.trim().is_empty()
    {
        return msg.trim().to_string();
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        "할당량 또는 요청 한도 초과".to_string()
    } else {
        trimmed.chars().take(240).collect()
    }
}

fn random_url_safe(byte_len: usize) -> String {
    let mut bytes = vec![0u8; byte_len];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(&bytes)
}
