use std::sync::Arc;

use cofestory_core::{
    Bean, CloudBackendConfig, CreateBeanRequest, CreateCuppingNoteRequest, CreateEquipmentRequest,
    CreateRecipeRequest, CreateRoasteryRequest, CuppingNote, DbImportRequest, DbImportResultDto,
    EquipmentItem, EquipmentKind, GoogleDriveAuthStatus, HealthStatus, NoteFilter,
    QuotaOverrideRequest, Recipe, Roastery, SaveGoogleCredentialsRequest, SyncOverviewDto,
    SyncResultDto, SyncSnapshot, UpdateBeanRequest, UpdateCuppingNoteRequest,
    UpdateEquipmentRequest, UpdateRecipeRequest, UpdateRoasteryRequest, UpdateSyncSettingsRequest,
};
use cofestory_storage::{SqliteRepository, StorageRepository, SyncManager};
use tauri::State;
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub repo: Arc<SqliteRepository>,
    pub sync: Arc<SyncManager>,
}

impl AppState {
    pub fn new(repo: Arc<SqliteRepository>, sync: Arc<SyncManager>) -> Self {
        Self { repo, sync }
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
    let created = state
        .repo
        .create_recipe(req)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(created)
}

#[tauri::command]
pub async fn update_recipe(
    state: State<'_, AppState>,
    id: Uuid,
    req: UpdateRecipeRequest,
) -> Result<Recipe, String> {
    let updated = state
        .repo
        .update_recipe(id, req)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(updated)
}

#[tauri::command]
pub async fn delete_recipe(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state
        .repo
        .delete_recipe(id)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(())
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
    let created = state
        .repo
        .create_note(req)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(created)
}

#[tauri::command]
pub async fn update_cupping_note(
    state: State<'_, AppState>,
    id: Uuid,
    req: UpdateCuppingNoteRequest,
) -> Result<CuppingNote, String> {
    let updated = state
        .repo
        .update_note(id, req)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(updated)
}

#[tauri::command]
pub async fn delete_cupping_note(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state
        .repo
        .delete_note(id)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(())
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
    let created = state
        .repo
        .create_equipment(req)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(created)
}

#[tauri::command]
pub async fn update_equipment(
    state: State<'_, AppState>,
    id: Uuid,
    req: UpdateEquipmentRequest,
) -> Result<EquipmentItem, String> {
    let updated = state
        .repo
        .update_equipment(id, req)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(updated)
}

#[tauri::command]
pub async fn delete_equipment(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state
        .repo
        .delete_equipment(id)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(())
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
    let created = state
        .repo
        .create_bean(req)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(created)
}

#[tauri::command]
pub async fn update_bean(
    state: State<'_, AppState>,
    id: Uuid,
    req: UpdateBeanRequest,
) -> Result<Bean, String> {
    let updated = state
        .repo
        .update_bean(id, req)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(updated)
}

#[tauri::command]
pub async fn delete_bean(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state
        .repo
        .delete_bean(id)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(())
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
    let created = state
        .repo
        .create_roastery(req)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(created)
}

#[tauri::command]
pub async fn update_roastery(
    state: State<'_, AppState>,
    id: Uuid,
    req: UpdateRoasteryRequest,
) -> Result<Roastery, String> {
    let updated = state
        .repo
        .update_roastery(id, req)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(updated)
}

#[tauri::command]
pub async fn delete_roastery(state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state
        .repo
        .delete_roastery(id)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(())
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
pub async fn export_database(state: State<'_, AppState>) -> Result<SyncSnapshot, String> {
    state
        .repo
        .export_snapshot()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn import_database(
    state: State<'_, AppState>,
    req: DbImportRequest,
) -> Result<DbImportResultDto, String> {
    let result = state
        .repo
        .import_database(&req)
        .await
        .map_err(|e| e.to_string())?;
    state.sync.trigger_on_save_if_enabled();
    Ok(result)
}

#[tauri::command]
pub async fn run_cloud_sync(
    state: State<'_, AppState>,
    config: CloudBackendConfig,
) -> Result<SyncResultDto, String> {
    state
        .sync
        .sync_with_config(&config)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_configured_sync(state: State<'_, AppState>) -> Result<SyncResultDto, String> {
    state
        .sync
        .sync_configured()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_sync_overview(state: State<'_, AppState>) -> Result<SyncOverviewDto, String> {
    state.sync.overview().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_sync_settings(
    state: State<'_, AppState>,
    req: UpdateSyncSettingsRequest,
) -> Result<SyncOverviewDto, String> {
    state
        .sync
        .update_settings(req)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_google_credentials(
    state: State<'_, AppState>,
    req: SaveGoogleCredentialsRequest,
) -> Result<GoogleDriveAuthStatus, String> {
    state
        .sync
        .save_google_credentials(req)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_google_credentials(
    state: State<'_, AppState>,
) -> Result<GoogleDriveAuthStatus, String> {
    state
        .sync
        .delete_google_credentials()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn connect_google_drive(state: State<'_, AppState>) -> Result<SyncOverviewDto, String> {
    state
        .sync
        .connect_google_drive(|url| open::that_detached(url).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn disconnect_google_drive(
    state: State<'_, AppState>,
) -> Result<SyncOverviewDto, String> {
    state
        .sync
        .disconnect_google_drive()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn approve_quota_override(
    state: State<'_, AppState>,
    req: QuotaOverrideRequest,
) -> Result<SyncOverviewDto, String> {
    state
        .sync
        .approve_quota_override(req)
        .await
        .map_err(|e| e.to_string())
}

/// Validates that an external URL uses an allowed web scheme (`http://` or `https://`).
pub fn validate_external_url(url: &str) -> Result<String, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("외부 URL이 비어 있습니다.".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        return Err("허용되지 않은 URL 형식입니다. (http/https만 지원)".to_string());
    }
    Ok(trimmed.to_string())
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    let safe = validate_external_url(&url)?;
    open::that_detached(&safe).map_err(|e| format!("외부 브라우저 열기 실패: {e}"))
}
