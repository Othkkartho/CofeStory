use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::{Html, IntoResponse, Response};
use cofestory_core::{
    AiChatRequest, AiChatResponse, AiConfigDto, AiProvider, Bean, CloudBackendConfig,
    CreateBeanRequest, CreateCuppingNoteRequest, CreateEquipmentRequest, CreateRecipeRequest,
    CreateRoasteryRequest, CuppingNote, DbImportRequest, DbImportResultDto, EquipmentItem,
    EquipmentKind, GoogleDriveAuthStatus, HealthStatus, NoteFilter, QuotaOverrideRequest, Recipe,
    RoastLevel, Roastery, SaveGoogleCredentialsRequest, SyncOverviewDto, SyncResultDto,
    SyncSnapshot, UpdateAiConfigRequest, UpdateBeanRequest, UpdateCuppingNoteRequest,
    UpdateEquipmentRequest, UpdateRecipeRequest, UpdateRoasteryRequest, UpdateSyncSettingsRequest,
    UserPreferences,
};
use cofestory_storage::{
    AiService, SqliteRepository, StorageRepository, SyncManager, handle_mcp_request,
};
use rust_embed::RustEmbed;
use serde::Deserialize;
use uuid::Uuid;

use crate::ServerMode;
use crate::error::ApiError;

#[derive(Clone)]
pub struct AppState {
    pub repo: Arc<SqliteRepository>,
    pub sync: Arc<SyncManager>,
    pub ai: Arc<AiService>,
    pub server_mode: ServerMode,
    pub api_token: Option<String>,
    pub tls_enabled: bool,
    pub public_url: Option<String>,
    pub allow_insecure_remote_mcp: bool,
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
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_recipe(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRecipeRequest>,
) -> Result<Json<Recipe>, ApiError> {
    let updated = state.repo.update_recipe(id, req).await?;
    state.sync.trigger_on_save_if_enabled();
    Ok(Json(updated))
}

pub async fn delete_recipe(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.repo.delete_recipe(id).await?;
    state.sync.trigger_on_save_if_enabled();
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
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_note(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateCuppingNoteRequest>,
) -> Result<Json<CuppingNote>, ApiError> {
    let updated = state.repo.update_note(id, req).await?;
    state.sync.trigger_on_save_if_enabled();
    Ok(Json(updated))
}

pub async fn delete_note(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.repo.delete_note(id).await?;
    state.sync.trigger_on_save_if_enabled();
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
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_equipment(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateEquipmentRequest>,
) -> Result<Json<EquipmentItem>, ApiError> {
    let updated = state.repo.update_equipment(id, req).await?;
    state.sync.trigger_on_save_if_enabled();
    Ok(Json(updated))
}

pub async fn delete_equipment(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.repo.delete_equipment(id).await?;
    state.sync.trigger_on_save_if_enabled();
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
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_bean(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateBeanRequest>,
) -> Result<Json<Bean>, ApiError> {
    let updated = state.repo.update_bean(id, req).await?;
    state.sync.trigger_on_save_if_enabled();
    Ok(Json(updated))
}

pub async fn delete_bean(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.repo.delete_bean(id).await?;
    state.sync.trigger_on_save_if_enabled();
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
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_roastery(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRoasteryRequest>,
) -> Result<Json<Roastery>, ApiError> {
    let updated = state.repo.update_roastery(id, req).await?;
    state.sync.trigger_on_save_if_enabled();
    Ok(Json(updated))
}

pub async fn delete_roastery(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.repo.delete_roastery(id).await?;
    state.sync.trigger_on_save_if_enabled();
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
    Ok(Json(result))
}

pub async fn run_sync(
    State(state): State<AppState>,
    Json(config): Json<CloudBackendConfig>,
) -> Result<Json<SyncResultDto>, ApiError> {
    Ok(Json(state.sync.sync_with_config(&config).await?))
}

pub async fn run_configured_sync(
    State(state): State<AppState>,
) -> Result<Json<SyncResultDto>, ApiError> {
    Ok(Json(state.sync.sync_configured().await?))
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
    Ok(Json(state.repo.save_user_preferences(&prefs).await?))
}

pub async fn get_ai_config(State(state): State<AppState>) -> Result<Json<AiConfigDto>, ApiError> {
    Ok(Json(state.ai.get_config().await?))
}

pub async fn update_ai_config(
    State(state): State<AppState>,
    Json(req): Json<UpdateAiConfigRequest>,
) -> Result<Json<AiConfigDto>, ApiError> {
    Ok(Json(state.ai.update_config(req).await?))
}

#[derive(Debug, Deserialize)]
pub struct DeleteAiKeyQuery {
    pub provider: String,
}

pub async fn delete_ai_key(
    State(state): State<AppState>,
    Query(query): Query<DeleteAiKeyQuery>,
) -> Result<Json<AiConfigDto>, ApiError> {
    let provider = query.provider.parse::<AiProvider>()?;
    Ok(Json(state.ai.delete_api_key(provider).await?))
}

pub async fn ai_chat(
    State(state): State<AppState>,
    Json(req): Json<AiChatRequest>,
) -> Result<Json<AiChatResponse>, ApiError> {
    let response = state.ai.chat(req).await?;
    if response.mutated {
        state.sync.trigger_on_save_if_enabled();
    }
    Ok(Json(response))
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

/// Returns `true` when `Host` is absent (in-process tests) or targets a loopback interface.
pub fn is_loopback_host(headers: &HeaderMap) -> bool {
    let Some(raw) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        return true;
    };
    let trimmed = raw.trim();
    let host_only = if let Some(rest) = trimmed.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else if trimmed.matches(':').count() == 1 {
        trimmed.split(':').next().unwrap_or("")
    } else {
        trimmed
    };
    matches!(
        host_only.to_ascii_lowercase().as_str(),
        "localhost" | "127.0.0.1" | "::1"
    )
}

/// Streamable HTTP MCP JSON-RPC 2.0 endpoint for Claude, Gemini, and ChatGPT clients.
///
/// Remote (non-loopback) requests MUST use HTTPS (either native TLS or behind a TLS-terminating
/// reverse proxy forwarding `X-Forwarded-Proto: https` / `Forwarded: proto=https`).
pub async fn mcp_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let is_https = is_https_request(&headers, state.tls_enabled);
    if !state.allow_insecure_remote_mcp && !is_loopback_host(&headers) && !is_https {
        return (
            StatusCode::UPGRADE_REQUIRED,
            Json(serde_json::json!({
                "jsonrpc": "2.0",
                "error": {
                    "code": -32002,
                    "message": "Remote MCP endpoint requires HTTPS. Configure TLS (COFESTORY_TLS_CERT_PATH / COFESTORY_TLS_KEY_PATH) or terminate HTTPS at a reverse proxy forwarding X-Forwarded-Proto: https."
                }
            })),
        )
            .into_response();
    }

    if let Some(ref expected) = state.api_token {
        let provided = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(str::trim);
        if provided != Some(expected.as_str()) {
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "jsonrpc": "2.0",
                    "error": { "code": -32001, "message": "Unauthorized: valid Bearer token required." }
                })),
            )
                .into_response();
        }
    }

    let result = handle_mcp_request(&state.repo, &payload).await;
    if result.mutated {
        state.sync.trigger_on_save_if_enabled();
    }
    let mut resp = match result.response {
        Some(body) => (StatusCode::OK, Json(body)).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    };
    if is_https {
        resp.headers_mut().insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }
    resp
}

/// Serves an OpenAPI 3.1.0 specification compatible with ChatGPT Custom GPT Actions.
pub async fn openapi_spec(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Json<serde_json::Value> {
    if let Some(ref public_url) = state.public_url {
        return Json(crate::openapi::build_openapi_spec(public_url));
    }
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("localhost:3000");
    let scheme = if is_loopback_host(&headers) && !is_https_request(&headers, state.tls_enabled) {
        "http"
    } else {
        "https"
    };
    Json(crate::openapi::build_openapi_spec(&format!(
        "{scheme}://{host}"
    )))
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
