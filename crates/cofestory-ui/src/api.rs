use cofestory_core::{
    Bean, CloudBackendConfig, CreateBeanRequest, CreateCuppingNoteRequest, CreateEquipmentRequest,
    CreateRecipeRequest, CuppingNote, DbImportRequest, DbImportResultDto, EquipmentItem,
    EquipmentKind, GoogleDriveAuthStatus, HealthStatus, NoteFilter, QuotaOverrideRequest, Recipe,
    Roastery, SaveGoogleCredentialsRequest, ScoreSystem, SyncOverviewDto, SyncResultDto,
    SyncSnapshot, UpdateBeanRequest, UpdateCuppingNoteRequest, UpdateEquipmentRequest,
    UpdateRecipeRequest, UpdateRoasteryRequest, UpdateSyncSettingsRequest,
};
use serde::Serialize;
use uuid::Uuid;

pub const REMOTE_URL_STORAGE_KEY: &str = "cofestory-remote-url";
pub const THEME_STORAGE_KEY: &str = "color-scheme";
pub const DEFAULT_SCORE_SYSTEM_STORAGE_KEY: &str = "cofestory-default-score-system";

#[cfg(feature = "tauri")]
#[derive(Serialize)]
struct EmptyArgs {}

/// Runtime transport selected by compile-time feature flag and optional remote NAS override.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiMode {
    #[cfg(not(feature = "tauri"))]
    WebRelative,
    RemoteHttp(String),
    #[cfg(feature = "tauri")]
    TauriLocal,
}

impl ApiMode {
    pub fn label(&self) -> String {
        match self {
            #[cfg(not(feature = "tauri"))]
            Self::WebRelative => "Web Server (HTTP)".to_string(),
            Self::RemoteHttp(url) => format!("Remote NAS ({url})"),
            #[cfg(feature = "tauri")]
            Self::TauriLocal => "Standalone App (Tauri IPC)".to_string(),
        }
    }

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
    /// Initializes the client using compile-time feature flags and any persisted remote URL.
    pub fn from_stored_config() -> Self {
        if let Some(url) = read_remote_url() {
            return Self {
                mode: ApiMode::RemoteHttp(url),
            };
        }

        #[cfg(feature = "tauri")]
        {
            Self {
                mode: ApiMode::TauriLocal,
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

pub fn write_remote_url(url: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(storage) = local_storage() {
            let trimmed = url.trim().trim_end_matches('/');
            if trimmed.is_empty() {
                let _ = storage.remove_item(REMOTE_URL_STORAGE_KEY);
            } else {
                let _ = storage.set_item(REMOTE_URL_STORAGE_KEY, trimmed);
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = url;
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

#[cfg(target_arch = "wasm32")]
pub fn trigger_json_download(filename: &str, json_text: &str) -> Result<(), String> {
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

#[cfg(not(target_arch = "wasm32"))]
pub fn trigger_json_download(_filename: &str, _json_text: &str) -> Result<(), String> {
    Err("File download is only available on wasm32 targets.".to_string())
}

#[cfg(all(feature = "tauri", not(target_arch = "wasm32")))]
async fn tauri_invoke<A: Serialize, T: serde::de::DeserializeOwned>(
    _cmd: &str,
    _args: &A,
) -> Result<T, String> {
    Err("Tauri IPC client is only available on wasm32 targets.".to_string())
}
