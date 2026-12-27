pub mod error;
pub mod routes;

use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post, put};
use cofestory_storage::{GoogleOAuthEndpoints, MemorySecretStore, SqliteRepository, SyncManager};
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::routes::AppState;

/// Constructs the Axum router with an in-memory secret store (for tests and ephemeral use).
pub fn build_router(repo: Arc<SqliteRepository>) -> Router {
    let sync = Arc::new(SyncManager::new(
        Arc::clone(&repo),
        Arc::new(MemorySecretStore::new()),
        GoogleOAuthEndpoints::default(),
    ));
    build_router_with_sync(repo, sync)
}

/// Constructs the Axum router with REST API endpoints, sync manager, and embedded WASM static fallback.
pub fn build_router_with_sync(repo: Arc<SqliteRepository>, sync: Arc<SyncManager>) -> Router {
    let state = AppState { repo, sync };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/api/health", get(routes::health))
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
        .route(
            "/api/sync/google/credentials",
            post(routes::save_google_credentials).delete(routes::delete_google_credentials),
        )
        .route(
            "/api/sync/google/connect",
            post(routes::connect_google_drive),
        )
        .route(
            "/api/sync/google/disconnect",
            post(routes::disconnect_google_drive),
        )
        .route(
            "/api/sync/quota/override",
            post(routes::approve_quota_override),
        )
        .fallback(routes::static_handler)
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
        Bean, BrewStyle, CloudBackendConfig, CreateBeanRequest, CreateCuppingNoteRequest,
        CreateRecipeRequest, CuppingNote, CuppingScores, EquipmentItem, GrindSpec, PourStep,
        Recipe, RoastLevel, SyncResultDto,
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
            scores: CuppingScores {
                aroma: 4.0,
                acidity: 4.5,
                sweetness: 4.0,
                bitterness: 2.0,
                body: 3.5,
                overall_score: 89.0,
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
    async fn api_sync_settings_and_google_credentials_never_leak_secret() {
        let app = test_app().await;

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/sync/overview")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let overview: cofestory_core::SyncOverviewDto = read_json(res).await;
        assert_eq!(
            overview.settings.trigger_mode,
            cofestory_core::SyncTriggerMode::Manual
        );
        assert!(!overview.google_drive.configured);

        let update_req = cofestory_core::UpdateSyncSettingsRequest {
            trigger_mode: Some(cofestory_core::SyncTriggerMode::OnExit),
            active_provider: None,
            backend_config: None,
        };
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/sync/settings")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&update_req).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let updated: cofestory_core::SyncOverviewDto = read_json(res).await;
        assert_eq!(
            updated.settings.trigger_mode,
            cofestory_core::SyncTriggerMode::OnExit
        );

        let secret = "test-never-leak-secret-placeholder";
        let cred_req = cofestory_core::SaveGoogleCredentialsRequest {
            client_id: "test-server-client-id.example.invalid".to_string(),
            client_secret: secret.to_string(),
        };
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sync/google/credentials")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&cred_req).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let raw_bytes = res.into_body().collect().await.unwrap().to_bytes();
        let raw_str = String::from_utf8_lossy(&raw_bytes);
        assert!(!raw_str.contains(secret));
        let status: cofestory_core::GoogleDriveAuthStatus =
            serde_json::from_slice(&raw_bytes).unwrap();
        assert!(status.configured);
        assert!(status.has_client_secret);

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/sync/overview")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let raw_bytes = res.into_body().collect().await.unwrap().to_bytes();
        assert!(!String::from_utf8_lossy(&raw_bytes).contains(secret));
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
}
