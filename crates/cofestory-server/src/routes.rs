use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse, Response};
use cofestory_core::{
    AiChatRequest, AiChatResponse, AiConfigDto, AiModelsRequest, AiModelsResponse, AiProvider,
    AiRuntimeInfoDto, AiTokenGenerateResponse, Bean, CloudBackendConfig, CreateBeanRequest,
    CreateCuppingNoteRequest, CreateEquipmentRequest, CreateRecipeRequest, CreateRoasteryRequest,
    CuppingNote, DbImportRequest, DbImportResultDto, EquipmentItem, EquipmentKind,
    GoogleDriveAuthStatus, HealthStatus, LocalLlmProbeRequest, LocalLlmProbeResponse, NoteFilter,
    QuotaOverrideRequest, Recipe, RoastLevel, Roastery, SaveGoogleCredentialsRequest,
    SyncOverviewDto, SyncResultDto, SyncSnapshot, UpdateAiConfigRequest, UpdateBeanRequest,
    UpdateCuppingNoteRequest, UpdateEquipmentRequest, UpdateRecipeRequest, UpdateRoasteryRequest,
    UpdateSyncSettingsRequest, UserPreferences, parse_archive_number_query,
};
use cofestory_storage::{
    AiService, SqliteRepository, StorageRepository, SyncManager, build_openapi_spec,
    handle_mcp_request,
};
use futures_util::stream::{self, Stream};
use rust_embed::RustEmbed;
use serde::Deserialize;
use tokio::sync::broadcast;
use tokio::time::{Interval, MissedTickBehavior};
use uuid::Uuid;

use crate::ServerMode;
use crate::error::ApiError;

#[derive(Clone)]
pub struct AppState {
    pub repo: Arc<SqliteRepository>,
    pub sync: Arc<SyncManager>,
    pub ai: Arc<AiService>,
    pub server_mode: ServerMode,
    pub api_token_env: Option<String>,
    pub tls_enabled: bool,
    pub public_url: Option<String>,
    pub allow_insecure_remote_mcp: bool,
    pub db_path_display: String,
    pub listen_port: u16,
    /// Broadcasts the latest DB revision to `/api/events` subscribers.
    pub revision_tx: broadcast::Sender<u64>,
}

/// How often each `/api/events` stream checks for writes made outside this process.
const REVISION_POLL_INTERVAL: Duration = Duration::from_millis(1500);

/// Publishes the current DB revision to live `/api/events` subscribers after a mutation.
async fn notify_revision(state: &AppState) {
    match state.repo.get_db_revision().await {
        // `send` only fails when nobody is subscribed.
        Ok(rev) => {
            let _ = state.revision_tx.send(rev);
        }
        Err(err) => tracing::warn!("failed to read DB revision: {err}"),
    }
}

pub async fn get_db_revision(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let rev = state.repo.get_db_revision().await?;
    Ok(Json(serde_json::json!({ "revision": rev })))
}

struct RevisionFeed {
    repo: Arc<SqliteRepository>,
    rx: broadcast::Receiver<u64>,
    poll: Interval,
    last_sent: Option<u64>,
}

impl RevisionFeed {
    /// Waits for a revision newer than the last one sent. Returns `None` once the server is gone.
    async fn next(&mut self) -> Option<u64> {
        loop {
            // The first poll tick completes immediately and yields the initial revision.
            let rev = tokio::select! {
                received = self.rx.recv() => match received {
                    Ok(rev) => rev,
                    // The next poll picks up whatever was skipped.
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => return None,
                },
                _ = self.poll.tick() => match self.repo.get_db_revision().await {
                    Ok(rev) => rev,
                    Err(err) => {
                        tracing::warn!("failed to poll DB revision: {err}");
                        continue;
                    }
                },
            };
            if self.last_sent.is_none_or(|last| rev > last) {
                self.last_sent = Some(rev);
                return Some(rev);
            }
        }
    }
}

/// Server-Sent Events stream emitting a `revision` event now and whenever the database changes,
/// including writes from other processes such as the `--mcp` stdio server.
pub async fn db_events_sse(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let mut poll = tokio::time::interval(REVISION_POLL_INTERVAL);
    poll.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let feed = RevisionFeed {
        rx: state.revision_tx.subscribe(),
        repo: state.repo,
        poll,
        last_sent: None,
    };
    let events = stream::unfold(feed, |mut feed| async move {
        let rev = feed.next().await?;
        let event = Event::default().event("revision").data(rev.to_string());
        Some((Ok(event), feed))
    });
    Sse::new(events).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("ping"),
    )
}

#[derive(RustEmbed)]
#[folder = "../cofestory-ui/dist"]
struct UiAssets;

#[derive(Debug, Deserialize)]
pub struct NotesQueryParams {
    pub recipe_id: Option<String>,
    pub roast_level: Option<String>,
    pub q: Option<String>,
    pub bean_q: Option<String>,
    pub roastery_q: Option<String>,
    pub tasting_q: Option<String>,
    pub consumed_from: Option<String>,
    pub consumed_to: Option<String>,
    pub created_from: Option<String>,
    pub created_to: Option<String>,
    pub sort_by: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EquipmentQueryParams {
    pub kind: Option<String>,
}

pub async fn health(State(state): State<AppState>) -> Json<HealthStatus> {
    Json(HealthStatus {
        status: "ok".to_string(),
        service: "cofestory-server".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        mode: state.server_mode.as_str().to_string(),
    })
}

pub async fn list_recipes(State(state): State<AppState>) -> Result<Json<Vec<Recipe>>, ApiError> {
    Ok(Json(state.repo.list_recipes().await?))
}

pub async fn get_recipe(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Recipe>, ApiError> {
    Ok(Json(state.repo.get_recipe(id).await?))
}

pub async fn create_recipe(
    State(state): State<AppState>,
    Json(req): Json<CreateRecipeRequest>,
) -> Result<(StatusCode, Json<Recipe>), ApiError> {
    let created = state.repo.create_recipe(req).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_recipe(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRecipeRequest>,
) -> Result<Json<Recipe>, ApiError> {
    let updated = state.repo.update_recipe(id, req).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok(Json(updated))
}

pub async fn delete_recipe(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.repo.delete_recipe(id).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_notes(
    State(state): State<AppState>,
    Query(params): Query<NotesQueryParams>,
) -> Result<Json<Vec<CuppingNote>>, ApiError> {
    let recipe_id = params
        .recipe_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| Uuid::parse_str(s).map_err(|_| ApiError::bad_request("Invalid recipe_id UUID.")))
        .transpose()?;

    let roast_level = params
        .roast_level
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<RoastLevel>())
        .transpose()?;

    let sort_by = params
        .sort_by
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<cofestory_core::NoteSortBy>())
        .transpose()?
        .unwrap_or_default();

    let filter = NoteFilter {
        recipe_id,
        roast_level,
        q: params.q,
        bean_q: params.bean_q,
        roastery_q: params.roastery_q,
        tasting_q: params.tasting_q,
        consumed_from: params.consumed_from,
        consumed_to: params.consumed_to,
        created_from: params.created_from,
        created_to: params.created_to,
        sort_by,
    };

    Ok(Json(state.repo.list_notes(&filter).await?))
}

pub async fn get_note(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<CuppingNote>, ApiError> {
    Ok(Json(state.repo.get_note(id).await?))
}

pub async fn create_note(
    State(state): State<AppState>,
    Json(req): Json<CreateCuppingNoteRequest>,
) -> Result<(StatusCode, Json<CuppingNote>), ApiError> {
    let created = state.repo.create_note(req).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_note(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateCuppingNoteRequest>,
) -> Result<Json<CuppingNote>, ApiError> {
    let updated = state.repo.update_note(id, req).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok(Json(updated))
}

pub async fn delete_note(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.repo.delete_note(id).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_equipment(
    State(state): State<AppState>,
    Query(params): Query<EquipmentQueryParams>,
) -> Result<Json<Vec<EquipmentItem>>, ApiError> {
    let kind = params
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<EquipmentKind>())
        .transpose()?;
    Ok(Json(state.repo.list_equipment(kind).await?))
}

pub async fn create_equipment(
    State(state): State<AppState>,
    Json(req): Json<CreateEquipmentRequest>,
) -> Result<(StatusCode, Json<EquipmentItem>), ApiError> {
    let created = state.repo.create_equipment(req).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_equipment(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateEquipmentRequest>,
) -> Result<Json<EquipmentItem>, ApiError> {
    let updated = state.repo.update_equipment(id, req).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok(Json(updated))
}

pub async fn delete_equipment(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.repo.delete_equipment(id).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_beans(State(state): State<AppState>) -> Result<Json<Vec<Bean>>, ApiError> {
    Ok(Json(state.repo.list_beans().await?))
}

pub async fn create_bean(
    State(state): State<AppState>,
    Json(req): Json<CreateBeanRequest>,
) -> Result<(StatusCode, Json<Bean>), ApiError> {
    let created = state.repo.create_bean(req).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_bean(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateBeanRequest>,
) -> Result<Json<Bean>, ApiError> {
    let updated = state.repo.update_bean(id, req).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok(Json(updated))
}

pub async fn delete_bean(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.repo.delete_bean(id).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_roasteries(
    State(state): State<AppState>,
) -> Result<Json<Vec<Roastery>>, ApiError> {
    Ok(Json(state.repo.list_roasteries().await?))
}

pub async fn create_roastery(
    State(state): State<AppState>,
    Json(req): Json<CreateRoasteryRequest>,
) -> Result<(StatusCode, Json<Roastery>), ApiError> {
    let created = state.repo.create_roastery(req).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_roastery(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRoasteryRequest>,
) -> Result<Json<Roastery>, ApiError> {
    let updated = state.repo.update_roastery(id, req).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok(Json(updated))
}

pub async fn delete_roastery(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.repo.delete_roastery(id).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn export_sync(State(state): State<AppState>) -> Result<Json<SyncSnapshot>, ApiError> {
    Ok(Json(state.repo.export_snapshot().await?))
}

pub async fn export_database(
    State(state): State<AppState>,
) -> Result<Json<SyncSnapshot>, ApiError> {
    Ok(Json(state.repo.export_snapshot().await?))
}

pub async fn import_database(
    State(state): State<AppState>,
    Json(req): Json<DbImportRequest>,
) -> Result<Json<DbImportResultDto>, ApiError> {
    let result = state.repo.import_database(&req).await?;
    state.sync.trigger_on_save_if_enabled();
    notify_revision(&state).await;
    Ok(Json(result))
}

pub async fn run_sync(
    State(state): State<AppState>,
    Json(config): Json<CloudBackendConfig>,
) -> Result<Json<SyncResultDto>, ApiError> {
    let result = state.sync.sync_with_config(&config).await?;
    notify_revision(&state).await;
    Ok(Json(result))
}

pub async fn run_configured_sync(
    State(state): State<AppState>,
) -> Result<Json<SyncResultDto>, ApiError> {
    let result = state.sync.sync_configured().await?;
    notify_revision(&state).await;
    Ok(Json(result))
}

pub async fn get_sync_overview(
    State(state): State<AppState>,
) -> Result<Json<SyncOverviewDto>, ApiError> {
    Ok(Json(state.sync.overview().await?))
}

pub async fn update_sync_settings(
    State(state): State<AppState>,
    Json(req): Json<UpdateSyncSettingsRequest>,
) -> Result<Json<SyncOverviewDto>, ApiError> {
    Ok(Json(state.sync.update_settings(req).await?))
}

pub async fn save_google_credentials(
    State(state): State<AppState>,
    Json(req): Json<SaveGoogleCredentialsRequest>,
) -> Result<Json<GoogleDriveAuthStatus>, ApiError> {
    Ok(Json(state.sync.save_google_credentials(req).await?))
}

pub async fn delete_google_credentials(
    State(state): State<AppState>,
) -> Result<Json<GoogleDriveAuthStatus>, ApiError> {
    Ok(Json(state.sync.delete_google_credentials().await?))
}

pub async fn connect_google_drive(
    State(state): State<AppState>,
) -> Result<Json<SyncOverviewDto>, ApiError> {
    Ok(Json(
        state
            .sync
            .connect_google_drive(|url| open::that_detached(url).map_err(|e| e.to_string()))
            .await?,
    ))
}

pub async fn disconnect_google_drive(
    State(state): State<AppState>,
) -> Result<Json<SyncOverviewDto>, ApiError> {
    Ok(Json(state.sync.disconnect_google_drive().await?))
}

pub async fn approve_quota_override(
    State(state): State<AppState>,
    Json(req): Json<QuotaOverrideRequest>,
) -> Result<Json<SyncOverviewDto>, ApiError> {
    Ok(Json(state.sync.approve_quota_override(req).await?))
}

pub async fn get_user_preferences(
    State(state): State<AppState>,
) -> Result<Json<UserPreferences>, ApiError> {
    Ok(Json(state.repo.load_user_preferences().await?))
}

pub async fn save_user_preferences(
    State(state): State<AppState>,
    Json(prefs): Json<UserPreferences>,
) -> Result<Json<UserPreferences>, ApiError> {
    let saved = state.repo.save_user_preferences(&prefs).await?;
    notify_revision(&state).await;
    Ok(Json(saved))
}

#[derive(Debug, Deserialize)]
pub struct AiKeyQuery {
    pub provider: String,
}

fn build_server_runtime_info(state: &AppState, headers: &HeaderMap) -> AiRuntimeInfoDto {
    let executable_path = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "cofestory-server".to_string());
    let scheme = if is_https_request(headers, state.tls_enabled) {
        "https"
    } else {
        "http"
    };
    let local_mcp_url = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|host| format!("{scheme}://{host}/mcp"))
        .unwrap_or_else(|| format!("{scheme}://127.0.0.1:{}/mcp", state.listen_port));
    let remote_token_from_env = state
        .api_token_env
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());
    let has_remote_api_token = remote_token_from_env || state.ai.has_stored_remote_api_token();
    AiRuntimeInfoDto {
        executable_path,
        db_path: state.db_path_display.clone(),
        is_desktop_app: false,
        local_mcp_running: true,
        local_mcp_url: Some(local_mcp_url),
        local_mcp_error: None,
        has_remote_api_token,
        remote_token_from_env,
        tls_enabled: state.tls_enabled,
        public_url_from_env: state.public_url.clone(),
    }
}

pub async fn get_ai_config(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AiConfigDto>, ApiError> {
    let rt = build_server_runtime_info(&state, &headers);
    Ok(Json(state.ai.get_config(rt).await?))
}

pub async fn update_ai_config(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpdateAiConfigRequest>,
) -> Result<Json<AiConfigDto>, ApiError> {
    let rt = build_server_runtime_info(&state, &headers);
    Ok(Json(state.ai.update_config(req, rt).await?))
}

pub async fn delete_ai_key(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AiKeyQuery>,
) -> Result<Json<AiConfigDto>, ApiError> {
    let provider: AiProvider = query.provider.parse()?;
    let rt = build_server_runtime_info(&state, &headers);
    Ok(Json(state.ai.delete_api_key(provider, rt).await?))
}

pub async fn generate_ai_remote_token(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AiTokenGenerateResponse>, ApiError> {
    let rt = build_server_runtime_info(&state, &headers);
    Ok(Json(state.ai.generate_remote_api_token(rt).await?))
}

pub async fn delete_ai_remote_token(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AiConfigDto>, ApiError> {
    let rt = build_server_runtime_info(&state, &headers);
    Ok(Json(state.ai.delete_remote_api_token(rt).await?))
}

pub async fn probe_local_llm(
    State(state): State<AppState>,
    Json(req): Json<LocalLlmProbeRequest>,
) -> Result<Json<LocalLlmProbeResponse>, ApiError> {
    Ok(Json(state.ai.probe_local_llm(req).await?))
}

pub async fn list_ai_models(
    State(state): State<AppState>,
    Json(req): Json<AiModelsRequest>,
) -> Result<Json<AiModelsResponse>, ApiError> {
    Ok(Json(state.ai.list_models(req).await?))
}

pub async fn ai_chat(
    State(state): State<AppState>,
    Json(req): Json<AiChatRequest>,
) -> Result<Json<AiChatResponse>, ApiError> {
    let resp = state.ai.chat(req).await?;
    if resp.mutated {
        state.sync.trigger_on_save_if_enabled();
        notify_revision(&state).await;
    }
    Ok(Json(resp))
}

/// Returns `true` when the request arrived directly over TLS or via an HTTPS-terminating proxy.
pub fn is_https_request(headers: &HeaderMap, tls_enabled: bool) -> bool {
    if tls_enabled {
        return true;
    }
    if let Some(proto) = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
    {
        let first = proto.split(',').next().unwrap_or("").trim();
        if first.eq_ignore_ascii_case("https") {
            return true;
        }
    }
    if let Some(ssl) = headers.get("x-forwarded-ssl").and_then(|v| v.to_str().ok())
        && ssl.trim().eq_ignore_ascii_case("on")
    {
        return true;
    }
    if let Some(fwd) = headers.get(header::FORWARDED).and_then(|v| v.to_str().ok()) {
        for part in fwd.split([',', ';']) {
            let trimmed = part.trim();
            if let Some(val) = trimmed
                .strip_prefix("proto=")
                .or_else(|| trimmed.strip_prefix("PROTO="))
                && val.trim_matches('"').eq_ignore_ascii_case("https")
            {
                return true;
            }
        }
    }
    false
}

fn extract_host_only(raw: &str) -> &str {
    let trimmed = raw.trim();
    let host_only = if let Some(rest) = trimmed.strip_prefix('[') {
        let inside = rest.split(']').next().unwrap_or("");
        inside.split('%').next().unwrap_or("")
    } else if trimmed.matches(':').count() == 1 {
        trimmed.split(':').next().unwrap_or("")
    } else {
        trimmed
    };
    host_only.trim_end_matches('.')
}

fn is_private_or_local_ipv4(v4: std::net::Ipv4Addr) -> bool {
    let octets = v4.octets();
    v4.is_loopback()
        || v4.is_private()
        || v4.is_link_local()
        // RFC 6598 CGNAT / Tailscale (100.64.0.0/10)
        || (octets[0] == 100 && (octets[1] & 0b1100_0000) == 64)
}

/// Returns `true` when `raw_host` targets a loopback, RFC 1918 / link-local / CGNAT / ULA
/// private IP address, or an internal/mDNS hostname (single-label or local domain suffix).
pub fn is_local_or_private_host_str(raw_host: &str) -> bool {
    let host = extract_host_only(raw_host);
    if host.is_empty() {
        return false;
    }
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => is_private_or_local_ipv4(v4),
            std::net::IpAddr::V6(v6) => {
                v6.is_loopback()
                    || (v6.segments()[0] & 0xfe00) == 0xfc00
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
                    || v6.to_ipv4_mapped().is_some_and(is_private_or_local_ipv4)
            }
        };
    }
    let lower = host.to_ascii_lowercase();
    if lower.chars().any(char::is_whitespace) || lower.contains('/') {
        return false;
    }
    lower == "localhost"
        || lower.ends_with(".localhost")
        || !lower.contains('.')
        || [
            ".local",
            ".lan",
            ".home",
            ".home.arpa",
            ".internal",
            ".localdomain",
        ]
        .iter()
        .any(|suffix| lower.ends_with(suffix))
}

/// Returns `true` when `Host` is absent (in-process tests) or targets a loopback interface.
pub fn is_loopback_host(headers: &HeaderMap) -> bool {
    let Some(raw) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        return true;
    };
    matches!(
        extract_host_only(raw).to_ascii_lowercase().as_str(),
        "localhost" | "127.0.0.1" | "::1"
    )
}

/// Returns `true` when `Host` is absent (in-process tests) or targets a loopback or private/internal network host.
/// Intentionally ignores `X-Forwarded-Host` so external clients cannot spoof a private host header through a proxy.
pub fn is_local_or_private_host(headers: &HeaderMap) -> bool {
    let Some(raw) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        return true;
    };
    is_local_or_private_host_str(raw)
}

#[allow(clippy::result_large_err)]
fn verify_ai_endpoint_security(state: &AppState, headers: &HeaderMap) -> Result<bool, Response> {
    let is_https = is_https_request(headers, state.tls_enabled);
    if !state.allow_insecure_remote_mcp && !is_local_or_private_host(headers) && !is_https {
        return Err((
            StatusCode::UPGRADE_REQUIRED,
            Json(serde_json::json!({
                "jsonrpc": "2.0",
                "error": {
                    "code": -32002,
                    "message": "Public remote AI/MCP endpoints require HTTPS. Localhost and private LAN hosts are allowed over HTTP. For public access, configure TLS (COFESTORY_TLS_CERT_PATH / COFESTORY_TLS_KEY_PATH) or terminate HTTPS at a reverse proxy forwarding X-Forwarded-Proto: https."
                }
            })),
        )
            .into_response());
    }

    if let Some(expected) = state
        .ai
        .effective_remote_api_token(state.api_token_env.as_deref())
    {
        let provided = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| {
                v.strip_prefix("Bearer ")
                    .or_else(|| v.strip_prefix("bearer "))
            })
            .map(str::trim);
        if provided != Some(expected.as_str()) {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "jsonrpc": "2.0",
                    "error": { "code": -32001, "message": "Unauthorized: valid Bearer token required." }
                })),
            )
                .into_response());
        }
    }

    Ok(is_https)
}

fn attach_security_headers(resp: &mut Response, is_https: bool, session_id: Option<&str>) {
    if is_https {
        resp.headers_mut().insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }
    if let Some(sid) = session_id
        && let Ok(val) = HeaderValue::from_str(sid)
    {
        resp.headers_mut()
            .insert(header::HeaderName::from_static("mcp-session-id"), val);
    }
}

/// Streamable HTTP MCP JSON-RPC 2.0 endpoint (`POST /mcp`).
pub async fn mcp_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let is_https = match verify_ai_endpoint_security(&state, &headers) {
        Ok(h) => h,
        Err(resp) => return resp,
    };

    let session_id = headers
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let read_only = state.ai.is_read_only().await;
    let result = handle_mcp_request(&state.repo, read_only, &payload).await;
    if result.mutated {
        state.sync.trigger_on_save_if_enabled();
        notify_revision(&state).await;
    }
    let mut resp = match result.response {
        Some(body) => (StatusCode::OK, Json(body)).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    };
    attach_security_headers(&mut resp, is_https, Some(&session_id));
    resp
}

pub async fn mcp_get_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let is_https = match verify_ai_endpoint_security(&state, &headers) {
        Ok(h) => h,
        Err(resp) => return resp,
    };
    let mut resp = (
        StatusCode::METHOD_NOT_ALLOWED,
        [(header::ALLOW, "POST, DELETE")],
        Json(serde_json::json!({ "error": "Use POST /mcp for Streamable HTTP MCP requests." })),
    )
        .into_response();
    attach_security_headers(&mut resp, is_https, None);
    resp
}

pub async fn mcp_delete_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let is_https = match verify_ai_endpoint_security(&state, &headers) {
        Ok(h) => h,
        Err(resp) => return resp,
    };
    let mut resp = StatusCode::NO_CONTENT.into_response();
    attach_security_headers(&mut resp, is_https, None);
    resp
}

/// Serves an OpenAPI 3.1.0 specification compatible with ChatGPT Custom GPT Actions and REST clients.
pub async fn openapi_spec(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Json<serde_json::Value> {
    let read_only = state.ai.is_read_only().await;
    let require_auth = state
        .ai
        .effective_remote_api_token(state.api_token_env.as_deref())
        .is_some();

    if let Some(ref public_url) = state.public_url {
        return Json(build_openapi_spec(public_url, read_only, require_auth));
    }
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("localhost:3000");
    let scheme =
        if is_local_or_private_host(&headers) && !is_https_request(&headers, state.tls_enabled) {
            "http"
        } else {
            "https"
        };
    Json(build_openapi_spec(
        &format!("{scheme}://{host}"),
        read_only,
        require_auth,
    ))
}

// --- AI-Scoped REST Endpoints (`/api/ai/v1/*`, HTTPS + Bearer + read_only, NO DELETE) ---

fn read_only_response() -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({
            "error": "AI 읽기 전용 모드가 활성화되어 생성·수정 요청이 차단되었습니다."
        })),
    )
        .into_response()
}

pub async fn ai_v1_list_recipes(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    match state.repo.list_recipes().await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => ApiError::from(e).into_response(),
    }
}

pub async fn ai_v1_get_recipe(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    match state.repo.get_recipe(id).await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => ApiError::from(e).into_response(),
    }
}

pub async fn ai_v1_create_recipe(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateRecipeRequest>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    if state.ai.is_read_only().await {
        return read_only_response();
    }
    match state.repo.create_recipe(req).await {
        Ok(created) => {
            state.sync.trigger_on_save_if_enabled();
            notify_revision(&state).await;
            (StatusCode::CREATED, Json(created)).into_response()
        }
        Err(e) => ApiError::from(e).into_response(),
    }
}

pub async fn ai_v1_update_recipe(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRecipeRequest>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    if state.ai.is_read_only().await {
        return read_only_response();
    }
    match state.repo.update_recipe(id, req).await {
        Ok(updated) => {
            state.sync.trigger_on_save_if_enabled();
            notify_revision(&state).await;
            (StatusCode::OK, Json(updated)).into_response()
        }
        Err(e) => ApiError::from(e).into_response(),
    }
}

#[derive(Debug, Deserialize)]
pub struct BeansQueryParams {
    pub archive_number: Option<u64>,
}

pub async fn ai_v1_list_beans(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<BeansQueryParams>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    match state.repo.list_beans().await {
        Ok(mut v) => {
            if params.archive_number.is_some() {
                v.retain(|b| b.archive_number == params.archive_number);
            }
            (StatusCode::OK, Json(v)).into_response()
        }
        Err(e) => ApiError::from(e).into_response(),
    }
}

pub async fn ai_v1_get_bean(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    match find_bean_by_id_or_number(&state, &id).await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// Resolves a bean from a UUID or an archive number (`1` or `#1`).
async fn find_bean_by_id_or_number(state: &AppState, raw: &str) -> Result<Bean, ApiError> {
    if let Ok(id) = Uuid::parse_str(raw.trim()) {
        return Ok(state.repo.get_bean(id).await?);
    }
    let num = parse_archive_number_query(raw).ok_or_else(|| {
        ApiError::bad_request(format!(
            "Invalid bean id '{raw}': expected a UUID or an archive number (e.g. 1 or #1)."
        ))
    })?;
    state
        .repo
        .list_beans()
        .await?
        .into_iter()
        .find(|b| b.archive_number == Some(num))
        .ok_or_else(|| ApiError::not_found(format!("Bean not found for archive number #{num}.")))
}

pub async fn ai_v1_create_bean(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateBeanRequest>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    if state.ai.is_read_only().await {
        return read_only_response();
    }
    match state.repo.create_bean(req).await {
        Ok(created) => {
            state.sync.trigger_on_save_if_enabled();
            notify_revision(&state).await;
            (StatusCode::CREATED, Json(created)).into_response()
        }
        Err(e) => ApiError::from(e).into_response(),
    }
}

pub async fn ai_v1_update_bean(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateBeanRequest>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    if state.ai.is_read_only().await {
        return read_only_response();
    }
    match state.repo.update_bean(id, req).await {
        Ok(updated) => {
            state.sync.trigger_on_save_if_enabled();
            notify_revision(&state).await;
            (StatusCode::OK, Json(updated)).into_response()
        }
        Err(e) => ApiError::from(e).into_response(),
    }
}

pub async fn ai_v1_list_equipment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<EquipmentQueryParams>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    let kind = match params
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<EquipmentKind>())
        .transpose()
    {
        Ok(k) => k,
        Err(e) => return ApiError::from(e).into_response(),
    };
    match state.repo.list_equipment(kind).await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => ApiError::from(e).into_response(),
    }
}

pub async fn ai_v1_create_equipment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateEquipmentRequest>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    if state.ai.is_read_only().await {
        return read_only_response();
    }
    match state.repo.create_equipment(req).await {
        Ok(created) => {
            state.sync.trigger_on_save_if_enabled();
            notify_revision(&state).await;
            (StatusCode::CREATED, Json(created)).into_response()
        }
        Err(e) => ApiError::from(e).into_response(),
    }
}

pub async fn ai_v1_update_equipment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateEquipmentRequest>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    if state.ai.is_read_only().await {
        return read_only_response();
    }
    match state.repo.update_equipment(id, req).await {
        Ok(updated) => {
            state.sync.trigger_on_save_if_enabled();
            notify_revision(&state).await;
            (StatusCode::OK, Json(updated)).into_response()
        }
        Err(e) => ApiError::from(e).into_response(),
    }
}

pub async fn ai_v1_list_notes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<NotesQueryParams>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    let filter = NoteFilter {
        q: params.q,
        ..NoteFilter::default()
    };
    match state.repo.list_notes(&filter).await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => ApiError::from(e).into_response(),
    }
}

pub async fn ai_v1_get_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    match state.repo.get_note(id).await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => ApiError::from(e).into_response(),
    }
}

pub async fn ai_v1_create_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateCuppingNoteRequest>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    if state.ai.is_read_only().await {
        return read_only_response();
    }
    match state.repo.create_note(req).await {
        Ok(created) => {
            state.sync.trigger_on_save_if_enabled();
            notify_revision(&state).await;
            (StatusCode::CREATED, Json(created)).into_response()
        }
        Err(e) => ApiError::from(e).into_response(),
    }
}

pub async fn ai_v1_update_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateCuppingNoteRequest>,
) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    if state.ai.is_read_only().await {
        return read_only_response();
    }
    match state.repo.update_note(id, req).await {
        Ok(updated) => {
            state.sync.trigger_on_save_if_enabled();
            notify_revision(&state).await;
            (StatusCode::OK, Json(updated)).into_response()
        }
        Err(e) => ApiError::from(e).into_response(),
    }
}

pub async fn ai_v1_list_roasteries(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(resp) = verify_ai_endpoint_security(&state, &headers) {
        return resp;
    }
    match state.repo.list_roasteries().await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => ApiError::from(e).into_response(),
    }
}

/// Fallback handler used when `COFESTORY_SERVER_MODE=api` (Web UI disabled).
pub async fn api_only_fallback() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({
            "error": "Web UI is disabled in API-only mode (COFESTORY_SERVER_MODE=api). Connect using the CofeStory app or set COFESTORY_SERVER_MODE=web.",
            "mode": "api"
        })),
    )
        .into_response()
}

/// Serves embedded Trunk WASM UI static assets, falling back to `index.html` for SPA routes.
pub async fn static_handler(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let lookup = if path.is_empty() { "index.html" } else { path };

    if let Some(asset) = UiAssets::get(lookup) {
        return asset_response(lookup, asset.data.into_owned());
    }

    if let Some(index) = UiAssets::get("index.html") {
        return asset_response("index.html", index.data.into_owned());
    }

    (
        StatusCode::OK,
        Html(
            "<!doctype html><html lang=\"ko\"><head><meta charset=\"utf-8\"><title>CofeStory</title></head>\
             <body><h1>CofeStory Server</h1><p>UI assets have not been built yet. Run <code>trunk build --release</code> in <code>crates/cofestory-ui</code>.</p></body></html>",
        ),
    )
        .into_response()
}

fn asset_response(path: &str, bytes: Vec<u8>) -> Response {
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let mut response = (StatusCode::OK, bytes).into_response();
    if let Ok(value) = HeaderValue::from_str(mime.as_ref()) {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    response
}
