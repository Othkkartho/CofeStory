pub mod error;
pub mod routes;

use std::sync::Arc;

use axum::Router;
use axum::routing::{get, post};
use cofestory_storage::SqliteRepository;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::routes::AppState;

/// Constructs the Axum router with REST API endpoints and embedded WASM static fallback.
pub fn build_router(repo: Arc<SqliteRepository>) -> Router {
    let state = AppState { repo };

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
        .route("/api/sync/export", get(routes::export_sync))
        .route("/api/sync/run", post(routes::run_sync))
        .fallback(routes::static_handler)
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
        CloudBackendConfig, CreateCuppingNoteRequest, CreateRecipeRequest, CuppingNote,
        CuppingScores, PourStep, Recipe, RoastLevel, SyncResultDto,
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

    #[tokio::test]
    async fn api_health_recipes_notes_and_sync_end_to_end() {
        let app = test_app().await;

        // Health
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

        // Validation error on empty recipe name returns 400
        let bad_req = CreateRecipeRequest {
            name: "   ".to_string(),
            grinder: "C40".to_string(),
            dripper: "V60".to_string(),
            ref_coffee_g: 16.0,
            pours: vec![PourStep {
                step_order: 1,
                water_g: 240.0,
                interval_sec: 0,
            }],
            memo: None,
        };
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/recipes")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&bad_req).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);

        // Create valid recipe
        let good_req = CreateRecipeRequest {
            name: "V60 4:6".to_string(),
            grinder: "Comandante C40".to_string(),
            dripper: "Hario V60".to_string(),
            ref_coffee_g: 16.0,
            pours: vec![
                PourStep {
                    step_order: 1,
                    water_g: 45.0,
                    interval_sec: 0,
                },
                PourStep {
                    step_order: 2,
                    water_g: 195.0,
                    interval_sec: 45,
                },
            ],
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

        // Create cupping note
        let note_req = CreateCuppingNoteRequest {
            recipe_id: recipe.id,
            brewed_at: None,
            bean_name: "Ethiopia Worka".to_string(),
            roastery: Some("Coffee Lab".to_string()),
            roast_level: RoastLevel::MediumLight,
            grinder_setting: "23 clicks".to_string(),
            water_temp_c: 92.0,
            total_time_sec: Some(155),
            actual_coffee_g: 16.1,
            actual_water_g: 241.0,
            scores: CuppingScores::default(),
            tasting_notes: Some("Floral".to_string()),
            next_adjustment: None,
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

        // Filter notes
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/notes?roast_level=medium_light&q=worka")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let filtered: Vec<CuppingNote> = read_json(res).await;
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, note.id);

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

        // Soft delete note
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/notes/{}", note.id))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NO_CONTENT);

        // Deleted note returns 404
        let res = app
            .oneshot(
                Request::builder()
                    .uri(format!("/api/notes/{}", note.id))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    }
}
