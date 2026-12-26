use std::sync::Arc;

use cofestory_core::{
    Bean, CloudBackendConfig, CreateBeanRequest, CreateCuppingNoteRequest, CreateEquipmentRequest,
    CreateRecipeRequest, CreateRoasteryRequest, CuppingNote, EquipmentItem, EquipmentKind,
    HealthStatus, NoteFilter, Recipe, Roastery, SyncResultDto, SyncSnapshot, UpdateBeanRequest,
    UpdateCuppingNoteRequest, UpdateEquipmentRequest, UpdateRecipeRequest, UpdateRoasteryRequest,
};
use cofestory_storage::{CloudSyncService, SqliteRepository, StorageRepository};
use tauri::State;
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub repo: Arc<SqliteRepository>,
}

impl AppState {
    pub fn new(repo: Arc<SqliteRepository>) -> Self {
        Self { repo }
    }
}

pub fn build_health_status() -> HealthStatus {
    HealthStatus {
        status: "ok".to_string(),
        service: "cofestory-app".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        mode: "tauri".to_string(),
    }
}

#[tauri::command]
pub async fn health_check() -> Result<HealthStatus, String> {
    Ok(build_health_status())
}

#[tauri::command]
pub async fn list_recipes(state: State<'_, AppState>) -> Result<Vec<Recipe>, String> {
    state.repo.list_recipes().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_recipe(state: State<'_, AppState>, id: Uuid) -> Result<Recipe, String> {
    state.repo.get_recipe(id).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_recipe(
    state: State<'_, AppState>,
    req: CreateRecipeRequest,
) -> Result<Recipe, String> {
    state
        .repo
        .create_recipe(req)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_recipe(
    state: State<'_, AppState>,
    id: Uuid,
    req: UpdateRecipeRequest,
) -> Result<Recipe, String> {
    state
        .repo
        .update_recipe(id, req)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_recipe(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state
        .repo
        .delete_recipe(id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_cupping_notes(
    state: State<'_, AppState>,
    filter: NoteFilter,
) -> Result<Vec<CuppingNote>, String> {
    state
        .repo
        .list_notes(&filter)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_cupping_note(state: State<'_, AppState>, id: Uuid) -> Result<CuppingNote, String> {
    state.repo.get_note(id).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_cupping_note(
    state: State<'_, AppState>,
    req: CreateCuppingNoteRequest,
) -> Result<CuppingNote, String> {
    state.repo.create_note(req).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_cupping_note(
    state: State<'_, AppState>,
    id: Uuid,
    req: UpdateCuppingNoteRequest,
) -> Result<CuppingNote, String> {
    state
        .repo
        .update_note(id, req)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_cupping_note(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state.repo.delete_note(id).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_equipment(
    state: State<'_, AppState>,
    kind: Option<EquipmentKind>,
) -> Result<Vec<EquipmentItem>, String> {
    state
        .repo
        .list_equipment(kind)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_equipment(
    state: State<'_, AppState>,
    req: CreateEquipmentRequest,
) -> Result<EquipmentItem, String> {
    state
        .repo
        .create_equipment(req)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_equipment(
    state: State<'_, AppState>,
    id: Uuid,
    req: UpdateEquipmentRequest,
) -> Result<EquipmentItem, String> {
    state
        .repo
        .update_equipment(id, req)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_equipment(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state
        .repo
        .delete_equipment(id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_beans(state: State<'_, AppState>) -> Result<Vec<Bean>, String> {
    state.repo.list_beans().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_bean(
    state: State<'_, AppState>,
    req: CreateBeanRequest,
) -> Result<Bean, String> {
    state.repo.create_bean(req).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_bean(
    state: State<'_, AppState>,
    id: Uuid,
    req: UpdateBeanRequest,
) -> Result<Bean, String> {
    state
        .repo
        .update_bean(id, req)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_bean(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state.repo.delete_bean(id).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_roasteries(state: State<'_, AppState>) -> Result<Vec<Roastery>, String> {
    state
        .repo
        .list_roasteries()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_roastery(
    state: State<'_, AppState>,
    req: CreateRoasteryRequest,
) -> Result<Roastery, String> {
    state
        .repo
        .create_roastery(req)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_roastery(
    state: State<'_, AppState>,
    id: Uuid,
    req: UpdateRoasteryRequest,
) -> Result<Roastery, String> {
    state
        .repo
        .update_roastery(id, req)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_roastery(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state
        .repo
        .delete_roastery(id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn export_sync_snapshot(state: State<'_, AppState>) -> Result<SyncSnapshot, String> {
    state
        .repo
        .export_snapshot()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_cloud_sync(
    state: State<'_, AppState>,
    config: CloudBackendConfig,
) -> Result<SyncResultDto, String> {
    CloudSyncService::sync(state.repo.as_ref(), &config)
        .await
        .map_err(|e| e.to_string())
}
