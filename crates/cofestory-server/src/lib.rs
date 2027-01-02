pub mod error;
pub mod routes;
pub mod tls;

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::header::HeaderName;
use axum::routing::{delete, get, post, put};
use cofestory_storage::{
    AiProviderEndpoints, AiService, MemorySecretStore, SqliteRepository, SyncManager,
};
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::routes::AppState;

/// Runtime serving mode for `cofestory-server`, selected via `COFESTORY_SERVER_MODE`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ServerMode {
    /// Serves both the embedded Leptos WASM Web UI and `/api/*` REST endpoints.
    #[default]
    Web,
    /// API-only headless server for native desktop/mobile apps (disables Web UI routes).
    Api,
}

impl ServerMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Api => "api",
        }
    }

    /// Reads `COFESTORY_SERVER_MODE` from the environment (defaults to [`Self::Web`]).
    pub fn from_env() -> Result<Self, String> {
        match std::env::var("COFESTORY_SERVER_MODE") {
            Ok(raw) => raw.parse(),
            Err(std::env::VarError::NotPresent) => Ok(Self::Web),
            Err(err) => Err(format!("Failed to read COFESTORY_SERVER_MODE: {err}")),
        }
    }
}

impl fmt::Display for ServerMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ServerMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "web" | "web_server" | "webserver" | "full" => Ok(Self::Web),
            "api" | "app" | "api_only" | "api-only" | "headless" => Ok(Self::Api),
            other => Err(format!(
                "Invalid COFESTORY_SERVER_MODE '{other}'. Expected 'web' or 'api' (alias: 'app')."
            )),
        }
    }
}

/// Constructs the Axum router with an in-memory secret store (for tests and ephemeral use).
pub fn build_router(repo: Arc<SqliteRepository>) -> Router {
    let sync = Arc::new(SyncManager::new(
        Arc::clone(&repo),
        Arc::new(MemorySecretStore::new()),
    ));
    build_router_with_options(repo, sync, ServerMode::Web)
}

/// Constructs the Axum router in default [`ServerMode::Web`] mode with REST API and embedded WASM UI.
pub fn build_router_with_sync(repo: Arc<SqliteRepository>, sync: Arc<SyncManager>) -> Router {
    build_router_with_options(repo, sync, ServerMode::Web)
}

/// Security, TLS, and runtime metadata options for the Axum server.
#[derive(Debug, Clone, Default)]
pub struct ServerSecurityOptions {
    pub api_token: Option<String>,
    pub tls_enabled: bool,
    pub public_url: Option<String>,
    pub allow_insecure_remote_mcp: bool,
    pub db_path_display: String,
    pub listen_port: u16,
}

/// Constructs the Axum router with explicit [`ServerMode`] (`web` or `api`).
pub fn build_router_with_options(
    repo: Arc<SqliteRepository>,
    sync: Arc<SyncManager>,
    server_mode: ServerMode,
) -> Router {
    let ai = Arc::new(AiService::new(
        Arc::clone(&repo),
        Arc::new(MemorySecretStore::new()),
        AiProviderEndpoints::default(),
    ));
    let api_token = std::env::var("COFESTORY_API_TOKEN")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    build_router_with_security(
        repo,
        sync,
        ai,
        server_mode,
        ServerSecurityOptions {
            api_token,
            db_path_display: "./data/cofestory.db".to_string(),
            listen_port: 3000,
            ..ServerSecurityOptions::default()
        },
    )
}

/// Constructs the Axum router with full AI, MCP, OpenAPI, Bearer auth, and HTTPS options.
pub fn build_router_with_security(
    repo: Arc<SqliteRepository>,
    sync: Arc<SyncManager>,
    ai: Arc<AiService>,
    server_mode: ServerMode,
    security: ServerSecurityOptions,
) -> Router {
    let (revision_tx, _) = tokio::sync::broadcast::channel(64);
    let state = AppState {
        repo,
        sync,
        ai,
        server_mode,
        api_token_env: security.api_token,
        tls_enabled: security.tls_enabled,
        public_url: security.public_url,
        allow_insecure_remote_mcp: security.allow_insecure_remote_mcp,
        db_path_display: security.db_path_display,
        listen_port: security.listen_port,
        revision_tx,
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any)
        .expose_headers([HeaderName::from_static("mcp-session-id")]);

    let router = Router::new()
        .route("/api/health", get(routes::health))
        .route("/api/revision", get(routes::get_db_revision))
        .route("/api/events", get(routes::db_events_sse))
        .route(
            "/api/recipes",
            get(routes::list_recipes).post(routes::create_recipe),
        )
        .route(
            "/api/recipes/{id}",
            get(routes::get_recipe)
                .put(routes::update_recipe)
                .delete(routes::delete_recipe),
        )
        .route(
            "/api/notes",
            get(routes::list_notes).post(routes::create_note),
        )
        .route(
            "/api/notes/{id}",
            get(routes::get_note)
                .put(routes::update_note)
                .delete(routes::delete_note),
        )
        .route(
            "/api/equipment",
            get(routes::list_equipment).post(routes::create_equipment),
        )
        .route(
            "/api/equipment/{id}",
            put(routes::update_equipment).delete(routes::delete_equipment),
        )
        .route(
            "/api/beans",
            get(routes::list_beans).post(routes::create_bean),
        )
        .route(
            "/api/beans/{id}",
            put(routes::update_bean).delete(routes::delete_bean),
        )
        .route(
            "/api/roasteries",
            get(routes::list_roasteries).post(routes::create_roastery),
        )
        .route(
            "/api/roasteries/{id}",
            put(routes::update_roastery).delete(routes::delete_roastery),
        )
        .route("/api/db/export", get(routes::export_database))
        .route("/api/db/import", post(routes::import_database))
        .route("/api/sync/export", get(routes::export_sync))
        .route("/api/sync/run", post(routes::run_sync))
        .route("/api/sync/trigger", post(routes::run_configured_sync))
        .route("/api/sync/overview", get(routes::get_sync_overview))
        .route("/api/sync/settings", put(routes::update_sync_settings))
        .route("/api/sync/cloud-folders", get(routes::detect_cloud_folders))
        .route("/api/sync/secret", delete(routes::delete_sync_secret))
        .route(
            "/api/sync/quota/override",
            post(routes::approve_quota_override),
        )
        .route(
            "/api/preferences",
            get(routes::get_user_preferences).put(routes::save_user_preferences),
        )
        // In-app AI assistant & settings management
        .route(
            "/api/ai/config",
            get(routes::get_ai_config).put(routes::update_ai_config),
        )
        .route("/api/ai/key", delete(routes::delete_ai_key))
        .route(
            "/api/ai/token/generate",
            post(routes::generate_ai_remote_token),
        )
        .route("/api/ai/token", delete(routes::delete_ai_remote_token))
        .route("/api/ai/local-llm/probe", post(routes::probe_local_llm))
        .route("/api/ai/models", post(routes::list_ai_models))
        .route("/api/ai/chat", post(routes::ai_chat))
        // Streamable HTTP MCP endpoint + OpenAPI 3.1.0 spec
        .route(
            "/mcp",
            post(routes::mcp_handler)
                .get(routes::mcp_get_handler)
                .delete(routes::mcp_delete_handler),
        )
        .route("/api/openapi.json", get(routes::openapi_spec))
        // AI-scoped REST API (HTTPS + Bearer + read_only, NO DELETE)
        .route(
            "/api/ai/v1/recipes",
            get(routes::ai_v1_list_recipes).post(routes::ai_v1_create_recipe),
        )
        .route(
            "/api/ai/v1/recipes/{id}",
            get(routes::ai_v1_get_recipe).put(routes::ai_v1_update_recipe),
        )
        .route(
            "/api/ai/v1/beans",
            get(routes::ai_v1_list_beans).post(routes::ai_v1_create_bean),
        )
        .route(
            "/api/ai/v1/beans/{id}",
            get(routes::ai_v1_get_bean).put(routes::ai_v1_update_bean),
        )
        .route(
            "/api/ai/v1/equipment",
            get(routes::ai_v1_list_equipment).post(routes::ai_v1_create_equipment),
        )
        .route(
            "/api/ai/v1/equipment/{id}",
            put(routes::ai_v1_update_equipment),
        )
        .route(
            "/api/ai/v1/notes",
            get(routes::ai_v1_list_notes).post(routes::ai_v1_create_note),
        )
        .route(
            "/api/ai/v1/notes/{id}",
            get(routes::ai_v1_get_note).put(routes::ai_v1_update_note),
        )
        .route("/api/ai/v1/roasteries", get(routes::ai_v1_list_roasteries));
    let router = match server_mode {
        ServerMode::Web => router.fallback(routes::static_handler),
        ServerMode::Api => router.fallback(routes::api_only_fallback),
    };

    router
        // Allow up to 64 MiB JSON payloads so DB backups and lossless bean images never hit Axum's 2 MiB default limit.
        .layer(DefaultBodyLimit::max(64 * 1024 * 1024))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use cofestory_core::{
        AdditiveTiming, Bean, BrewStyle, CloudBackendConfig, CloudConnectionMode,
        CreateBeanRequest, CreateCuppingNoteRequest, CreateRecipeRequest, CuppingNote,
        CuppingScores, EquipmentItem, GrindSpec, PourStep, Recipe, RecipeAdditive, RecipeCategory,
        RoastLevel, SyncOverviewDto, SyncResultDto, SyncTriggerMode, UpdateSyncSettingsRequest,
    };
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn test_app() -> Router {
        let repo = Arc::new(SqliteRepository::connect_in_memory().await.unwrap());
        build_router(repo)
    }

    async fn read_json<T: serde::de::DeserializeOwned>(res: axum::response::Response) -> T {
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    fn simple_pour(step_order: u8, water_g: f64, interval_sec: u32) -> PourStep {
        PourStep {
            step_order,
            water_g,
            interval_sec,
            agitate: false,
            agitation_note: None,
            switch_state: None,
            switch_open_after_sec: None,
            water_temp_c: None,
            flow_rate_g_per_sec: None,
            pour_method: None,
        }
    }

    #[tokio::test]
    async fn api_health_recipes_equipment_beans_notes_and_sync_end_to_end() {
        let app = test_app().await;

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        // Create recipe without grinder/filter (optional)
        let good_req = CreateRecipeRequest {
            name: "V60 4:6".to_string(),
            grinder: None,
            dripper: "Hario V60".to_string(),
            filter: Some("Cafec Abaca".to_string()),
            brew_style: BrewStyle::Hot,
            recipe_category: RecipeCategory::Filter,
            additives: Vec::new(),
            ice_g: None,
            is_switch_dripper: false,
            grind: GrindSpec {
                min_setting: Some("22".to_string()),
                max_setting: Some("26".to_string()),
                min_micron: Some(600),
                max_micron: Some(750),
            },
            water_temp_min_c: Some(90.0),
            water_temp_max_c: Some(93.0),
            ref_coffee_g: 16.0,
            ref_yield_g: Some(208.0),
            ref_yield_max_g: None,
            total_time_min_sec: Some(150),
            total_time_max_sec: Some(170),
            pours: vec![simple_pour(1, 45.0, 45), simple_pour(2, 195.0, 0)],
            description: None,
            water_recommendation: None,
            memo: None,
        };
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/recipes")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&good_req).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        let recipe: Recipe = read_json(res).await;

        // Verify creating a recipe does NOT auto-save equipment
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/equipment")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let equipment: Vec<EquipmentItem> = read_json(res).await;
        assert!(equipment.is_empty());
        assert_eq!(recipe.total_time_min_sec, Some(150));
        assert_eq!(recipe.total_time_max_sec, Some(170));
        assert_eq!(recipe.pours[1].interval_sec, 105);

        // Create bean
        let bean_req = CreateBeanRequest {
            name: "Ethiopia Worka".to_string(),
            roastery: Some("Coffee Lab".to_string()),
            roast_date: Some("2026-12-20".to_string()),
            roast_level: Some(RoastLevel::MediumLight),
            ..CreateBeanRequest::default()
        };
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/beans")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&bean_req).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        let bean: Bean = read_json(res).await;

        // Create cupping note
        let note_req = CreateCuppingNoteRequest {
            recipe_id: recipe.id,
            brewed_at: None,
            consumed_date: Some("2026-12-24".to_string()),
            bean_id: Some(bean.id),
            bean_name: bean.name.clone(),
            roastery: bean.roastery.clone(),
            roast_date: bean.roast_date.clone(),
            roast_level: RoastLevel::MediumLight,
            actual_grinder: Some("Comandante C40".to_string()),
            actual_filter: None,
            grinder_setting: "23 clicks".to_string(),
            actual_micron: Some(660),
            water_temp_c: 92.0,
            total_time_sec: Some(155),
            actual_coffee_g: 16.1,
            actual_water_g: 241.0,
            actual_yield_g: Some(208.0),
            tds_percent: None,
            scores: CuppingScores {
                aroma: 4.0,
                acidity: 4.5,
                sweetness: 4.0,
                bitterness: 2.0,
                body: 3.5,
                overall_score: 89.0,
                ..CuppingScores::default()
            },
            tasting_notes: Some("Floral".to_string()),
            cupping_memo: Some("Clean cup".to_string()),
        };
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/notes")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&note_req).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        let note: CuppingNote = read_json(res).await;
        assert_eq!(note.scores.overall_score, 89.0);
        assert_eq!(note.actual_yield_g, Some(208.0));

        // LocalFs sync via HTTP endpoint
        let sync_dir = tempfile::tempdir().unwrap();
        let sync_cfg = CloudBackendConfig::LocalFs {
            root: sync_dir.path().to_string_lossy().to_string(),
        };
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sync/run")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&sync_cfg).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let sync_result: SyncResultDto = read_json(res).await;
        assert_eq!(sync_result.report.recipes_total, 1);
        assert_eq!(sync_result.report.notes_total, 1);
        assert_eq!(sync_result.report.beans_total, 1);
        assert_eq!(sync_result.report.equipment_total, 1);
        assert_eq!(sync_result.report.roasteries_total, 1);
    }

    #[tokio::test]
    async fn api_db_export_and_import_supports_large_payloads_and_both_modes() {
        let app = test_app().await;

        // Seed a >3 MB lossless bean image to verify the 64 MiB body limit works end-to-end.
        let large_img = format!("data:image/png;base64,{}", "A".repeat(3_200_000));
        let bean_req = CreateBeanRequest {
            name: "Large Image Bean".to_string(),
            roastery: Some("Test Roaster".to_string()),
            image_data_url: Some(large_img.clone()),
            ..CreateBeanRequest::default()
        };
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/beans")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&bean_req).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);

        // Export from API
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/db/export")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let exported: cofestory_core::SyncSnapshot = read_json(res).await;
        assert_eq!(exported.beans.len(), 1);
        assert_eq!(
            exported.beans[0].image_data_url.as_deref(),
            Some(large_img.as_str())
        );

        // Import into a fresh server app via Merge then Replace
        let target_app = test_app().await;
        let merge_req = cofestory_core::DbImportRequest {
            mode: cofestory_core::DbImportMode::Merge,
            snapshot: exported.clone(),
        };
        let res = target_app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/db/import")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&merge_req).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let merged_dto: cofestory_core::DbImportResultDto = read_json(res).await;
        assert_eq!(merged_dto.mode, cofestory_core::DbImportMode::Merge);
        assert_eq!(merged_dto.counts.beans, 1);

        // Replace with empty snapshot clears data
        let replace_req = cofestory_core::DbImportRequest {
            mode: cofestory_core::DbImportMode::Replace,
            snapshot: cofestory_core::SyncSnapshot::empty(chrono::Utc::now()),
        };
        let res = target_app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/db/import")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&replace_req).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let replaced_dto: cofestory_core::DbImportResultDto = read_json(res).await;
        assert_eq!(replaced_dto.mode, cofestory_core::DbImportMode::Replace);
        assert_eq!(replaced_dto.counts.beans, 0);
    }

    #[test]
    fn server_mode_parsing_accepts_web_and_api_aliases_and_rejects_invalid() {
        for raw in ["", "web", "WEB", "web_server", "webserver", "full"] {
            assert_eq!(raw.parse::<ServerMode>().unwrap(), ServerMode::Web);
        }
        for raw in ["api", "API", "app", "api_only", "api-only", "headless"] {
            assert_eq!(raw.parse::<ServerMode>().unwrap(), ServerMode::Api);
        }
        assert!("bogus".parse::<ServerMode>().is_err());
    }

    #[tokio::test]
    async fn server_web_mode_serves_ui_and_reports_web_health() {
        let app = test_app().await;

        let res = app
            .clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let ct = res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert!(ct.starts_with("text/html"), "expected HTML, got {ct}");

        let res = app
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let health: cofestory_core::HealthStatus = read_json(res).await;
        assert_eq!(health.mode, "web");
    }

    #[tokio::test]
    async fn server_api_mode_disables_web_ui_while_serving_app_api() {
        let repo = Arc::new(SqliteRepository::connect_in_memory().await.unwrap());
        let sync = Arc::new(SyncManager::new(
            Arc::clone(&repo),
            Arc::new(MemorySecretStore::new()),
        ));
        let app = build_router_with_options(repo, sync, ServerMode::Api);

        for path in ["/", "/recipes"] {
            let res = app
                .clone()
                .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::NOT_FOUND);
            let body: serde_json::Value = read_json(res).await;
            assert_eq!(body.get("mode").and_then(|v| v.as_str()), Some("api"));
        }

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let health: cofestory_core::HealthStatus = read_json(res).await;
        assert_eq!(health.mode, "api");

        for api_path in ["/api/recipes", "/api/db/export"] {
            let res = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(api_path)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::OK);
        }
    }

    #[tokio::test]
    async fn api_user_preferences_round_trip() {
        let app = test_app().await;

        let mut prefs = cofestory_core::UserPreferences::default();
        prefs.bean_fields.crop_lot_id = true;
        prefs.bean_filter.search_q = "ethiopia".to_string();
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/preferences")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&prefs).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        let res = app
            .oneshot(
                Request::builder()
                    .uri("/api/preferences")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let loaded: cofestory_core::UserPreferences = read_json(res).await;
        assert!(loaded.bean_fields.crop_lot_id);
        assert_eq!(loaded.bean_filter.search_q, "ethiopia");
    }

    #[tokio::test]
    async fn api_mcp_https_bearer_read_only_and_ai_v1_rest() {
        let repo = Arc::new(SqliteRepository::connect_in_memory().await.unwrap());
        let secrets = Arc::new(MemorySecretStore::new());
        let sync = Arc::new(SyncManager::new(Arc::clone(&repo), secrets.clone()));
        let ai = Arc::new(AiService::new(
            Arc::clone(&repo),
            secrets,
            AiProviderEndpoints::default(),
        ));
        let app = build_router_with_security(
            repo,
            sync,
            ai,
            ServerMode::Web,
            ServerSecurityOptions {
                api_token: None,
                tls_enabled: false,
                public_url: Some("https://coffee.example.com".to_string()),
                allow_insecure_remote_mcp: false,
                db_path_display: ":memory:".to_string(),
                listen_port: 3000,
            },
        );

        // 1. Remote non-HTTPS request to /mcp is rejected with 426
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/mcp")
                    .header(header::HOST, "coffee.example.com")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&serde_json::json!({
                            "jsonrpc": "2.0", "id": 1, "method": "ping"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UPGRADE_REQUIRED);

        // 2. Generate remote Bearer token via /api/ai/token/generate
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/ai/token/generate")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let generated: cofestory_core::AiTokenGenerateResponse = read_json(res).await;
        assert!(generated.token.starts_with("cofestory_"));
        assert!(generated.config.runtime.has_remote_api_token);

        // 3. Remote HTTPS /mcp without Bearer token returns 401
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/mcp")
                    .header(header::HOST, "coffee.example.com")
                    .header("x-forwarded-proto", "https")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&serde_json::json!({
                            "jsonrpc": "2.0", "id": 1, "method": "ping"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

        // 4. Remote HTTPS /mcp with valid Bearer token succeeds & sets Mcp-Session-Id + HSTS
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/mcp")
                    .header(header::HOST, "coffee.example.com")
                    .header("x-forwarded-proto", "https")
                    .header(header::AUTHORIZATION, format!("Bearer {}", generated.token))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&serde_json::json!({
                            "jsonrpc": "2.0", "id": 1, "method": "initialize",
                            "params": { "protocolVersion": "2025-03-26" }
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert!(res.headers().get("mcp-session-id").is_some());
        assert!(
            res.headers()
                .get(header::STRICT_TRANSPORT_SECURITY)
                .is_some()
        );

        // 5. GET /mcp -> 405, DELETE /mcp -> 204
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/mcp")
                    .header(header::HOST, "coffee.example.com")
                    .header("x-forwarded-proto", "https")
                    .header(header::AUTHORIZATION, format!("Bearer {}", generated.token))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::METHOD_NOT_ALLOWED);

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/mcp")
                    .header(header::HOST, "coffee.example.com")
                    .header("x-forwarded-proto", "https")
                    .header(header::AUTHORIZATION, format!("Bearer {}", generated.token))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NO_CONTENT);

        // 6. Enable read_only via /api/ai/config and confirm /api/ai/v1 POST is 403 and DELETE is 405
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/ai/config")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&cofestory_core::UpdateAiConfigRequest {
                            read_only: Some(true),
                            ..Default::default()
                        })
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/ai/v1/equipment")
                    .header(header::AUTHORIZATION, format!("Bearer {}", generated.token))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&serde_json::json!({
                            "kind": "dripper", "name": "Blocked"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/ai/v1/recipes/{}", uuid::Uuid::new_v4()))
                    .header(header::AUTHORIZATION, format!("Bearer {}", generated.token))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::METHOD_NOT_ALLOWED);

        // 7. OpenAPI spec reflects public HTTPS URL, bearerAuth, and read_only
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/api/openapi.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let spec: serde_json::Value = read_json(res).await;
        assert_eq!(spec["servers"][0]["url"], "https://coffee.example.com");
        assert!(spec["components"]["securitySchemes"]["bearerAuth"].is_object());
        assert!(spec["paths"]["/api/ai/v1/recipes"].get("post").is_none());
    }

    #[test]
    fn host_classification_allows_local_and_private_networks_only() {
        for allowed in [
            "localhost",
            "localhost:3000",
            "sub.localhost",
            "127.0.0.1:3000",
            "[::1]:3000",
            "192.168.0.10:3000",
            "10.0.0.5:3000",
            "172.16.0.1:3000",
            "172.31.255.254:3000",
            "169.254.1.2:3000",
            "100.64.1.2:3000",
            "[fd12::1]:3000",
            "[fe80::1%eth0]:3000",
            "[::ffff:192.168.1.5]:3000",
            "nas:3000",
            "my-nas.local:3000",
            "home.lan",
            "server.home.arpa",
            "app.internal",
            "box.localdomain",
        ] {
            assert!(
                routes::is_local_or_private_host_str(allowed),
                "expected allowed local/private host: {allowed}"
            );
        }

        for rejected in [
            "coffee.example.com",
            "coffee.example.com:3000",
            "203.0.113.10:3000",
            "8.8.8.8:3000",
            "172.15.0.1:3000",
            "172.32.0.1:3000",
            "100.63.0.1:3000",
            "100.128.0.1:3000",
            "[2001:db8::1]:3000",
            "",
        ] {
            assert!(
                !routes::is_local_or_private_host_str(rejected),
                "expected rejected public/invalid host: {rejected}"
            );
        }
    }

    #[tokio::test]
    async fn api_mcp_allows_lan_private_http_and_reflects_nas_host() {
        let repo = Arc::new(SqliteRepository::connect_in_memory().await.unwrap());
        let secrets = Arc::new(MemorySecretStore::new());
        let sync = Arc::new(SyncManager::new(
            Arc::clone(&repo),
            Arc::clone(&secrets) as Arc<dyn cofestory_storage::SecretStore>,
        ));
        let ai = Arc::new(AiService::new(
            Arc::clone(&repo),
            secrets,
            AiProviderEndpoints::default(),
        ));
        let app = build_router_with_security(
            repo,
            sync,
            ai,
            ServerMode::Web,
            ServerSecurityOptions {
                api_token: None,
                tls_enabled: false,
                public_url: None,
                allow_insecure_remote_mcp: false,
                db_path_display: ":memory:".to_string(),
                listen_port: 3000,
            },
        );

        // Private LAN IPs and local hostnames succeed over HTTP for /mcp and /api/ai/v1/*
        for host in [
            "192.168.0.10:3000",
            "10.0.0.5:3000",
            "172.16.1.2:3000",
            "my-nas.local:3000",
            "nas:3000",
            "[fd12::1]:3000",
        ] {
            let res = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/mcp")
                        .header(header::HOST, host)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(
                            serde_json::to_vec(&serde_json::json!({
                                "jsonrpc": "2.0", "id": 1, "method": "initialize",
                                "params": { "protocolVersion": "2025-03-26" }
                            }))
                            .unwrap(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::OK, "POST /mcp failed for {host}");

            let res = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/api/ai/v1/recipes")
                        .header(header::HOST, host)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                res.status(),
                StatusCode::OK,
                "GET /api/ai/v1/recipes failed for {host}"
            );
        }

        // Public hosts over HTTP remain blocked with 426 Upgrade Required
        for host in ["coffee.example.com", "203.0.113.10:3000"] {
            let res = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/mcp")
                        .header(header::HOST, host)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(
                            serde_json::to_vec(&serde_json::json!({
                                "jsonrpc": "2.0", "id": 1, "method": "ping"
                            }))
                            .unwrap(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                res.status(),
                StatusCode::UPGRADE_REQUIRED,
                "expected 426 for public host {host}"
            );
        }

        // /api/ai/config reflects the actual NAS/LAN Host header
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/ai/config")
                    .header(header::HOST, "192.168.0.10:3000")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let cfg: cofestory_core::AiConfigDto = read_json(res).await;
        assert_eq!(
            cfg.runtime.local_mcp_url.as_deref(),
            Some("http://192.168.0.10:3000/mcp")
        );

        // /api/openapi.json uses http:// for LAN host when public_url is absent
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/openapi.json")
                    .header(header::HOST, "192.168.0.10:3000")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let spec: serde_json::Value = read_json(res).await;
        assert_eq!(spec["servers"][0]["url"], "http://192.168.0.10:3000");

        // Bearer token enforcement still applies on LAN HTTP when configured
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/ai/token/generate")
                    .header(header::HOST, "192.168.0.10:3000")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let generated: cofestory_core::AiTokenGenerateResponse = read_json(res).await;

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/mcp")
                    .header(header::HOST, "192.168.0.10:3000")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&serde_json::json!({
                            "jsonrpc": "2.0", "id": 1, "method": "ping"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/mcp")
                    .header(header::HOST, "192.168.0.10:3000")
                    .header(header::AUTHORIZATION, format!("Bearer {}", generated.token))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&serde_json::json!({
                            "jsonrpc": "2.0", "id": 1, "method": "ping"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }

    async fn get(app: &Router, uri: &str) -> axum::response::Response {
        app.clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    fn bean_req(name: &str) -> CreateBeanRequest {
        CreateBeanRequest {
            name: name.to_string(),
            ..CreateBeanRequest::default()
        }
    }

    async fn next_revision_event(body: &mut Body) -> u64 {
        let frame = tokio::time::timeout(std::time::Duration::from_secs(10), body.frame())
            .await
            .expect("timed out waiting for SSE event")
            .unwrap()
            .unwrap();
        let text = String::from_utf8(frame.into_data().unwrap().to_vec()).unwrap();
        assert!(text.contains("event: revision"), "{text}");
        let data = text.lines().find_map(|l| l.strip_prefix("data: ")).unwrap();
        data.parse().unwrap()
    }

    #[tokio::test]
    async fn sse_streams_initial_api_and_external_revisions() {
        use cofestory_storage::StorageRepository;

        let repo = Arc::new(SqliteRepository::connect_in_memory().await.unwrap());
        let app = build_router(Arc::clone(&repo));

        let res = get(&app, "/api/revision").await;
        assert_eq!(res.status(), StatusCode::OK);
        let current = read_json::<serde_json::Value>(res).await["revision"]
            .as_u64()
            .unwrap();

        let res = get(&app, "/api/events").await;
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(
            res.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/event-stream"
        );
        let mut body = res.into_body();
        assert_eq!(next_revision_event(&mut body).await, current);

        // A write through the API is pushed.
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/beans")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&bean_req("Api")).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        let after_api = next_revision_event(&mut body).await;
        assert!(after_api > current);

        // A write that bypasses the API (like `--mcp` stdio) is found by polling.
        repo.create_bean(bean_req("External")).await.unwrap();
        assert!(next_revision_event(&mut body).await > after_api);
    }

    #[tokio::test]
    async fn ai_v1_beans_support_archive_number_lookup() {
        use cofestory_storage::StorageRepository;

        let repo = Arc::new(SqliteRepository::connect_in_memory().await.unwrap());
        let one = repo.create_bean(bean_req("One")).await.unwrap();
        let two = repo.create_bean(bean_req("Two")).await.unwrap();
        let app = build_router(repo);

        for id in ["1".to_string(), "%231".to_string(), one.id.to_string()] {
            let res = get(&app, &format!("/api/ai/v1/beans/{id}")).await;
            assert_eq!(res.status(), StatusCode::OK, "{id}");
            assert_eq!(read_json::<Bean>(res).await, one);
        }
        for (id, status) in [
            ("99", StatusCode::NOT_FOUND),
            (
                "00000000-0000-0000-0000-000000000000",
                StatusCode::NOT_FOUND,
            ),
            ("not-an-id", StatusCode::BAD_REQUEST),
        ] {
            let res = get(&app, &format!("/api/ai/v1/beans/{id}")).await;
            assert_eq!(res.status(), status, "{id}");
        }

        let res = get(&app, "/api/ai/v1/beans?archive_number=2").await;
        assert_eq!(read_json::<Vec<Bean>>(res).await, vec![two]);
        let res = get(&app, "/api/ai/v1/beans").await;
        assert_eq!(read_json::<Vec<Bean>>(res).await.len(), 2);
    }

    async fn send_json(
        app: &Router,
        method: &str,
        uri: &str,
        body: &impl serde::Serialize,
    ) -> axum::response::Response {
        app.clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(body).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    async fn delete_secret(app: &Router, provider: &str) -> axum::response::Response {
        app.clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/sync/secret?provider={provider}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    fn backend_settings(config: &CloudBackendConfig) -> UpdateSyncSettingsRequest {
        UpdateSyncSettingsRequest {
            backend_config: Some(Some(config.clone())),
            ..UpdateSyncSettingsRequest::default()
        }
    }

    #[tokio::test]
    async fn api_sync_cloud_folders_returns_provider_arrays() {
        let app = test_app().await;

        let res = get(&app, "/api/sync/cloud-folders").await;
        assert_eq!(res.status(), StatusCode::OK);
        let folders: serde_json::Value = read_json(res).await;
        for provider in ["google_drive", "one_drive", "dropbox"] {
            let paths = folders[provider].as_array().unwrap();
            assert!(paths.iter().all(serde_json::Value::is_string), "{provider}");
        }
    }

    #[tokio::test]
    async fn api_sync_settings_update_trigger_mode() {
        let app = test_app().await;

        let res = get(&app, "/api/sync/overview").await;
        assert_eq!(res.status(), StatusCode::OK);
        let overview: SyncOverviewDto = read_json(res).await;
        assert_eq!(overview.settings.trigger_mode, SyncTriggerMode::Manual);

        let req = UpdateSyncSettingsRequest {
            trigger_mode: Some(SyncTriggerMode::OnExit),
            ..UpdateSyncSettingsRequest::default()
        };
        let res = send_json(&app, "PUT", "/api/sync/settings", &req).await;
        assert_eq!(res.status(), StatusCode::OK);
        let updated: SyncOverviewDto = read_json(res).await;
        assert_eq!(updated.settings.trigger_mode, SyncTriggerMode::OnExit);
    }

    #[tokio::test]
    async fn api_sync_google_drive_synced_folder_end_to_end() {
        let source = test_app().await;
        let res = send_json(&source, "POST", "/api/beans", &bean_req("Synced Bean")).await;
        assert_eq!(res.status(), StatusCode::CREATED);
        let bean: Bean = read_json(res).await;

        let dir = tempfile::tempdir().unwrap();
        let config = CloudBackendConfig::GoogleDrive {
            mode: CloudConnectionMode::SyncedFolder,
            root: dir.path().to_string_lossy().to_string(),
            api_key: String::new(),
        };
        let res = send_json(
            &source,
            "PUT",
            "/api/sync/settings",
            &backend_settings(&config),
        )
        .await;
        assert_eq!(res.status(), StatusCode::OK);
        let overview: SyncOverviewDto = read_json(res).await;
        assert_eq!(
            overview.settings.active_provider.as_deref(),
            Some("google_drive")
        );
        assert!(!overview.secrets.has_google_drive_key);

        let res = send_json(&source, "POST", "/api/sync/run", &config).await;
        assert_eq!(res.status(), StatusCode::OK);
        let result: SyncResultDto = read_json(res).await;
        assert_eq!(result.report.beans_total, 1);
        assert!(dir.path().join(cofestory_storage::SNAPSHOT_PATH).is_file());

        // A second device pulls the data using only its saved settings.
        let target = test_app().await;
        let res = send_json(
            &target,
            "PUT",
            "/api/sync/settings",
            &backend_settings(&config),
        )
        .await;
        assert_eq!(res.status(), StatusCode::OK);
        let res = send_json(&target, "POST", "/api/sync/trigger", &()).await;
        assert_eq!(res.status(), StatusCode::OK);
        let beans: Vec<Bean> = read_json(get(&target, "/api/beans").await).await;
        assert_eq!(beans.len(), 1);
        assert_eq!(beans[0].id, bean.id);
    }

    #[tokio::test]
    async fn api_sync_api_key_is_stored_without_leaking_and_can_be_deleted() {
        let app = test_app().await;
        let secret = "test-never-leak-secret-placeholder";
        let config = CloudBackendConfig::GoogleDrive {
            mode: CloudConnectionMode::ApiKey,
            root: "/CofeStory".to_string(),
            api_key: secret.to_string(),
        };

        let res = send_json(
            &app,
            "PUT",
            "/api/sync/settings",
            &backend_settings(&config),
        )
        .await;
        assert_eq!(res.status(), StatusCode::OK);
        let updated = res.into_body().collect().await.unwrap().to_bytes();
        let res = get(&app, "/api/sync/overview").await;
        assert_eq!(res.status(), StatusCode::OK);
        let fetched = res.into_body().collect().await.unwrap().to_bytes();
        for raw in [updated, fetched] {
            assert!(!String::from_utf8_lossy(&raw).contains(secret));
            let overview: SyncOverviewDto = serde_json::from_slice(&raw).unwrap();
            assert!(overview.secrets.has_google_drive_key);
        }

        let res = delete_secret(&app, "google_drive").await;
        assert_eq!(res.status(), StatusCode::OK);
        let cleared: SyncOverviewDto = read_json(res).await;
        assert!(!cleared.secrets.has_google_drive_key);
        let overview: SyncOverviewDto = read_json(get(&app, "/api/sync/overview").await).await;
        assert!(!overview.secrets.has_google_drive_key);
    }

    #[tokio::test]
    async fn api_sync_configuration_errors_are_bad_requests() {
        let app = test_app().await;

        let res = send_json(&app, "POST", "/api/sync/trigger", &()).await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        let res = delete_secret(&app, "unknown").await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn api_variation_recipe_round_trip() {
        let app = test_app().await;
        let additive = RecipeAdditive {
            name: "우유".to_string(),
            amount: 120.0,
            unit: "ml".to_string(),
            temp_c: Some(60.0),
            timing: AdditiveTiming::AfterBrew,
            note: Some("스팀".to_string()),
        };
        let req = CreateRecipeRequest {
            name: "Cafe au Lait".to_string(),
            grinder: None,
            dripper: "Hario V60".to_string(),
            filter: None,
            brew_style: BrewStyle::Hot,
            recipe_category: RecipeCategory::Variation,
            additives: vec![additive.clone()],
            ice_g: None,
            is_switch_dripper: false,
            grind: GrindSpec::default(),
            water_temp_min_c: Some(92.0),
            water_temp_max_c: None,
            ref_coffee_g: 20.0,
            ref_yield_g: None,
            ref_yield_max_g: None,
            total_time_min_sec: None,
            total_time_max_sec: None,
            pours: vec![simple_pour(1, 200.0, 0)],
            description: None,
            water_recommendation: None,
            memo: None,
        };

        let res = send_json(&app, "POST", "/api/recipes", &req).await;
        assert_eq!(res.status(), StatusCode::CREATED);
        let created: Recipe = read_json(res).await;
        assert_eq!(created.recipe_category, RecipeCategory::Variation);
        assert_eq!(created.additives, vec![additive]);

        let res = get(&app, &format!("/api/recipes/{}", created.id)).await;
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(read_json::<Recipe>(res).await, created);
    }
}
