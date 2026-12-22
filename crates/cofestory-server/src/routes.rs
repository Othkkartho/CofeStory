use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{Html, IntoResponse, Response};
use cofestory_core::{
    CloudBackendConfig, CreateCuppingNoteRequest, CreateRecipeRequest, CuppingNote, HealthStatus,
    NoteFilter, Recipe, RoastLevel, SyncResultDto, SyncSnapshot, UpdateCuppingNoteRequest,
    UpdateRecipeRequest,
};
use cofestory_storage::{CloudSyncService, SqliteRepository, StorageRepository};
use rust_embed::RustEmbed;
use serde::Deserialize;
use uuid::Uuid;

use crate::error::ApiError;

#[derive(Clone)]
pub struct AppState {
    pub repo: Arc<SqliteRepository>,
}

#[derive(RustEmbed)]
#[folder = "../cofestory-ui/dist"]
struct UiAssets;

#[derive(Debug, Deserialize)]
pub struct NotesQueryParams {
    pub recipe_id: Option<String>,
    pub roast_level: Option<String>,
    pub q: Option<String>,
}

pub async fn health() -> Json<HealthStatus> {
    Json(HealthStatus {
        status: "ok".to_string(),
        service: "cofestory-server".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        mode: "web".to_string(),
    })
}

pub async fn list_recipes(State(state): State<AppState>) -> Result<Json<Vec<Recipe>>, ApiError> {
    let recipes = state.repo.list_recipes().await?;
    Ok(Json(recipes))
}

pub async fn get_recipe(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Recipe>, ApiError> {
    let recipe = state.repo.get_recipe(id).await?;
    Ok(Json(recipe))
}

pub async fn create_recipe(
    State(state): State<AppState>,
    Json(req): Json<CreateRecipeRequest>,
) -> Result<(StatusCode, Json<Recipe>), ApiError> {
    let recipe = state.repo.create_recipe(req).await?;
    Ok((StatusCode::CREATED, Json(recipe)))
}

pub async fn update_recipe(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRecipeRequest>,
) -> Result<Json<Recipe>, ApiError> {
    let recipe = state.repo.update_recipe(id, req).await?;
    Ok(Json(recipe))
}

pub async fn delete_recipe(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.repo.delete_recipe(id).await?;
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

    let filter = NoteFilter {
        recipe_id,
        roast_level,
        q: params.q,
    };

    let notes = state.repo.list_notes(&filter).await?;
    Ok(Json(notes))
}

pub async fn get_note(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<CuppingNote>, ApiError> {
    let note = state.repo.get_note(id).await?;
    Ok(Json(note))
}

pub async fn create_note(
    State(state): State<AppState>,
    Json(req): Json<CreateCuppingNoteRequest>,
) -> Result<(StatusCode, Json<CuppingNote>), ApiError> {
    let note = state.repo.create_note(req).await?;
    Ok((StatusCode::CREATED, Json(note)))
}

pub async fn update_note(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateCuppingNoteRequest>,
) -> Result<Json<CuppingNote>, ApiError> {
    let note = state.repo.update_note(id, req).await?;
    Ok(Json(note))
}

pub async fn delete_note(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.repo.delete_note(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn export_sync(State(state): State<AppState>) -> Result<Json<SyncSnapshot>, ApiError> {
    let snapshot = state.repo.export_snapshot().await?;
    Ok(Json(snapshot))
}

pub async fn run_sync(
    State(state): State<AppState>,
    Json(config): Json<CloudBackendConfig>,
) -> Result<Json<SyncResultDto>, ApiError> {
    let result = CloudSyncService::sync(state.repo.as_ref(), &config).await?;
    Ok(Json(result))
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
