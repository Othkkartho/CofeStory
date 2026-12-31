use std::net::SocketAddr;
use std::sync::Arc;

use axum::Json;
use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::header::HeaderName;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use cofestory_core::{
    CreateBeanRequest, CreateCuppingNoteRequest, CreateEquipmentRequest, CreateRecipeRequest,
    EquipmentKind, HealthStatus, NoteFilter, UpdateBeanRequest, UpdateCuppingNoteRequest,
    UpdateEquipmentRequest, UpdateRecipeRequest,
};
use cofestory_storage::{
    AiService, SqliteRepository, StorageRepository, SyncManager, build_openapi_spec,
    handle_mcp_request,
};
use serde::Deserialize;
use tokio::sync::{Mutex, oneshot};
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

#[derive(Clone)]
struct LocalMcpState {
    repo: Arc<SqliteRepository>,
    sync: Arc<SyncManager>,
    ai: Arc<AiService>,
    port: u16,
}

#[derive(Default)]
struct LocalMcpRuntime {
    running: bool,
    port: u16,
    last_error: Option<String>,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

/// Manages an optional loopback-only (`127.0.0.1`) MCP HTTP + OpenAPI bridge inside the desktop app.
#[derive(Default)]
pub struct LocalMcpManager {
    inner: Mutex<LocalMcpRuntime>,
}

impl LocalMcpManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn status(&self) -> (bool, Option<String>, Option<String>) {
        let guard = self.inner.lock().await;
        let url = if guard.running {
            Some(format!("http://127.0.0.1:{}/mcp", guard.port))
        } else {
            None
        };
        (guard.running, url, guard.last_error.clone())
    }

    pub async fn stop(&self) {
        let mut guard = self.inner.lock().await;
        if let Some(tx) = guard.shutdown_tx.take() {
            let _ = tx.send(());
        }
        guard.running = false;
        guard.last_error = None;
    }

    pub async fn start_or_reconfigure(
        &self,
        enabled: bool,
        port: u16,
        repo: Arc<SqliteRepository>,
        sync: Arc<SyncManager>,
        ai: Arc<AiService>,
    ) {
        let mut guard = self.inner.lock().await;

        if !enabled {
            if let Some(tx) = guard.shutdown_tx.take() {
                let _ = tx.send(());
            }
            guard.running = false;
            guard.last_error = None;
            guard.port = port;
            return;
        }

        if guard.running && guard.port == port {
            return;
        }

        // Stop previous listener before binding the new port.
        if let Some(tx) = guard.shutdown_tx.take() {
            let _ = tx.send(());
        }
        guard.running = false;
        guard.last_error = None;

        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let listener = match tokio::net::TcpListener::bind(addr).await {
            Ok(l) => l,
            Err(err) => {
                guard.last_error = Some(format!(
                    "로컬 MCP 포트 {port} 바인딩 실패: {err} (다른 포트 번호를 지정해 보세요)"
                ));
                guard.port = port;
                return;
            }
        };

        let bound_port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
        let state = LocalMcpState {
            repo,
            sync,
            ai,
            port: bound_port,
        };
        let app = build_local_mcp_router(state);
        let (tx, rx) = oneshot::channel::<()>();

        tokio::spawn(async move {
            let server = axum::serve(listener, app).with_graceful_shutdown(async move {
                let _ = rx.await;
            });
            if let Err(err) = server.await {
                tracing::warn!("Local MCP HTTP bridge exited with error: {err}");
            }
        });

        guard.running = true;
        guard.port = bound_port;
        guard.last_error = None;
        guard.shutdown_tx = Some(tx);
        tracing::info!("Local MCP HTTP bridge listening on http://127.0.0.1:{bound_port}/mcp");
    }
}

fn build_local_mcp_router(state: LocalMcpState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any)
        .expose_headers([HeaderName::from_static("mcp-session-id")]);

    Router::new()
        .route("/api/health", get(local_health))
        .route(
            "/mcp",
            post(local_mcp_post)
                .get(local_mcp_get)
                .delete(local_mcp_delete),
        )
        .route("/api/openapi.json", get(local_openapi))
        .route(
            "/api/ai/v1/recipes",
            get(local_list_recipes).post(local_create_recipe),
        )
        .route(
            "/api/ai/v1/recipes/{id}",
            get(local_get_recipe).put(local_update_recipe),
        )
        .route(
            "/api/ai/v1/beans",
            get(local_list_beans).post(local_create_bean),
        )
        .route(
            "/api/ai/v1/beans/{id}",
            get(local_get_bean).put(local_update_bean),
        )
        .route(
            "/api/ai/v1/equipment",
            get(local_list_equipment).post(local_create_equipment),
        )
        .route("/api/ai/v1/equipment/{id}", put(local_update_equipment))
        .route(
            "/api/ai/v1/notes",
            get(local_list_notes).post(local_create_note),
        )
        .route(
            "/api/ai/v1/notes/{id}",
            get(local_get_note).put(local_update_note),
        )
        .route("/api/ai/v1/roasteries", get(local_list_roasteries))
        .layer(cors)
        .with_state(state)
}

fn read_only_resp() -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({
            "error": "AI 읽기 전용 모드가 활성화되어 생성·수정 요청이 차단되었습니다."
        })),
    )
        .into_response()
}

fn err_resp(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(serde_json::json!({ "error": msg.into() }))).into_response()
}

async fn local_health() -> Json<HealthStatus> {
    Json(HealthStatus {
        status: "ok".to_string(),
        service: "cofestory-app-mcp".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        mode: "tauri-mcp".to_string(),
    })
}

async fn local_mcp_post(
    State(state): State<LocalMcpState>,
    headers: HeaderMap,
    Json(payload): Json<serde_json::Value>,
) -> Response {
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
    }
    let mut resp = match result.response {
        Some(body) => (StatusCode::OK, Json(body)).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    };
    if let Ok(val) = HeaderValue::from_str(&session_id) {
        resp.headers_mut()
            .insert(HeaderName::from_static("mcp-session-id"), val);
    }
    resp
}

async fn local_mcp_get() -> Response {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        [(header::ALLOW, "POST, DELETE")],
        Json(serde_json::json!({ "error": "Use POST /mcp for Streamable HTTP MCP requests." })),
    )
        .into_response()
}

async fn local_mcp_delete() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

async fn local_openapi(State(state): State<LocalMcpState>) -> Json<serde_json::Value> {
    let read_only = state.ai.is_read_only().await;
    Json(build_openapi_spec(
        &format!("http://127.0.0.1:{}", state.port),
        read_only,
        false,
    ))
}

async fn local_list_recipes(State(state): State<LocalMcpState>) -> Response {
    match state.repo.list_recipes().await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn local_get_recipe(State(state): State<LocalMcpState>, Path(id): Path<Uuid>) -> Response {
    match state.repo.get_recipe(id).await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => err_resp(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn local_create_recipe(
    State(state): State<LocalMcpState>,
    Json(req): Json<CreateRecipeRequest>,
) -> Response {
    if state.ai.is_read_only().await {
        return read_only_resp();
    }
    match state.repo.create_recipe(req).await {
        Ok(v) => {
            state.sync.trigger_on_save_if_enabled();
            (StatusCode::CREATED, Json(v)).into_response()
        }
        Err(e) => err_resp(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn local_update_recipe(
    State(state): State<LocalMcpState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRecipeRequest>,
) -> Response {
    if state.ai.is_read_only().await {
        return read_only_resp();
    }
    match state.repo.update_recipe(id, req).await {
        Ok(v) => {
            state.sync.trigger_on_save_if_enabled();
            (StatusCode::OK, Json(v)).into_response()
        }
        Err(e) => err_resp(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn local_list_beans(State(state): State<LocalMcpState>) -> Response {
    match state.repo.list_beans().await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn local_get_bean(State(state): State<LocalMcpState>, Path(id): Path<Uuid>) -> Response {
    match state.repo.get_bean(id).await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => err_resp(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn local_create_bean(
    State(state): State<LocalMcpState>,
    Json(req): Json<CreateBeanRequest>,
) -> Response {
    if state.ai.is_read_only().await {
        return read_only_resp();
    }
    match state.repo.create_bean(req).await {
        Ok(v) => {
            state.sync.trigger_on_save_if_enabled();
            (StatusCode::CREATED, Json(v)).into_response()
        }
        Err(e) => err_resp(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn local_update_bean(
    State(state): State<LocalMcpState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateBeanRequest>,
) -> Response {
    if state.ai.is_read_only().await {
        return read_only_resp();
    }
    match state.repo.update_bean(id, req).await {
        Ok(v) => {
            state.sync.trigger_on_save_if_enabled();
            (StatusCode::OK, Json(v)).into_response()
        }
        Err(e) => err_resp(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct EqQuery {
    kind: Option<String>,
}

async fn local_list_equipment(
    State(state): State<LocalMcpState>,
    Query(q): Query<EqQuery>,
) -> Response {
    let kind = q
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<EquipmentKind>().ok());
    match state.repo.list_equipment(kind).await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn local_create_equipment(
    State(state): State<LocalMcpState>,
    Json(req): Json<CreateEquipmentRequest>,
) -> Response {
    if state.ai.is_read_only().await {
        return read_only_resp();
    }
    match state.repo.create_equipment(req).await {
        Ok(v) => {
            state.sync.trigger_on_save_if_enabled();
            (StatusCode::CREATED, Json(v)).into_response()
        }
        Err(e) => err_resp(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn local_update_equipment(
    State(state): State<LocalMcpState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateEquipmentRequest>,
) -> Response {
    if state.ai.is_read_only().await {
        return read_only_resp();
    }
    match state.repo.update_equipment(id, req).await {
        Ok(v) => {
            state.sync.trigger_on_save_if_enabled();
            (StatusCode::OK, Json(v)).into_response()
        }
        Err(e) => err_resp(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct NotesQuery {
    q: Option<String>,
}

async fn local_list_notes(
    State(state): State<LocalMcpState>,
    Query(q): Query<NotesQuery>,
) -> Response {
    let filter = NoteFilter {
        q: q.q,
        ..NoteFilter::default()
    };
    match state.repo.list_notes(&filter).await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn local_get_note(State(state): State<LocalMcpState>, Path(id): Path<Uuid>) -> Response {
    match state.repo.get_note(id).await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => err_resp(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn local_create_note(
    State(state): State<LocalMcpState>,
    Json(req): Json<CreateCuppingNoteRequest>,
) -> Response {
    if state.ai.is_read_only().await {
        return read_only_resp();
    }
    match state.repo.create_note(req).await {
        Ok(v) => {
            state.sync.trigger_on_save_if_enabled();
            (StatusCode::CREATED, Json(v)).into_response()
        }
        Err(e) => err_resp(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn local_update_note(
    State(state): State<LocalMcpState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateCuppingNoteRequest>,
) -> Response {
    if state.ai.is_read_only().await {
        return read_only_resp();
    }
    match state.repo.update_note(id, req).await {
        Ok(v) => {
            state.sync.trigger_on_save_if_enabled();
            (StatusCode::OK, Json(v)).into_response()
        }
        Err(e) => err_resp(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn local_list_roasteries(State(state): State<LocalMcpState>) -> Response {
    match state.repo.list_roasteries().await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}
