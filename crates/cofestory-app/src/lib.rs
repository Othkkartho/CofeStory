pub mod commands;

use std::sync::Arc;

use cofestory_storage::SqliteRepository;
use tauri::Manager;

use crate::commands::AppState;

/// Entry point shared across desktop and mobile Tauri targets.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("cofestory_app=info")),
        )
        .try_init();

    let builder = tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db_path = data_dir.join("cofestory.db");

            let repo = tauri::async_runtime::block_on(SqliteRepository::connect_path(&db_path))?;
            app.manage(AppState::new(Arc::new(repo)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::health_check,
            commands::list_recipes,
            commands::get_recipe,
            commands::create_recipe,
            commands::update_recipe,
            commands::delete_recipe,
            commands::list_cupping_notes,
            commands::get_cupping_note,
            commands::create_cupping_note,
            commands::update_cupping_note,
            commands::delete_cupping_note,
            commands::list_equipment,
            commands::create_equipment,
            commands::update_equipment,
            commands::delete_equipment,
            commands::list_beans,
            commands::create_bean,
            commands::update_bean,
            commands::delete_bean,
            commands::list_roasteries,
            commands::create_roastery,
            commands::update_roastery,
            commands::delete_roastery,
            commands::export_sync_snapshot,
            commands::run_cloud_sync,
        ]);

    if let Err(err) = builder.run(tauri::generate_context!()) {
        tracing::error!("error while running CofeStory Tauri application: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cofestory_core::{BrewStyle, CreateRecipeRequest, GrindSpec, PourStep};
    use cofestory_storage::StorageRepository;

    #[test]
    fn health_status_reports_tauri_mode() {
        let status = commands::build_health_status();
        assert_eq!(status.status, "ok");
        assert_eq!(status.service, "cofestory-app");
        assert_eq!(status.mode, "tauri");
    }

    #[tokio::test]
    async fn app_state_supports_sqlite_operations() {
        let repo = Arc::new(SqliteRepository::connect_in_memory().await.unwrap());
        let state = AppState::new(repo);
        let recipe = state
            .repo
            .create_recipe(CreateRecipeRequest {
                name: "Origami".to_string(),
                grinder: Some("DF64".to_string()),
                dripper: "Origami M".to_string(),
                filter: None,
                brew_style: BrewStyle::Hot,
                ice_g: None,
                is_switch_dripper: false,
                grind: GrindSpec::default(),
                water_temp_min_c: Some(92.0),
                water_temp_max_c: None,
                ref_coffee_g: 15.0,
                ref_yield_g: None,
                ref_yield_max_g: None,
                total_time_min_sec: None,
                total_time_max_sec: None,
                pours: vec![PourStep {
                    step_order: 1,
                    water_g: 225.0,
                    interval_sec: 0,
                    agitate: false,
                    agitation_note: None,
                    switch_state: None,
                    switch_open_after_sec: None,
                    water_temp_c: None,
                }],
                memo: None,
            })
            .await
            .unwrap();
        assert_eq!(state.repo.list_recipes().await.unwrap(), vec![recipe]);
    }
}
