use std::path::{Path, PathBuf};
use std::sync::Arc;

use cofestory_core::{
    AiChatRequest, AiChatResponse, AiConfigDto, AiModelsRequest, AiModelsResponse, AiProvider,
    AiRuntimeInfoDto, AiTokenGenerateResponse, Bean, CloudBackendConfig, CreateBeanRequest,
    CreateCuppingNoteRequest, CreateEquipmentRequest, CreateRecipeRequest, CreateRoasteryRequest,
    CuppingNote, DbImportRequest, DbImportResultDto, DetectedCloudFolders, EquipmentItem,
    EquipmentKind, HealthStatus, LocalLlmProbeRequest, LocalLlmProbeResponse, NoteFilter,
    QuotaOverrideRequest, Recipe, Roastery, SyncOverviewDto, SyncResultDto, SyncSnapshot,
    UpdateAiConfigRequest, UpdateBeanRequest, UpdateCuppingNoteRequest, UpdateEquipmentRequest,
    UpdateRecipeRequest, UpdateRoasteryRequest, UpdateSyncSettingsRequest, UserPreferences,
};
use cofestory_storage::{AiService, SqliteRepository, StorageRepository, SyncManager};
use tauri::State;
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

use crate::local_mcp::LocalMcpManager;

#[derive(Clone)]
pub struct AppState {
    pub repo: Arc<SqliteRepository>,
    pub sync: Arc<SyncManager>,
    pub ai: Arc<AiService>,
    pub local_mcp: Arc<LocalMcpManager>,
    pub db_path: PathBuf,
}

impl AppState {
    pub fn new(
        repo: Arc<SqliteRepository>,
        sync: Arc<SyncManager>,
        ai: Arc<AiService>,
        local_mcp: Arc<LocalMcpManager>,
        db_path: PathBuf,
    ) -> Self {
        Self {
            repo,
            sync,
            ai,
            local_mcp,
            db_path,
        }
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

/// Current DB revision, polled by the UI to refresh after external (MCP/sync) writes.
#[tauri::command]
pub async fn get_db_revision(state: State<'_, AppState>) -> Result<u64, String> {
    state
        .repo
        .get_db_revision()
        .await
        .map_err(|e| e.to_string())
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

/// Sanitizes a suggested export filename, stripping path components and OS-reserved characters,
/// and guarantees a `.json` extension.
pub fn sanitize_export_filename(name: &str) -> String {
    let trimmed = name.trim();
    let leaf = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed).trim();
    let cleaned: String = leaf
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
        .collect();
    let stripped = cleaned.trim().trim_matches(['.', ' ']);
    if stripped.is_empty() {
        return "cofestory-db.json".to_string();
    }
    if stripped.to_ascii_lowercase().ends_with(".json") {
        stripped.to_string()
    } else {
        format!("{stripped}.json")
    }
}

/// Writes serialized JSON backup contents to the specified filesystem path.
pub async fn write_export_json_to_path(path: &Path, contents: &str) -> Result<(), String> {
    tokio::fs::write(path, contents.as_bytes())
        .await
        .map_err(|e| format!("백업 파일 저장 실패: {e}"))
}

#[tauri::command]
pub async fn save_exported_json(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    default_filename: String,
    contents: String,
) -> Result<Option<String>, String> {
    let safe_name = sanitize_export_filename(&default_filename);
    let mut builder = app
        .dialog()
        .file()
        .set_title("데이터베이스 백업 파일 저장")
        .set_file_name(&safe_name)
        .add_filter("JSON 파일", &["json"]);
    #[cfg(desktop)]
    {
        builder = builder.set_parent(&window);
    }
    #[cfg(not(desktop))]
    {
        let _ = &window;
    }

    let (tx, rx) = tokio::sync::oneshot::channel();
    builder.save_file(move |picked| {
        let _ = tx.send(picked);
    });

    let picked = rx
        .await
        .map_err(|_| "파일 저장 대화상자 응답을 받지 못했습니다.".to_string())?;
    let Some(file_path) = picked else {
        return Ok(None);
    };

    let path = file_path
        .simplified()
        .into_path()
        .map_err(|e| format!("선택한 저장 경로를 사용할 수 없습니다: {e}"))?;
    write_export_json_to_path(&path, &contents).await?;
    Ok(Some(path.display().to_string()))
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

/// Suggests synced cloud drive folders found on this device.
#[tauri::command]
pub async fn detect_cloud_sync_folders() -> Result<DetectedCloudFolders, String> {
    Ok(cofestory_storage::detect_cloud_sync_folders())
}

#[tauri::command]
pub async fn delete_sync_secret(
    state: State<'_, AppState>,
    provider: String,
) -> Result<SyncOverviewDto, String> {
    state
        .sync
        .delete_provider_secret(&provider)
        .await
        .map_err(|e| e.to_string())
}

/// Opens a native folder picker and returns the chosen path, or `None` when cancelled.
#[cfg(desktop)]
#[tauri::command]
pub async fn pick_sync_folder(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("클라우드 동기화 폴더 선택")
        .set_parent(&window)
        .pick_folder(move |picked| {
            let _ = tx.send(picked);
        });

    let picked = rx
        .await
        .map_err(|_| "폴더 선택 대화상자 응답을 받지 못했습니다.".to_string())?;
    let Some(folder) = picked else {
        return Ok(None);
    };

    let path = folder
        .simplified()
        .into_path()
        .map_err(|e| format!("선택한 폴더 경로를 사용할 수 없습니다: {e}"))?;
    Ok(Some(path.display().to_string()))
}

/// The dialog plugin has no folder picker on mobile.
#[cfg(not(desktop))]
#[tauri::command]
pub async fn pick_sync_folder(
    _app: tauri::AppHandle,
    _window: tauri::WebviewWindow,
) -> Result<Option<String>, String> {
    Err("이 기기에서는 폴더 선택을 지원하지 않습니다.".to_string())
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

#[tauri::command]
pub async fn get_user_preferences(state: State<'_, AppState>) -> Result<UserPreferences, String> {
    state
        .repo
        .load_user_preferences()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_user_preferences(
    state: State<'_, AppState>,
    prefs: UserPreferences,
) -> Result<UserPreferences, String> {
    state
        .repo
        .save_user_preferences(&prefs)
        .await
        .map_err(|e| e.to_string())
}

async fn build_desktop_runtime_info(state: &AppState) -> AiRuntimeInfoDto {
    let executable_path = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "cofestory-app".to_string());
    let (running, url, error) = state.local_mcp.status().await;
    AiRuntimeInfoDto {
        executable_path,
        db_path: state.db_path.display().to_string(),
        is_desktop_app: true,
        local_mcp_running: running,
        local_mcp_url: url,
        local_mcp_error: error,
        has_remote_api_token: state.ai.has_stored_remote_api_token(),
        remote_token_from_env: false,
        tls_enabled: false,
        public_url_from_env: None,
    }
}

#[tauri::command]
pub async fn get_ai_config(state: State<'_, AppState>) -> Result<AiConfigDto, String> {
    let rt = build_desktop_runtime_info(&state).await;
    state.ai.get_config(rt).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_ai_config(
    state: State<'_, AppState>,
    req: UpdateAiConfigRequest,
) -> Result<AiConfigDto, String> {
    let reconfigure_mcp = req.local_mcp_enabled.is_some() || req.local_mcp_port.is_some();
    let rt_before = build_desktop_runtime_info(&state).await;
    let updated = state
        .ai
        .update_config(req, rt_before)
        .await
        .map_err(|e| e.to_string())?;
    if reconfigure_mcp {
        state
            .local_mcp
            .start_or_reconfigure(
                updated.local_mcp_enabled,
                updated.local_mcp_port,
                Arc::clone(&state.repo),
                Arc::clone(&state.sync),
                Arc::clone(&state.ai),
            )
            .await;
        let rt_after = build_desktop_runtime_info(&state).await;
        return state
            .ai
            .get_config(rt_after)
            .await
            .map_err(|e| e.to_string());
    }
    Ok(updated)
}

#[tauri::command]
pub async fn delete_ai_key(
    state: State<'_, AppState>,
    provider: AiProvider,
) -> Result<AiConfigDto, String> {
    let rt = build_desktop_runtime_info(&state).await;
    state
        .ai
        .delete_api_key(provider, rt)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn generate_ai_remote_token(
    state: State<'_, AppState>,
) -> Result<AiTokenGenerateResponse, String> {
    let rt = build_desktop_runtime_info(&state).await;
    state
        .ai
        .generate_remote_api_token(rt)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_ai_remote_token(state: State<'_, AppState>) -> Result<AiConfigDto, String> {
    let rt = build_desktop_runtime_info(&state).await;
    state
        .ai
        .delete_remote_api_token(rt)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn probe_local_llm(
    state: State<'_, AppState>,
    req: LocalLlmProbeRequest,
) -> Result<LocalLlmProbeResponse, String> {
    state
        .ai
        .probe_local_llm(req)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_ai_models(
    state: State<'_, AppState>,
    req: AiModelsRequest,
) -> Result<AiModelsResponse, String> {
    state.ai.list_models(req).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ai_chat(
    state: State<'_, AppState>,
    req: AiChatRequest,
) -> Result<AiChatResponse, String> {
    let resp = state.ai.chat(req).await.map_err(|e| e.to_string())?;
    if resp.mutated {
        state.sync.trigger_on_save_if_enabled();
    }
    Ok(resp)
}
