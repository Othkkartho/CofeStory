use cofestory_core::{
    AiChatRequest, AiChatResponse, AiConfigDto, AiModelsRequest, AiModelsResponse, AiProvider,
    AiTokenGenerateResponse, Bean, CloudBackendConfig, CreateBeanRequest, CreateCuppingNoteRequest,
    CreateEquipmentRequest, CreateRecipeRequest, CuppingNote, DbImportRequest, DbImportResultDto,
    EquipmentItem, EquipmentKind, GoogleDriveAuthStatus, HealthStatus, LocalLlmProbeRequest,
    LocalLlmProbeResponse, NoteFilter, QuotaOverrideRequest, Recipe, Roastery,
    SaveGoogleCredentialsRequest, ScoreSystem, SyncOverviewDto, SyncResultDto, SyncSnapshot,
    UpdateAiConfigRequest, UpdateBeanRequest, UpdateCuppingNoteRequest, UpdateEquipmentRequest,
    UpdateRecipeRequest, UpdateRoasteryRequest, UpdateSyncSettingsRequest, UserPreferences,
    normalize_https_remote_origin,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[cfg(feature = "tauri")]
pub const REMOTE_URL_STORAGE_KEY: &str = "cofestory-remote-url";
pub const THEME_STORAGE_KEY: &str = "color-scheme";
pub const DEFAULT_SCORE_SYSTEM_STORAGE_KEY: &str = "cofestory-default-score-system";

#[cfg(feature = "tauri")]
#[derive(Serialize)]
struct EmptyArgs {}

/// `GET /api/revision` response body.
#[derive(Deserialize)]
struct RevisionDto {
    revision: u64,
}

/// Runtime transport selected by compile-time feature flag and optional remote NAS override.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiMode {
    #[cfg(not(feature = "tauri"))]
    WebRelative,
    /// Remote NAS override; only the desktop app constructs it.
    #[cfg_attr(not(feature = "tauri"), allow(dead_code))]
    RemoteHttp(String),
    #[cfg(feature = "tauri")]
    TauriLocal,
}

impl ApiMode {
    pub fn file_slug(&self) -> &'static str {
        match self {
            #[cfg(not(feature = "tauri"))]
            Self::WebRelative => "web",
            Self::RemoteHttp(_) => "remote",
            #[cfg(feature = "tauri")]
            Self::TauriLocal => "local",
        }
    }
}

/// Dual-mode API client used by all Leptos components.
#[derive(Debug, Clone)]
pub struct ApiClient {
    mode: ApiMode,
}

impl Default for ApiClient {
    fn default() -> Self {
        Self::from_stored_config()
    }
}

impl ApiClient {
    /// Initializes the client for the compiled transport.
    ///
    /// The desktop app honors a persisted remote URL and otherwise uses local IPC. The web build is
    /// served by the very server it talks to, so it always uses same-origin requests and ignores
    /// any stale remote URL left in `localStorage`.
    pub fn from_stored_config() -> Self {
        #[cfg(feature = "tauri")]
        {
            Self {
                mode: read_remote_url().map_or(ApiMode::TauriLocal, ApiMode::RemoteHttp),
            }
        }
        #[cfg(not(feature = "tauri"))]
        {
            Self {
                mode: ApiMode::WebRelative,
            }
        }
    }

    pub fn mode(&self) -> &ApiMode {
        &self.mode
    }

    pub async fn health(&self) -> Result<HealthStatus, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_get("/api/health").await,
            ApiMode::RemoteHttp(base) => http_get(&join_url(base, "/api/health")).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("health_check", &EmptyArgs {}).await,
        }
    }

    /// Monotonic DB revision, bumped on every data change including external (MCP/sync) writes.
    pub async fn get_db_revision(&self) -> Result<u64, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_get::<RevisionDto>("/api/revision")
                .await
                .map(|dto| dto.revision),
            ApiMode::RemoteHttp(base) => http_get::<RevisionDto>(&join_url(base, "/api/revision"))
                .await
                .map(|dto| dto.revision),
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("get_db_revision", &EmptyArgs {}).await,
        }
    }

    /// Server-Sent Events URL for revision changes, or `None` when the transport is local IPC.
    pub fn events_url(&self) -> Option<String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => Some("/api/events".to_string()),
            ApiMode::RemoteHttp(base) => Some(join_url(base, "/api/events")),
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => None,
        }
    }

    pub async fn list_recipes(&self) -> Result<Vec<Recipe>, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_get("/api/recipes").await,
            ApiMode::RemoteHttp(base) => http_get(&join_url(base, "/api/recipes")).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("list_recipes", &EmptyArgs {}).await,
        }
    }

    pub async fn create_recipe(&self, req: &CreateRecipeRequest) -> Result<Recipe, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_post("/api/recipes", req).await,
            ApiMode::RemoteHttp(base) => http_post(&join_url(base, "/api/recipes"), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    req: &'a CreateRecipeRequest,
                }
                tauri_invoke("create_recipe", &Args { req }).await
            }
        }
    }

    pub async fn update_recipe(
        &self,
        id: Uuid,
        req: &UpdateRecipeRequest,
    ) -> Result<Recipe, String> {
        let path = format!("/api/recipes/{id}");
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_put(&path, req).await,
            ApiMode::RemoteHttp(base) => http_put(&join_url(base, &path), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    id: Uuid,
                    req: &'a UpdateRecipeRequest,
                }
                tauri_invoke("update_recipe", &Args { id, req }).await
            }
        }
    }

    pub async fn delete_recipe(&self, id: Uuid) -> Result<(), String> {
        let path = format!("/api/recipes/{id}");
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_delete(&path).await,
            ApiMode::RemoteHttp(base) => http_delete(&join_url(base, &path)).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args {
                    id: Uuid,
                }
                tauri_invoke("delete_recipe", &Args { id }).await
            }
        }
    }

    pub async fn list_notes(&self, filter: &NoteFilter) -> Result<Vec<CuppingNote>, String> {
        let path = build_notes_query_path(filter);
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_get(&path).await,
            ApiMode::RemoteHttp(base) => http_get(&join_url(base, &path)).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    filter: &'a NoteFilter,
                }
                tauri_invoke("list_cupping_notes", &Args { filter }).await
            }
        }
    }

    pub async fn create_note(&self, req: &CreateCuppingNoteRequest) -> Result<CuppingNote, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_post("/api/notes", req).await,
            ApiMode::RemoteHttp(base) => http_post(&join_url(base, "/api/notes"), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    req: &'a CreateCuppingNoteRequest,
                }
                tauri_invoke("create_cupping_note", &Args { req }).await
            }
        }
    }

    pub async fn update_note(
        &self,
        id: Uuid,
        req: &UpdateCuppingNoteRequest,
    ) -> Result<CuppingNote, String> {
        let path = format!("/api/notes/{id}");
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_put(&path, req).await,
            ApiMode::RemoteHttp(base) => http_put(&join_url(base, &path), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    id: Uuid,
                    req: &'a UpdateCuppingNoteRequest,
                }
                tauri_invoke("update_cupping_note", &Args { id, req }).await
            }
        }
    }

    pub async fn delete_note(&self, id: Uuid) -> Result<(), String> {
        let path = format!("/api/notes/{id}");
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_delete(&path).await,
            ApiMode::RemoteHttp(base) => http_delete(&join_url(base, &path)).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args {
                    id: Uuid,
                }
                tauri_invoke("delete_cupping_note", &Args { id }).await
            }
        }
    }

    pub async fn list_equipment(
        &self,
        kind: Option<EquipmentKind>,
    ) -> Result<Vec<EquipmentItem>, String> {
        let path = match kind {
            Some(k) => format!("/api/equipment?kind={}", k.as_str()),
            None => "/api/equipment".to_string(),
        };
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_get(&path).await,
            ApiMode::RemoteHttp(base) => http_get(&join_url(base, &path)).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args {
                    kind: Option<EquipmentKind>,
                }
                tauri_invoke("list_equipment", &Args { kind }).await
            }
        }
    }

    pub async fn create_equipment(
        &self,
        req: &CreateEquipmentRequest,
    ) -> Result<EquipmentItem, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_post("/api/equipment", req).await,
            ApiMode::RemoteHttp(base) => http_post(&join_url(base, "/api/equipment"), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    req: &'a CreateEquipmentRequest,
                }
                tauri_invoke("create_equipment", &Args { req }).await
            }
        }
    }

    pub async fn update_equipment(
        &self,
        id: Uuid,
        req: &UpdateEquipmentRequest,
    ) -> Result<EquipmentItem, String> {
        let path = format!("/api/equipment/{id}");
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_put(&path, req).await,
            ApiMode::RemoteHttp(base) => http_put(&join_url(base, &path), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    id: Uuid,
                    req: &'a UpdateEquipmentRequest,
                }
                tauri_invoke("update_equipment", &Args { id, req }).await
            }
        }
    }

    pub async fn delete_equipment(&self, id: Uuid) -> Result<(), String> {
        let path = format!("/api/equipment/{id}");
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_delete(&path).await,
            ApiMode::RemoteHttp(base) => http_delete(&join_url(base, &path)).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args {
                    id: Uuid,
                }
                tauri_invoke("delete_equipment", &Args { id }).await
            }
        }
    }

    pub async fn list_beans(&self) -> Result<Vec<Bean>, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_get("/api/beans").await,
            ApiMode::RemoteHttp(base) => http_get(&join_url(base, "/api/beans")).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("list_beans", &EmptyArgs {}).await,
        }
    }

    pub async fn create_bean(&self, req: &CreateBeanRequest) -> Result<Bean, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_post("/api/beans", req).await,
            ApiMode::RemoteHttp(base) => http_post(&join_url(base, "/api/beans"), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    req: &'a CreateBeanRequest,
                }
                tauri_invoke("create_bean", &Args { req }).await
            }
        }
    }

    pub async fn update_bean(&self, id: Uuid, req: &UpdateBeanRequest) -> Result<Bean, String> {
        let path = format!("/api/beans/{id}");
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_put(&path, req).await,
            ApiMode::RemoteHttp(base) => http_put(&join_url(base, &path), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    id: Uuid,
                    req: &'a UpdateBeanRequest,
                }
                tauri_invoke("update_bean", &Args { id, req }).await
            }
        }
    }

    pub async fn delete_bean(&self, id: Uuid) -> Result<(), String> {
        let path = format!("/api/beans/{id}");
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_delete(&path).await,
            ApiMode::RemoteHttp(base) => http_delete(&join_url(base, &path)).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args {
                    id: Uuid,
                }
                tauri_invoke("delete_bean", &Args { id }).await
            }
        }
    }

    pub async fn list_roasteries(&self) -> Result<Vec<Roastery>, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_get("/api/roasteries").await,
            ApiMode::RemoteHttp(base) => http_get(&join_url(base, "/api/roasteries")).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("list_roasteries", &EmptyArgs {}).await,
        }
    }

    pub async fn update_roastery(
        &self,
        id: Uuid,
        req: &UpdateRoasteryRequest,
    ) -> Result<Roastery, String> {
        let path = format!("/api/roasteries/{id}");
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_put(&path, req).await,
            ApiMode::RemoteHttp(base) => http_put(&join_url(base, &path), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    id: Uuid,
                    req: &'a UpdateRoasteryRequest,
                }
                tauri_invoke("update_roastery", &Args { id, req }).await
            }
        }
    }

    pub async fn delete_roastery(&self, id: Uuid) -> Result<(), String> {
        let path = format!("/api/roasteries/{id}");
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_delete(&path).await,
            ApiMode::RemoteHttp(base) => http_delete(&join_url(base, &path)).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args {
                    id: Uuid,
                }
                tauri_invoke("delete_roastery", &Args { id }).await
            }
        }
    }

    pub async fn export_database(&self) -> Result<SyncSnapshot, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_get("/api/db/export").await,
            ApiMode::RemoteHttp(base) => http_get(&join_url(base, "/api/db/export")).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("export_database", &EmptyArgs {}).await,
        }
    }

    pub async fn import_database(
        &self,
        req: &DbImportRequest,
    ) -> Result<DbImportResultDto, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_post("/api/db/import", req).await,
            ApiMode::RemoteHttp(base) => http_post(&join_url(base, "/api/db/import"), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    req: &'a DbImportRequest,
                }
                tauri_invoke("import_database", &Args { req }).await
            }
        }
    }

    pub async fn run_sync(&self, config: &CloudBackendConfig) -> Result<SyncResultDto, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_post("/api/sync/run", config).await,
            ApiMode::RemoteHttp(base) => http_post(&join_url(base, "/api/sync/run"), config).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    config: &'a CloudBackendConfig,
                }
                tauri_invoke("run_cloud_sync", &Args { config }).await
            }
        }
    }

    pub async fn run_configured_sync(&self) -> Result<SyncResultDto, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_post("/api/sync/trigger", &serde_json::json!({})).await,
            ApiMode::RemoteHttp(base) => {
                http_post(&join_url(base, "/api/sync/trigger"), &serde_json::json!({})).await
            }
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("run_configured_sync", &EmptyArgs {}).await,
        }
    }

    pub async fn get_sync_overview(&self) -> Result<SyncOverviewDto, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_get("/api/sync/overview").await,
            ApiMode::RemoteHttp(base) => http_get(&join_url(base, "/api/sync/overview")).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("get_sync_overview", &EmptyArgs {}).await,
        }
    }

    pub async fn update_sync_settings(
        &self,
        req: &UpdateSyncSettingsRequest,
    ) -> Result<SyncOverviewDto, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_put("/api/sync/settings", req).await,
            ApiMode::RemoteHttp(base) => http_put(&join_url(base, "/api/sync/settings"), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    req: &'a UpdateSyncSettingsRequest,
                }
                tauri_invoke("update_sync_settings", &Args { req }).await
            }
        }
    }

    pub async fn save_google_credentials(
        &self,
        req: &SaveGoogleCredentialsRequest,
    ) -> Result<GoogleDriveAuthStatus, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_post("/api/sync/google/credentials", req).await,
            ApiMode::RemoteHttp(base) => {
                http_post(&join_url(base, "/api/sync/google/credentials"), req).await
            }
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    req: &'a SaveGoogleCredentialsRequest,
                }
                tauri_invoke("save_google_credentials", &Args { req }).await
            }
        }
    }

    pub async fn delete_google_credentials(&self) -> Result<GoogleDriveAuthStatus, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_delete_json("/api/sync/google/credentials").await,
            ApiMode::RemoteHttp(base) => {
                http_delete_json(&join_url(base, "/api/sync/google/credentials")).await
            }
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("delete_google_credentials", &EmptyArgs {}).await,
        }
    }

    pub async fn connect_google_drive(&self) -> Result<SyncOverviewDto, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => {
                http_post("/api/sync/google/connect", &serde_json::json!({})).await
            }
            ApiMode::RemoteHttp(base) => {
                http_post(
                    &join_url(base, "/api/sync/google/connect"),
                    &serde_json::json!({}),
                )
                .await
            }
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("connect_google_drive", &EmptyArgs {}).await,
        }
    }

    pub async fn disconnect_google_drive(&self) -> Result<SyncOverviewDto, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => {
                http_post("/api/sync/google/disconnect", &serde_json::json!({})).await
            }
            ApiMode::RemoteHttp(base) => {
                http_post(
                    &join_url(base, "/api/sync/google/disconnect"),
                    &serde_json::json!({}),
                )
                .await
            }
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("disconnect_google_drive", &EmptyArgs {}).await,
        }
    }

    pub async fn approve_quota_override(
        &self,
        req: &QuotaOverrideRequest,
    ) -> Result<SyncOverviewDto, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_post("/api/sync/quota/override", req).await,
            ApiMode::RemoteHttp(base) => {
                http_post(&join_url(base, "/api/sync/quota/override"), req).await
            }
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    req: &'a QuotaOverrideRequest,
                }
                tauri_invoke("approve_quota_override", &Args { req }).await
            }
        }
    }

    pub async fn get_user_preferences(&self) -> Result<UserPreferences, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_get("/api/preferences").await,
            ApiMode::RemoteHttp(base) => http_get(&join_url(base, "/api/preferences")).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("get_user_preferences", &EmptyArgs {}).await,
        }
    }

    pub async fn save_user_preferences(
        &self,
        prefs: &UserPreferences,
    ) -> Result<UserPreferences, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_put("/api/preferences", prefs).await,
            ApiMode::RemoteHttp(base) => http_put(&join_url(base, "/api/preferences"), prefs).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    prefs: &'a UserPreferences,
                }
                tauri_invoke("save_user_preferences", &Args { prefs }).await
            }
        }
    }

    pub async fn get_ai_config(&self) -> Result<AiConfigDto, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_get("/api/ai/config").await,
            ApiMode::RemoteHttp(base) => http_get(&join_url(base, "/api/ai/config")).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("get_ai_config", &EmptyArgs {}).await,
        }
    }

    pub async fn update_ai_config(
        &self,
        req: &UpdateAiConfigRequest,
    ) -> Result<AiConfigDto, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_put("/api/ai/config", req).await,
            ApiMode::RemoteHttp(base) => http_put(&join_url(base, "/api/ai/config"), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    req: &'a UpdateAiConfigRequest,
                }
                tauri_invoke("update_ai_config", &Args { req }).await
            }
        }
    }

    pub async fn delete_ai_key(&self, provider: AiProvider) -> Result<AiConfigDto, String> {
        let path = format!("/api/ai/key?provider={}", provider.as_str());
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_delete_json(&path).await,
            ApiMode::RemoteHttp(base) => http_delete_json(&join_url(base, &path)).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args {
                    provider: AiProvider,
                }
                tauri_invoke("delete_ai_key", &Args { provider }).await
            }
        }
    }

    pub async fn generate_ai_remote_token(&self) -> Result<AiTokenGenerateResponse, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => {
                http_post("/api/ai/token/generate", &serde_json::json!({})).await
            }
            ApiMode::RemoteHttp(base) => {
                http_post(
                    &join_url(base, "/api/ai/token/generate"),
                    &serde_json::json!({}),
                )
                .await
            }
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("generate_ai_remote_token", &EmptyArgs {}).await,
        }
    }

    pub async fn delete_ai_remote_token(&self) -> Result<AiConfigDto, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_delete_json("/api/ai/token").await,
            ApiMode::RemoteHttp(base) => http_delete_json(&join_url(base, "/api/ai/token")).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => tauri_invoke("delete_ai_remote_token", &EmptyArgs {}).await,
        }
    }

    pub async fn probe_local_llm(
        &self,
        req: &LocalLlmProbeRequest,
    ) -> Result<LocalLlmProbeResponse, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_post("/api/ai/local-llm/probe", req).await,
            ApiMode::RemoteHttp(base) => {
                http_post(&join_url(base, "/api/ai/local-llm/probe"), req).await
            }
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    req: &'a LocalLlmProbeRequest,
                }
                tauri_invoke("probe_local_llm", &Args { req }).await
            }
        }
    }

    pub async fn list_ai_models(&self, req: &AiModelsRequest) -> Result<AiModelsResponse, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_post("/api/ai/models", req).await,
            ApiMode::RemoteHttp(base) => http_post(&join_url(base, "/api/ai/models"), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    req: &'a AiModelsRequest,
                }
                tauri_invoke("list_ai_models", &Args { req }).await
            }
        }
    }

    pub async fn ai_chat(&self, req: &AiChatRequest) -> Result<AiChatResponse, String> {
        match &self.mode {
            #[cfg(not(feature = "tauri"))]
            ApiMode::WebRelative => http_post("/api/ai/chat", req).await,
            ApiMode::RemoteHttp(base) => http_post(&join_url(base, "/api/ai/chat"), req).await,
            #[cfg(feature = "tauri")]
            ApiMode::TauriLocal => {
                #[derive(Serialize)]
                struct Args<'a> {
                    req: &'a AiChatRequest,
                }
                tauri_invoke("ai_chat", &Args { req }).await
            }
        }
    }
}

/// Derives the displayed HTTPS origin for external AI clients and flags whether TLS setup is still needed.
pub fn derive_https_remote_origin(
    client: &ApiClient,
    saved_url: Option<&str>,
    env_public_url: Option<&str>,
) -> (String, bool) {
    if let Some(raw) = saved_url
        && let Ok(norm) = normalize_https_remote_origin(raw)
    {
        return (norm, false);
    }
    if let Some(raw) = env_public_url
        && let Ok(norm) = normalize_https_remote_origin(raw)
    {
        return (norm, false);
    }
    if let ApiMode::RemoteHttp(base) = client.mode()
        && let Ok(norm) = normalize_https_remote_origin(base)
    {
        return (norm, false);
    }
    #[cfg(target_arch = "wasm32")]
    if let Some(loc_origin) = web_sys::window().and_then(|w| w.location().origin().ok())
        && let Ok(norm) = normalize_https_remote_origin(&loc_origin)
    {
        return (norm, false);
    }
    (
        "https://your-cofestory-domain.example.com".to_string(),
        true,
    )
}

/// Derives the PC client MCP endpoint URL, preferring an explicit Remote NAS override,
/// then the server/desktop runtime URL, then `window.location.origin`, and finally loopback.
pub fn derive_pc_mcp_url(
    client: &ApiClient,
    runtime_url: Option<&str>,
    fallback_port: &str,
) -> String {
    if let ApiMode::RemoteHttp(base) = client.mode() {
        return format!("{}/mcp", base.trim_end_matches('/'));
    }
    if let Some(url) = runtime_url.map(str::trim).filter(|s| !s.is_empty()) {
        return url.to_string();
    }
    #[cfg(target_arch = "wasm32")]
    if let Some(origin) = web_sys::window().and_then(|w| w.location().origin().ok()) {
        let trimmed = origin.trim().trim_end_matches('/');
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("http://") || lower.starts_with("https://") {
            return format!("{trimmed}/mcp");
        }
    }
    format!("http://127.0.0.1:{}/mcp", fallback_port.trim())
}

/// Copies text to the system clipboard with a safe textarea fallback for WebView environments.
pub async fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::{JsCast, JsValue};
        use wasm_bindgen_futures::JsFuture;

        let window =
            web_sys::window().ok_or_else(|| "Window 객체를 찾을 수 없습니다.".to_string())?;

        // Modern async Clipboard API
        if let Ok(nav) = js_sys::Reflect::get(&window, &JsValue::from_str("navigator"))
            && let Ok(clip) = js_sys::Reflect::get(&nav, &JsValue::from_str("clipboard"))
            && let Ok(write_fn_val) = js_sys::Reflect::get(&clip, &JsValue::from_str("writeText"))
            && let Ok(write_fn) = write_fn_val.dyn_into::<js_sys::Function>()
            && let Ok(promise_val) = write_fn.call1(&clip, &JsValue::from_str(text))
            && let Ok(promise) = promise_val.dyn_into::<js_sys::Promise>()
            && JsFuture::from(promise).await.is_ok()
        {
            return Ok(());
        }

        // Safe fallback via temporary textarea
        let doc = window
            .document()
            .ok_or_else(|| "Document 객체를 찾을 수 없습니다.".to_string())?;
        let body = doc
            .body()
            .ok_or_else(|| "Document body를 찾을 수 없습니다.".to_string())?;
        let el = doc
            .create_element("textarea")
            .map_err(|_| "복사 임시 요소를 생성할 수 없습니다.".to_string())?;
        let ta = el
            .dyn_into::<web_sys::HtmlTextAreaElement>()
            .map_err(|_| "textarea 변환 실패".to_string())?;
        ta.set_value(text);
        let _ = ta.style().set_property("position", "fixed");
        let _ = ta.style().set_property("opacity", "0");
        let _ = body.append_child(&ta);
        ta.select();
        let copied = js_sys::Reflect::get(&doc, &JsValue::from_str("execCommand"))
            .ok()
            .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
            .and_then(|f| f.call1(&doc, &JsValue::from_str("copy")).ok())
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let _ = body.remove_child(&ta);
        if copied {
            Ok(())
        } else {
            Err("클립보드 복사에 실패했습니다. 텍스트를 직접 선택해 복사해 주세요.".to_string())
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = text;
        Err("Clipboard copy is only available on wasm32 targets.".to_string())
    }
}

fn join_url(base: &str, path: &str) -> String {
    format!("{}{path}", base.trim_end_matches('/'))
}

fn build_notes_query_path(filter: &NoteFilter) -> String {
    let mut params = Vec::new();
    if let Some(id) = filter.recipe_id {
        params.push(format!("recipe_id={id}"));
    }
    if let Some(roast) = filter.roast_level {
        params.push(format!("roast_level={}", roast.as_str()));
    }
    for (k, val) in [
        ("q", &filter.q),
        ("bean_q", &filter.bean_q),
        ("roastery_q", &filter.roastery_q),
        ("tasting_q", &filter.tasting_q),
        ("consumed_from", &filter.consumed_from),
        ("consumed_to", &filter.consumed_to),
        ("created_from", &filter.created_from),
        ("created_to", &filter.created_to),
    ] {
        if let Some(v) = val.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            params.push(format!("{k}={}", encode_query_component(v)));
        }
    }
    params.push(format!("sort_by={}", filter.sort_by.as_str()));
    format!("/api/notes?{}", params.join("&"))
}

fn encode_query_component(input: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::encode_uri_component(input)
            .as_string()
            .unwrap_or_else(|| input.to_string())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        input.replace(' ', "%20")
    }
}

#[cfg(target_arch = "wasm32")]
fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

#[cfg(feature = "tauri")]
pub fn read_remote_url() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let raw = local_storage()?.get_item(REMOTE_URL_STORAGE_KEY).ok()??;
        let trimmed = raw.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

pub fn read_theme_preference() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let stored = local_storage()
            .and_then(|s| s.get_item(THEME_STORAGE_KEY).ok().flatten())
            .unwrap_or_default();
        match stored.as_str() {
            "light" | "dark" => stored,
            _ => "system".to_string(),
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        "system".to_string()
    }
}

pub fn apply_theme_preference(pref: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        let meta_val = match pref {
            "light" => "light",
            "dark" => "dark",
            _ => "light dark",
        };
        if let Some(doc) = web_sys::window().and_then(|w| w.document())
            && let Ok(Some(meta)) = doc.query_selector("meta[name=\"color-scheme\"]")
        {
            let _ = meta.set_attribute("content", meta_val);
        }
        if let Some(storage) = local_storage() {
            match pref {
                "light" | "dark" => {
                    let _ = storage.set_item(THEME_STORAGE_KEY, pref);
                }
                _ => {
                    let _ = storage.remove_item(THEME_STORAGE_KEY);
                }
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = pref;
    }
}

pub fn read_default_score_system() -> ScoreSystem {
    #[cfg(target_arch = "wasm32")]
    {
        local_storage()
            .and_then(|s| s.get_item(DEFAULT_SCORE_SYSTEM_STORAGE_KEY).ok().flatten())
            .and_then(|raw| raw.parse::<ScoreSystem>().ok())
            .unwrap_or(ScoreSystem::Standard)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        ScoreSystem::Standard
    }
}

pub fn write_default_score_system(system: ScoreSystem) {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(storage) = local_storage() {
            let _ = storage.set_item(DEFAULT_SCORE_SYSTEM_STORAGE_KEY, system.as_str());
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = system;
    }
}

/// Opens an external `http://` or `https://` URL using native shell open in Tauri
/// or `window.open` in standard browsers.
pub async fn open_external_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        return Err("허용되지 않은 URL 형식입니다. (http/https만 지원)".to_string());
    }

    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        #[derive(Serialize)]
        struct UrlArgs<'a> {
            url: &'a str,
        }
        tauri_invoke::<_, ()>("open_external_url", &UrlArgs { url: trimmed }).await
    }
    #[cfg(all(not(feature = "tauri"), target_arch = "wasm32"))]
    {
        let window =
            web_sys::window().ok_or_else(|| "Window 객체를 찾을 수 없습니다.".to_string())?;
        window
            .open_with_url_and_target_and_features(trimmed, "_blank", "noopener,noreferrer")
            .map_err(|_| "외부 링크를 열 수 없습니다.".to_string())?;
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = trimmed;
        Err("External URL open is only available on wasm32 targets.".to_string())
    }
}

#[cfg(target_arch = "wasm32")]
async fn http_get<T: serde::de::DeserializeOwned>(url: &str) -> Result<T, String> {
    let resp = gloo_net::http::Request::get(url)
        .send()
        .await
        .map_err(|e| format!("네트워크 요청 실패: {e}"))?;
    parse_response(resp).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn http_get<T: serde::de::DeserializeOwned>(_url: &str) -> Result<T, String> {
    Err("HTTP client is only available on wasm32 targets.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn http_post<B: Serialize, T: serde::de::DeserializeOwned>(
    url: &str,
    body: &B,
) -> Result<T, String> {
    let resp = gloo_net::http::Request::post(url)
        .json(body)
        .map_err(|e| format!("요청 직렬화 실패: {e}"))?
        .send()
        .await
        .map_err(|e| format!("네트워크 요청 실패: {e}"))?;
    parse_response(resp).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn http_post<B: Serialize, T: serde::de::DeserializeOwned>(
    _url: &str,
    _body: &B,
) -> Result<T, String> {
    Err("HTTP client is only available on wasm32 targets.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn http_put<B: Serialize, T: serde::de::DeserializeOwned>(
    url: &str,
    body: &B,
) -> Result<T, String> {
    let resp = gloo_net::http::Request::put(url)
        .json(body)
        .map_err(|e| format!("요청 직렬화 실패: {e}"))?
        .send()
        .await
        .map_err(|e| format!("네트워크 요청 실패: {e}"))?;
    parse_response(resp).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn http_put<B: Serialize, T: serde::de::DeserializeOwned>(
    _url: &str,
    _body: &B,
) -> Result<T, String> {
    Err("HTTP client is only available on wasm32 targets.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn http_delete(url: &str) -> Result<(), String> {
    let resp = gloo_net::http::Request::delete(url)
        .send()
        .await
        .map_err(|e| format!("네트워크 요청 실패: {e}"))?;
    if !resp.ok() {
        let text = resp.text().await.unwrap_or_default();
        return Err(extract_error_message(resp.status(), &text));
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn http_delete(_url: &str) -> Result<(), String> {
    Err("HTTP client is only available on wasm32 targets.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn http_delete_json<T: serde::de::DeserializeOwned>(url: &str) -> Result<T, String> {
    let resp = gloo_net::http::Request::delete(url)
        .send()
        .await
        .map_err(|e| format!("네트워크 요청 실패: {e}"))?;
    parse_response(resp).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn http_delete_json<T: serde::de::DeserializeOwned>(_url: &str) -> Result<T, String> {
    Err("HTTP client is only available on wasm32 targets.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn parse_response<T: serde::de::DeserializeOwned>(
    resp: gloo_net::http::Response,
) -> Result<T, String> {
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| format!("응답 읽기 실패: {e}"))?;
    if !resp.ok() {
        return Err(extract_error_message(status, &text));
    }
    serde_json::from_str::<T>(&text).map_err(|e| format!("응답 파싱 실패: {e}"))
}

#[cfg(target_arch = "wasm32")]
fn extract_error_message(status: u16, body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(body)
        && let Some(msg) = val.get("error").and_then(|v| v.as_str())
    {
        return msg.to_string();
    }
    format!("요청 오류 (HTTP {status})")
}

#[cfg(all(feature = "tauri", target_arch = "wasm32"))]
async fn tauri_invoke<A: Serialize, T: serde::de::DeserializeOwned>(
    cmd: &str,
    args: &A,
) -> Result<T, String> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::JsValue;

    let window = web_sys::window().ok_or_else(|| "Window 객체를 찾을 수 없습니다.".to_string())?;
    let internals = js_sys::Reflect::get(&window, &JsValue::from_str("__TAURI_INTERNALS__"))
        .map_err(|_| "Tauri 런타임이 감지되지 않았습니다.".to_string())?;
    let invoke_val = js_sys::Reflect::get(&internals, &JsValue::from_str("invoke"))
        .map_err(|_| "Tauri invoke 함수를 찾을 수 없습니다.".to_string())?;
    let invoke_fn = invoke_val
        .dyn_into::<js_sys::Function>()
        .map_err(|_| "Tauri invoke가 함수가 아닙니다.".to_string())?;

    let args_json = serde_json::to_string(args).map_err(|e| e.to_string())?;
    let js_args = js_sys::JSON::parse(&args_json).map_err(|_| "IPC 인자 변환 실패".to_string())?;

    let promise_val = invoke_fn
        .call2(&internals, &JsValue::from_str(cmd), &js_args)
        .map_err(|e| format!("Tauri IPC 호출 실패: {e:?}"))?;
    let promise = promise_val
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| "Tauri IPC 반환값이 Promise가 아닙니다.".to_string())?;
    let result = wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(|e| format!("Tauri IPC 오류: {e:?}"))?;
    let json_str = js_sys::JSON::stringify(&result)
        .map_err(|_| "Tauri IPC 응답 직렬화 실패".to_string())?
        .as_string()
        .unwrap_or_else(|| "null".to_string());
    serde_json::from_str::<T>(&json_str).map_err(|e| format!("Tauri IPC 응답 파싱 실패: {e}"))
}

/// Outcome of saving an exported JSON backup file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveJsonOutcome {
    /// Saved to a user-selected path (Tauri native Save dialog) or chosen file name (Web File System Access API).
    Saved(String),
    /// Saved via browser `<a download>` fallback when a native Save dialog is unavailable.
    #[cfg(not(feature = "tauri"))]
    Downloaded(String),
    /// User cancelled the Save File dialog.
    Cancelled,
}

/// Saves an exported JSON backup allowing the user to pick the destination path/file.
///
/// - In Tauri desktop app mode, opens the OS native Save File dialog via `save_exported_json`.
/// - In web browser mode, uses the File System Access API (`window.showSaveFilePicker`) when
///   available and falls back to `<a download>` otherwise.
pub async fn save_json_file(
    default_filename: &str,
    json_text: &str,
) -> Result<SaveJsonOutcome, String> {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct SaveExportedJsonArgs<'a> {
            default_filename: &'a str,
            contents: &'a str,
        }
        let saved: Option<String> = tauri_invoke(
            "save_exported_json",
            &SaveExportedJsonArgs {
                default_filename,
                contents: json_text,
            },
        )
        .await?;
        Ok(match saved {
            Some(path) => SaveJsonOutcome::Saved(path),
            None => SaveJsonOutcome::Cancelled,
        })
    }
    #[cfg(all(not(feature = "tauri"), target_arch = "wasm32"))]
    {
        if let Some(outcome) = try_show_save_file_picker(default_filename, json_text).await? {
            return Ok(outcome);
        }
        trigger_json_download(default_filename, json_text)?;
        Ok(SaveJsonOutcome::Downloaded(default_filename.to_string()))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (default_filename, json_text);
        Err("File save is only available on wasm32 targets.".to_string())
    }
}

#[cfg(all(not(feature = "tauri"), target_arch = "wasm32"))]
async fn try_show_save_file_picker(
    default_filename: &str,
    json_text: &str,
) -> Result<Option<SaveJsonOutcome>, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    let Some(window) = web_sys::window() else {
        return Ok(None);
    };
    let Ok(picker_val) = js_sys::Reflect::get(&window, &JsValue::from_str("showSaveFilePicker"))
    else {
        return Ok(None);
    };
    let Ok(picker_fn) = picker_val.dyn_into::<js_sys::Function>() else {
        return Ok(None);
    };

    let opts = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &opts,
        &JsValue::from_str("suggestedName"),
        &JsValue::from_str(default_filename),
    );
    let filter_obj = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &filter_obj,
        &JsValue::from_str("description"),
        &JsValue::from_str("JSON 백업 파일"),
    );
    let accept_obj = js_sys::Object::new();
    let exts = js_sys::Array::of1(&JsValue::from_str(".json"));
    let _ = js_sys::Reflect::set(&accept_obj, &JsValue::from_str("application/json"), &exts);
    let _ = js_sys::Reflect::set(&filter_obj, &JsValue::from_str("accept"), &accept_obj);
    let types = js_sys::Array::of1(&filter_obj);
    let _ = js_sys::Reflect::set(&opts, &JsValue::from_str("types"), &types);

    let promise_val = match picker_fn.call1(&window, &opts) {
        Ok(val) => val,
        Err(err) => {
            if is_abort_error(&err) {
                return Ok(Some(SaveJsonOutcome::Cancelled));
            }
            return Ok(None);
        }
    };
    let Ok(promise) = promise_val.dyn_into::<js_sys::Promise>() else {
        return Ok(None);
    };
    let handle = match JsFuture::from(promise).await {
        Ok(h) => h,
        Err(err) => {
            if is_abort_error(&err) {
                return Ok(Some(SaveJsonOutcome::Cancelled));
            }
            return Ok(None);
        }
    };

    let chosen_name = js_sys::Reflect::get(&handle, &JsValue::from_str("name"))
        .ok()
        .and_then(|v| v.as_string())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default_filename.to_string());

    let create_writable_fn = js_sys::Reflect::get(&handle, &JsValue::from_str("createWritable"))
        .map_err(|_| "파일 쓰기 스트림을 열 수 없습니다.".to_string())?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| "createWritable API를 사용할 수 없습니다.".to_string())?;
    let writable_promise = create_writable_fn
        .call0(&handle)
        .map_err(|e| format!("파일 쓰기 스트림 생성 실패: {e:?}"))?
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| "createWritable 반환값이 Promise가 아닙니다.".to_string())?;
    let writable = JsFuture::from(writable_promise)
        .await
        .map_err(|e| format!("파일 쓰기 준비 실패: {e:?}"))?;

    let write_fn = js_sys::Reflect::get(&writable, &JsValue::from_str("write"))
        .map_err(|_| "파일 쓰기 함수를 찾을 수 없습니다.".to_string())?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| "파일 write API를 사용할 수 없습니다.".to_string())?;
    let write_promise = write_fn
        .call1(&writable, &JsValue::from_str(json_text))
        .map_err(|e| format!("파일 쓰기 실패: {e:?}"))?
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| "write 반환값이 Promise가 아닙니다.".to_string())?;
    JsFuture::from(write_promise)
        .await
        .map_err(|e| format!("파일 쓰기 실패: {e:?}"))?;

    let close_fn = js_sys::Reflect::get(&writable, &JsValue::from_str("close"))
        .map_err(|_| "파일 닫기 함수를 찾을 수 없습니다.".to_string())?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| "파일 close API를 사용할 수 없습니다.".to_string())?;
    let close_promise = close_fn
        .call0(&writable)
        .map_err(|e| format!("파일 닫기 실패: {e:?}"))?
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| "close 반환값이 Promise가 아닙니다.".to_string())?;
    JsFuture::from(close_promise)
        .await
        .map_err(|e| format!("파일 저장 완료 처리 실패: {e:?}"))?;

    Ok(Some(SaveJsonOutcome::Saved(chosen_name)))
}

#[cfg(all(not(feature = "tauri"), target_arch = "wasm32"))]
fn is_abort_error(err: &wasm_bindgen::JsValue) -> bool {
    js_sys::Reflect::get(err, &wasm_bindgen::JsValue::from_str("name"))
        .ok()
        .and_then(|v| v.as_string())
        .is_some_and(|name| name == "AbortError")
}

#[cfg(all(not(feature = "tauri"), target_arch = "wasm32"))]
fn trigger_json_download(filename: &str, json_text: &str) -> Result<(), String> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::JsValue;

    let window = web_sys::window().ok_or_else(|| "Window 객체를 찾을 수 없습니다.".to_string())?;
    let document = window
        .document()
        .ok_or_else(|| "Document 객체를 찾을 수 없습니다.".to_string())?;
    let body = document
        .body()
        .ok_or_else(|| "Document body를 찾을 수 없습니다.".to_string())?;

    let parts = js_sys::Array::of1(&JsValue::from_str(json_text));
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type("application/json;charset=utf-8");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &bag)
        .map_err(|e| format!("백업 파일 생성 실패: {e:?}"))?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|e| format!("다운로드 URL 생성 실패: {e:?}"))?;

    let el = document
        .create_element("a")
        .map_err(|e| format!("다운로드 링크 생성 실패: {e:?}"))?;
    let anchor = el
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|_| "다운로드 링크 변환 실패".to_string())?;
    anchor.set_href(&url);
    anchor.set_download(filename);
    let _ = anchor.style().set_property("display", "none");
    let _ = body.append_child(&anchor);
    anchor.click();
    let _ = body.remove_child(&anchor);

    let url_for_revoke = url;
    leptos::task::spawn_local(async move {
        gloo_timers::future::TimeoutFuture::new(10_000).await;
        let _ = web_sys::Url::revoke_object_url(&url_for_revoke);
    });
    Ok(())
}

#[cfg(all(feature = "tauri", not(target_arch = "wasm32")))]
async fn tauri_invoke<A: Serialize, T: serde::de::DeserializeOwned>(
    _cmd: &str,
    _args: &A,
) -> Result<T, String> {
    Err("Tauri IPC client is only available on wasm32 targets.".to_string())
}
