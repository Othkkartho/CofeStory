pub mod commands;
pub mod local_mcp;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cofestory_storage::{
    AiProviderEndpoints, AiService, GoogleOAuthEndpoints, PlatformSecretStore, SqliteRepository,
    SyncManager, run_mcp_stdio,
};
use tauri::Manager;

use crate::commands::AppState;
use crate::local_mcp::LocalMcpManager;

const APP_IDENTIFIER: &str = "io.othkkartho.cofestory";

/// Resolves the default Tauri app data directory matching `tauri.conf.json` identifier.
pub fn resolve_default_app_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join(APP_IDENTIFIER);
    }
    #[cfg(target_os = "macos")]
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join(APP_IDENTIFIER);
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
            && !xdg.trim().is_empty()
        {
            return PathBuf::from(xdg).join(APP_IDENTIFIER);
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join(APP_IDENTIFIER);
        }
    }
    PathBuf::from("./data")
}

/// Runs the desktop binary in headless MCP stdio mode (`cofestory-app --mcp [--db <path>]`).
pub fn run_mcp_stdio_cli(db_override: Option<PathBuf>) -> anyhow::Result<()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("cofestory_app=info")),
        )
        .with_writer(std::io::stderr)
        .try_init();

    let db_path =
        db_override.unwrap_or_else(|| resolve_default_app_data_dir().join("cofestory.db"));
    let data_dir = db_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(resolve_default_app_data_dir);
    std::fs::create_dir_all(&data_dir)?;

    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async move {
        let repo = Arc::new(SqliteRepository::connect_path(&db_path).await?);
        let secrets = Arc::new(PlatformSecretStore::new(&data_dir));
        let sync = Arc::new(SyncManager::new(
            Arc::clone(&repo),
            Arc::clone(&secrets) as Arc<dyn cofestory_storage::SecretStore>,
            GoogleOAuthEndpoints::default(),
        ));
        let ai = Arc::new(AiService::new(
            Arc::clone(&repo),
            secrets,
            AiProviderEndpoints::default(),
        ));
        tracing::info!(
            "CofeStory desktop MCP stdio started (db={})",
            db_path.display()
        );
        run_mcp_stdio(repo, sync, ai)
            .await
            .map_err(|e| anyhow::anyhow!(e))
    })
}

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
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db_path = data_dir.join("cofestory.db");

            let repo = Arc::new(tauri::async_runtime::block_on(
                SqliteRepository::connect_path(&db_path),
            )?);
            let secrets = Arc::new(PlatformSecretStore::new(&data_dir));
            let sync = Arc::new(SyncManager::new(
                Arc::clone(&repo),
                Arc::clone(&secrets) as Arc<dyn cofestory_storage::SecretStore>,
                GoogleOAuthEndpoints::default(),
            ));
            let ai = Arc::new(AiService::new(
                Arc::clone(&repo),
                Arc::clone(&secrets) as Arc<dyn cofestory_storage::SecretStore>,
                AiProviderEndpoints::default(),
            ));
            let local_mcp = Arc::new(LocalMcpManager::new());

            let sync_warm = Arc::clone(&sync);
            tauri::async_runtime::spawn(async move {
                sync_warm.warm_google_token_in_background().await;
            });

            // Auto-start loopback MCP HTTP bridge if previously enabled in Settings.
            let (mcp_enabled, mcp_port) = tauri::async_runtime::block_on(ai.local_mcp_settings());
            if mcp_enabled {
                let lm = Arc::clone(&local_mcp);
                let repo_m = Arc::clone(&repo);
                let sync_m = Arc::clone(&sync);
                let ai_m = Arc::clone(&ai);
                tauri::async_runtime::block_on(async move {
                    lm.start_or_reconfigure(true, mcp_port, repo_m, sync_m, ai_m)
                        .await;
                });
            }

            app.manage(AppState::new(repo, sync, ai, local_mcp, db_path));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                static EXIT_SYNC_DONE: AtomicBool = AtomicBool::new(false);
                static EXIT_SYNC_RUNNING: AtomicBool = AtomicBool::new(false);
                if EXIT_SYNC_DONE.load(Ordering::SeqCst) {
                    return;
                }
                let state = window.app_handle().state::<AppState>();
                let local_mcp = Arc::clone(&state.local_mcp);
                let sync = Arc::clone(&state.sync);
                let should_sync = tauri::async_runtime::block_on(sync.should_sync_on_exit());
                if !should_sync {
                    tauri::async_runtime::block_on(local_mcp.stop());
                    return;
                }
                api.prevent_close();
                if EXIT_SYNC_RUNNING.swap(true, Ordering::SeqCst) {
                    return;
                }
                let win = window.clone();
                tauri::async_runtime::spawn(async move {
                    local_mcp.stop().await;
                    let _ = tokio::time::timeout(
                        Duration::from_secs(8),
                        sync.sync_on_exit_if_enabled(),
                    )
                    .await;
                    EXIT_SYNC_DONE.store(true, Ordering::SeqCst);
                    let _ = win.close();
                });
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::health_check,
            commands::get_db_revision,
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
            commands::export_database,
            commands::save_exported_json,
            commands::import_database,
            commands::run_cloud_sync,
            commands::run_configured_sync,
            commands::get_sync_overview,
            commands::update_sync_settings,
            commands::save_google_credentials,
            commands::delete_google_credentials,
            commands::connect_google_drive,
            commands::disconnect_google_drive,
            commands::approve_quota_override,
            commands::open_external_url,
            commands::get_user_preferences,
            commands::save_user_preferences,
            commands::get_ai_config,
            commands::update_ai_config,
            commands::delete_ai_key,
            commands::generate_ai_remote_token,
            commands::delete_ai_remote_token,
            commands::probe_local_llm,
            commands::list_ai_models,
            commands::ai_chat,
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

    #[test]
    fn validate_external_url_allows_http_https_only() {
        assert!(
            commands::validate_external_url(
                "https://varieties.worldcoffeeresearch.org/varieties/sl28"
            )
            .is_ok()
        );
        assert!(commands::validate_external_url("http://example.com").is_ok());
        assert!(commands::validate_external_url("javascript:alert(1)").is_err());
        assert!(commands::validate_external_url("file:///C:/Windows/System32").is_err());
        assert!(commands::validate_external_url("   ").is_err());
    }

    #[tokio::test]
    async fn app_state_supports_sqlite_operations() {
        let repo = Arc::new(SqliteRepository::connect_in_memory().await.unwrap());
        let secrets = Arc::new(cofestory_storage::MemorySecretStore::new());
        let sync = Arc::new(SyncManager::new(
            Arc::clone(&repo),
            Arc::clone(&secrets) as Arc<dyn cofestory_storage::SecretStore>,
            GoogleOAuthEndpoints::default(),
        ));
        let ai = Arc::new(AiService::new(
            Arc::clone(&repo),
            secrets,
            AiProviderEndpoints::default(),
        ));
        let local_mcp = Arc::new(LocalMcpManager::new());
        let state = AppState::new(repo, sync, ai, local_mcp, PathBuf::from(":memory:"));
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
                    flow_rate_g_per_sec: None,
                    pour_method: None,
                }],
                description: None,
                water_recommendation: None,
                memo: None,
            })
            .await
            .unwrap();
        assert_eq!(state.repo.list_recipes().await.unwrap(), vec![recipe]);
        let exported = state.repo.export_snapshot().await.unwrap();
        let imported = state
            .repo
            .import_database(&cofestory_core::DbImportRequest {
                mode: cofestory_core::DbImportMode::Merge,
                snapshot: exported,
            })
            .await
            .unwrap();
        assert_eq!(imported.counts.recipes, 1);
    }

    #[tokio::test]
    async fn local_mcp_manager_starts_serves_and_stops_cleanly() {
        let repo = Arc::new(SqliteRepository::connect_in_memory().await.unwrap());
        let secrets = Arc::new(cofestory_storage::MemorySecretStore::new());
        let sync = Arc::new(SyncManager::new(
            Arc::clone(&repo),
            Arc::clone(&secrets) as Arc<dyn cofestory_storage::SecretStore>,
            GoogleOAuthEndpoints::default(),
        ));
        let ai = Arc::new(AiService::new(
            Arc::clone(&repo),
            secrets,
            AiProviderEndpoints::default(),
        ));
        let manager = LocalMcpManager::new();

        // Pick an ephemeral port by binding then releasing it
        let tmp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = tmp.local_addr().unwrap().port();
        drop(tmp);

        manager
            .start_or_reconfigure(true, port, repo, sync, ai)
            .await;
        let (running, url, err) = manager.status().await;
        assert!(running, "expected running=true, err={err:?}");
        assert_eq!(
            url.as_deref(),
            Some(format!("http://127.0.0.1:{port}/mcp").as_str())
        );

        manager.stop().await;
        let (running_after, url_after, _) = manager.status().await;
        assert!(!running_after);
        assert!(url_after.is_none());
    }

    #[test]
    fn sanitize_export_filename_normalizes_and_strips_unsafe_chars() {
        assert_eq!(
            commands::sanitize_export_filename("cofestory-db-local-20261227.json"),
            "cofestory-db-local-20261227.json"
        );
        assert_eq!(
            commands::sanitize_export_filename("my-backup"),
            "my-backup.json"
        );
        assert_eq!(
            commands::sanitize_export_filename("../../evil.json"),
            "evil.json"
        );
        assert_eq!(
            commands::sanitize_export_filename(r"C:\temp\a:b*c?.json"),
            "abc.json"
        );
        assert_eq!(
            commands::sanitize_export_filename("   "),
            "cofestory-db.json"
        );
        assert_eq!(
            commands::sanitize_export_filename("..."),
            "cofestory-db.json"
        );
        assert_eq!(
            commands::sanitize_export_filename("BACKUP.JSON"),
            "BACKUP.JSON"
        );
    }

    #[tokio::test]
    async fn write_export_json_to_path_persists_valid_snapshot() {
        let repo = SqliteRepository::connect_in_memory().await.unwrap();
        repo.create_recipe(CreateRecipeRequest {
            name: "V60 Test".to_string(),
            grinder: None,
            dripper: "Hario V60".to_string(),
            filter: None,
            brew_style: BrewStyle::Hot,
            ice_g: None,
            is_switch_dripper: false,
            grind: GrindSpec::default(),
            water_temp_min_c: Some(93.0),
            water_temp_max_c: None,
            ref_coffee_g: 15.0,
            ref_yield_g: None,
            ref_yield_max_g: None,
            total_time_min_sec: None,
            total_time_max_sec: None,
            pours: vec![PourStep {
                step_order: 1,
                water_g: 240.0,
                interval_sec: 0,
                agitate: false,
                agitation_note: None,
                switch_state: None,
                switch_open_after_sec: None,
                water_temp_c: None,
                flow_rate_g_per_sec: None,
                pour_method: None,
            }],
            description: None,
            water_recommendation: None,
            memo: None,
        })
        .await
        .unwrap();

        let snapshot = repo.export_snapshot().await.unwrap();
        let json = serde_json::to_string_pretty(&snapshot).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let target = dir
            .path()
            .join(commands::sanitize_export_filename("backup"));
        commands::write_export_json_to_path(&target, &json)
            .await
            .unwrap();

        let read_back = tokio::fs::read_to_string(&target).await.unwrap();
        let parsed: cofestory_core::SyncSnapshot = serde_json::from_str(&read_back).unwrap();
        assert_eq!(parsed.counts().recipes, 1);
    }

    #[test]
    fn resolve_default_app_data_dir_contains_identifier() {
        let dir = resolve_default_app_data_dir();
        assert!(
            dir.to_string_lossy().contains(APP_IDENTIFIER)
                || dir.to_string_lossy().ends_with("data")
        );
    }
}
