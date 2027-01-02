//! Storage repository trait, SQLite (`sqlx`) implementation, secure secret vault,
//! and OpenDAL cloud sync for CofeStory.

pub mod ai_client;
pub mod ai_tools;
pub mod error;
pub mod mcp;
pub mod openapi;
pub mod repository;
pub mod secrets;
pub mod sqlite;
pub mod sync;

pub use ai_client::{AiProviderEndpoints, AiService};
pub use ai_tools::{ToolExecutionOutcome, ToolSpec, cofestory_tool_specs, execute_cofestory_tool};
pub use error::StorageError;
pub use mcp::{
    MCP_PROTOCOL_VERSION_LATEST, MCP_PROTOCOL_VERSION_LEGACY, McpDispatchResult,
    handle_mcp_request, run_mcp_stdio,
};
pub use openapi::build_openapi_spec;
pub use repository::StorageRepository;
pub use secrets::{
    EncryptedFileSecretStore, KEY_AI_ANTHROPIC_KEY, KEY_AI_GEMINI_KEY, KEY_AI_LOCAL_LLM_KEY,
    KEY_AI_OPENAI_KEY, KEY_AI_REMOTE_API_TOKEN, MemorySecretStore, PlatformSecretStore,
    SecretStore,
};
pub use sqlite::SqliteRepository;
pub use sync::{
    CloudSyncService, SNAPSHOT_PATH, SyncManager, detect_cloud_sync_folders, today_local_date_str,
};

#[cfg(test)]
mod tests {
    use super::*;
    use cofestory_core::{
        AdditiveTiming, BrewStyle, CloudBackendConfig, CreateBeanRequest, CreateCuppingNoteRequest,
        CreateRecipeRequest, CuppingScores, EquipmentKind, GrindSpec, NoteFilter, PourStep,
        RecipeAdditive, RecipeCategory, RoastLevel, SwitchState, UpdateRecipeRequest,
    };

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

    fn sample_recipe_req(name: &str) -> CreateRecipeRequest {
        CreateRecipeRequest {
            name: name.to_string(),
            grinder: Some("Comandante C40".to_string()),
            dripper: "Hario Switch".to_string(),
            filter: Some("Cafec Abaca".to_string()),
            brew_style: BrewStyle::Hot,
            recipe_category: RecipeCategory::Filter,
            additives: Vec::new(),
            ice_g: None,
            is_switch_dripper: true,
            grind: GrindSpec {
                min_setting: Some("22".to_string()),
                max_setting: Some("26".to_string()),
                min_micron: Some(600),
                max_micron: Some(750),
            },
            water_temp_min_c: Some(90.0),
            water_temp_max_c: Some(93.0),
            ref_coffee_g: 16.0,
            ref_yield_g: Some(210.0),
            ref_yield_max_g: None,
            total_time_min_sec: Some(140),
            total_time_max_sec: Some(165),
            pours: vec![
                PourStep {
                    agitate: true,
                    agitation_note: Some("Swirl".to_string()),
                    switch_state: Some(SwitchState::Closed),
                    switch_open_after_sec: Some(40),
                    water_temp_c: Some(93.0),
                    ..simple_pour(1, 45.0, 45)
                },
                simple_pour(2, 60.0, 45),
                simple_pour(3, 60.0, 45),
                simple_pour(4, 75.0, 5),
            ],
            memo: Some("4:6 hybrid".to_string()),
            description: None,
            water_recommendation: None,
        }
    }

    fn sample_note_req(
        recipe_id: uuid::Uuid,
        bean_name: &str,
        roast_level: RoastLevel,
    ) -> CreateCuppingNoteRequest {
        CreateCuppingNoteRequest {
            recipe_id,
            brewed_at: None,
            consumed_date: None,
            bean_id: None,
            bean_name: bean_name.to_string(),
            roastery: Some("Roast Lab".to_string()),
            roast_date: Some("2026-12-20".to_string()),
            roast_level,
            actual_grinder: Some("Comandante C40".to_string()),
            actual_filter: Some("Cafec T-90".to_string()),
            grinder_setting: "24 clicks".to_string(),
            actual_micron: Some(680),
            water_temp_c: 93.0,
            total_time_sec: Some(180),
            actual_coffee_g: 16.2,
            actual_water_g: 242.0,
            actual_yield_g: Some(210.0),
            tds_percent: None,
            scores: CuppingScores {
                aroma: 4.0,
                acidity: 4.5,
                sweetness: 4.0,
                bitterness: 2.0,
                body: 3.5,
                overall_score: 88.5,
                ..CuppingScores::default()
            },
            tasting_notes: Some("Bergamot, white peach".to_string()),
            cupping_memo: Some("Clean sweet cup".to_string()),
        }
    }

    #[tokio::test]
    async fn sqlite_crud_auto_saves_equipment_and_filters_notes() {
        let repo = SqliteRepository::connect_in_memory().await.unwrap();

        let recipe = repo
            .create_recipe(sample_recipe_req("Switch"))
            .await
            .unwrap();
        assert_eq!(repo.list_recipes().await.unwrap().len(), 1);
        assert_eq!(recipe.total_time_min_sec, Some(140));
        assert_eq!(recipe.total_time_max_sec, Some(165));

        // Creating a recipe must NOT auto-save equipment.
        assert!(repo.list_equipment(None).await.unwrap().is_empty());

        let updated = repo
            .update_recipe(
                recipe.id,
                UpdateRecipeRequest {
                    name: "Switch Revised".to_string(),
                    grinder: None,
                    dripper: "Hario Switch".to_string(),
                    filter: None,
                    brew_style: BrewStyle::Iced,
                    recipe_category: RecipeCategory::Filter,
                    additives: Vec::new(),
                    ice_g: Some(100.0),
                    is_switch_dripper: true,
                    grind: recipe.grind.clone(),
                    water_temp_min_c: Some(90.0),
                    water_temp_max_c: Some(92.0),
                    ref_coffee_g: 16.0,
                    ref_yield_g: Some(205.0),
                    ref_yield_max_g: None,
                    total_time_min_sec: Some(150),
                    total_time_max_sec: None,
                    pours: recipe.pours.clone(),
                    memo: Some("Updated".to_string()),
                    description: None,
                    water_recommendation: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.name, "Switch Revised");
        assert!(updated.grinder.is_none());
        assert_eq!(updated.brew_style, BrewStyle::Iced);
        assert_eq!(updated.ice_g, Some(100.0));
        assert_eq!(updated.total_time_min_sec, Some(150));
        assert_eq!(updated.total_time_max_sec, None);
        // Updating a recipe must NOT auto-save equipment either.
        assert!(repo.list_equipment(None).await.unwrap().is_empty());

        let bean = repo
            .create_bean(CreateBeanRequest {
                name: "Ethiopia Guji".to_string(),
                bean_type: cofestory_core::BeanType::Single,
                blend_components: Vec::new(),
                roastery: Some("Roast Lab".to_string()),
                roast_date: Some("2026-12-20".to_string()),
                roast_level: Some(RoastLevel::Light),
                flavor_notes: Some("Jasmine, peach".to_string()),
                memo: Some("Clean washed".to_string()),
                acidity: Some(4.5),
                body: Some(3.5),
                fermentation: Some(1.5),
                recommended_degassing_date: Some("2026-12-28".to_string()),
                is_archived: false,
                image_data_url: Some("data:image/png;base64,iVBORw0KGgo=".to_string()),
                purchase_url: Some("https://example.com/guji".to_string()),
                region: Some("Guji".to_string()),
                farm: Some("Uraga".to_string()),
                washing_station: Some("Worka".to_string()),
                producer: Some("Smallholders".to_string()),
                altitude: Some("2100m".to_string()),
                ..CreateBeanRequest::default()
            })
            .await
            .unwrap();
        assert_eq!(repo.list_beans().await.unwrap(), vec![bean]);

        let mixed_bean = repo
            .create_bean(CreateBeanRequest {
                name: "Mixed Ratings Bean".to_string(),
                acidity: Some(3.0),
                body: Some(2.5),
                fermentation: None,
                ..CreateBeanRequest::default()
            })
            .await
            .unwrap();
        assert_eq!(repo.get_bean(mixed_bean.id).await.unwrap(), mixed_bean);
        assert!(
            repo.list_beans()
                .await
                .unwrap()
                .iter()
                .any(|b| b.id == mixed_bean.id
                    && b.acidity == Some(3.0)
                    && b.body == Some(2.5)
                    && b.fermentation.is_none())
        );
        let snap = repo.export_snapshot().await.unwrap();
        assert!(snap.beans.iter().any(|b| b.id == mixed_bean.id));

        // Creating note auto-saves grinder "Comandante C40" and filter "Cafec T-90"
        let note_eth = repo
            .create_note(sample_note_req(
                recipe.id,
                "Ethiopia Guji",
                RoastLevel::Light,
            ))
            .await
            .unwrap();
        assert_eq!(
            repo.list_equipment(Some(EquipmentKind::Filter))
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            repo.list_equipment(Some(EquipmentKind::Grinder))
                .await
                .unwrap()
                .len(),
            1
        );

        let _note_col = repo
            .create_note(sample_note_req(
                recipe.id,
                "Colombia Huila",
                RoastLevel::Medium,
            ))
            .await
            .unwrap();

        let by_roast = repo
            .list_notes(&NoteFilter {
                roast_level: Some(RoastLevel::Light),
                ..NoteFilter::default()
            })
            .await
            .unwrap();
        assert_eq!(by_roast.len(), 1);
        assert_eq!(by_roast[0].id, note_eth.id);
        assert_eq!(by_roast[0].actual_yield_g, Some(210.0));
        assert_eq!(by_roast[0].scores.overall_score, 88.5);
        assert_eq!(by_roast[0].cupping_memo.as_deref(), Some("Clean sweet cup"));

        repo.delete_note(note_eth.id).await.unwrap();
        assert_eq!(
            repo.list_notes(&NoteFilter::default()).await.unwrap().len(),
            1
        );
        assert!(matches!(
            repo.get_note(note_eth.id).await,
            Err(StorageError::NoteNotFound(_))
        ));
    }

    #[tokio::test]
    async fn cloud_sync_local_fs_bidirectional_lww_and_tombstone() {
        let temp_dir = tempfile::tempdir().unwrap();
        let backend = CloudBackendConfig::LocalFs {
            root: temp_dir.path().to_string_lossy().to_string(),
        };

        let device_a = SqliteRepository::connect_in_memory().await.unwrap();
        let device_b = SqliteRepository::connect_in_memory().await.unwrap();

        let recipe = device_a
            .create_recipe(CreateRecipeRequest {
                brew_style: BrewStyle::Iced,
                ice_g: Some(100.0),
                ..sample_recipe_req("Kalita Wave")
            })
            .await
            .unwrap();
        let _dripper = device_a
            .create_equipment(cofestory_core::CreateEquipmentRequest {
                kind: EquipmentKind::Dripper,
                name: "Kalita Wave".to_string(),
                is_switch: false,
                dripper_shape: Some(cofestory_core::DripperShape::FlatBottom),
                filter_shape: None,
                grinder_calibration: None,
                memo: None,
            })
            .await
            .unwrap();
        let _bean = device_a
            .create_bean(CreateBeanRequest {
                name: "Kenya AA".to_string(),
                roastery: Some("Roaster".to_string()),
                roast_date: Some("2026-12-18".to_string()),
                roast_level: Some(RoastLevel::MediumLight),
                is_archived: true,
                flavor_notes: Some("Blackcurrant".to_string()),
                ..CreateBeanRequest::default()
            })
            .await
            .unwrap();
        let note = device_a
            .create_note(sample_note_req(
                recipe.id,
                "Kenya AA",
                RoastLevel::MediumLight,
            ))
            .await
            .unwrap();

        CloudSyncService::sync(&device_a, &backend).await.unwrap();
        CloudSyncService::sync(&device_b, &backend).await.unwrap();
        assert_eq!(device_b.list_recipes().await.unwrap().len(), 1);
        assert_eq!(
            device_b.list_recipes().await.unwrap()[0].ref_yield_g,
            Some(210.0)
        );
        assert_eq!(
            device_b.list_recipes().await.unwrap()[0].total_time_min_sec,
            Some(140)
        );
        assert_eq!(
            device_b.list_recipes().await.unwrap()[0].total_time_max_sec,
            Some(165)
        );
        assert_eq!(
            device_b.list_recipes().await.unwrap()[0].brew_style,
            BrewStyle::Iced
        );
        assert_eq!(device_b.list_recipes().await.unwrap()[0].ice_g, Some(100.0));
        let synced_beans = device_b.list_beans().await.unwrap();
        assert_eq!(synced_beans.len(), 1);
        assert!(synced_beans[0].is_archived);
        assert_eq!(
            synced_beans[0].flavor_notes.as_deref(),
            Some("Blackcurrant")
        );
        assert!(device_b.list_equipment(None).await.unwrap().len() >= 3);

        tokio::time::sleep(std::time::Duration::from_millis(15)).await;
        device_b.delete_note(note.id).await.unwrap();
        CloudSyncService::sync(&device_b, &backend).await.unwrap();

        CloudSyncService::sync(&device_a, &backend).await.unwrap();
        assert!(
            device_a
                .list_notes(&NoteFilter::default())
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn sqlite_connect_path_handles_spaces_in_directory() {
        let temp_dir = tempfile::tempdir().unwrap();
        let db_path = temp_dir.path().join("Cofe Story Data").join("cofestory.db");
        let repo = SqliteRepository::connect_path(&db_path).await.unwrap();
        let recipe = repo
            .create_recipe(sample_recipe_req("Space Path Recipe"))
            .await
            .unwrap();
        assert_eq!(repo.list_recipes().await.unwrap(), vec![recipe]);
        assert!(db_path.exists());
    }

    #[tokio::test]
    async fn roastery_auto_save_rename_propagation_and_soft_delete() {
        let repo = SqliteRepository::connect_in_memory().await.unwrap();

        let bean = repo
            .create_bean(CreateBeanRequest {
                name: "Worka Sakaro".to_string(),
                roastery: Some("Momos Coffee".to_string()),
                ..CreateBeanRequest::default()
            })
            .await
            .unwrap();

        let roasteries = repo.list_roasteries().await.unwrap();
        assert_eq!(roasteries.len(), 1);
        assert_eq!(roasteries[0].name, "Momos Coffee");

        // Second bean with different case deduplicates roastery
        let _bean2 = repo
            .create_bean(CreateBeanRequest {
                name: "Gute Natural".to_string(),
                roastery: Some("momos coffee".to_string()),
                ..CreateBeanRequest::default()
            })
            .await
            .unwrap();
        assert_eq!(repo.list_roasteries().await.unwrap().len(), 1);

        // Renaming updates both roastery row and matching beans
        let renamed = repo
            .update_roastery(
                roasteries[0].id,
                cofestory_core::UpdateRoasteryRequest {
                    name: "Momos Busan".to_string(),
                },
            )
            .await
            .unwrap();
        assert_eq!(renamed.name, "Momos Busan");
        assert_eq!(
            repo.get_bean(bean.id).await.unwrap().roastery.as_deref(),
            Some("Momos Busan")
        );

        // Duplicate rename is rejected
        let other = repo
            .create_roastery(cofestory_core::CreateRoasteryRequest {
                name: "Fritz Coffee".to_string(),
            })
            .await
            .unwrap();
        assert!(matches!(
            repo.update_roastery(
                other.id,
                cofestory_core::UpdateRoasteryRequest {
                    name: "momos busan".to_string(),
                }
            )
            .await,
            Err(StorageError::DuplicateRoastery(_))
        ));

        // Soft delete hides roastery from list while preserving historical bean text
        repo.delete_roastery(renamed.id).await.unwrap();
        assert_eq!(repo.list_roasteries().await.unwrap().len(), 1);
        assert_eq!(
            repo.get_bean(bean.id).await.unwrap().roastery.as_deref(),
            Some("Momos Busan")
        );
    }

    #[tokio::test]
    async fn sqlite_reconciles_crlf_migration_checksums_but_rejects_tampered_sql() {
        use sqlx::migrate::Migration;
        use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
        use std::borrow::Cow;

        let temp_dir = tempfile::tempdir().unwrap();
        let db_path = temp_dir.path().join("migration_eol.db");
        let _repo = SqliteRepository::connect_path(&db_path).await.unwrap();
        drop(_repo);

        let migrator = sqlx::migrate!("./migrations");
        let m1 = migrator.iter().find(|m| m.version == 1).unwrap();
        let crlf_sql = m1.sql.replace("\r\n", "\n").replace('\n', "\r\n");
        let crlf_checksum = Migration::new(
            m1.version,
            m1.description.clone(),
            m1.migration_type,
            Cow::Owned(crlf_sql),
            m1.no_tx,
        )
        .checksum;

        let opts = SqliteConnectOptions::new().filename(&db_path);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .unwrap();
        sqlx::query("UPDATE _sqlx_migrations SET checksum = ?1 WHERE version = 1")
            .bind(crlf_checksum.as_ref())
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;

        // Reconnecting automatically reconciles CRLF checksum -> LF checksum
        let reconciled = SqliteRepository::connect_path(&db_path).await;
        assert!(
            reconciled.is_ok(),
            "expected CRLF checksum to reconcile cleanly: {reconciled:?}"
        );
        drop(reconciled);

        // Tampered non-EOL checksum must still be rejected
        let opts = SqliteConnectOptions::new().filename(&db_path);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .unwrap();
        sqlx::query("UPDATE _sqlx_migrations SET checksum = ?1 WHERE version = 1")
            .bind(vec![0u8; 48])
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;

        let err = SqliteRepository::connect_path(&db_path).await;
        assert!(
            matches!(err, Err(StorageError::Migration(_))),
            "expected tampered checksum to fail with Migration error, got {err:?}"
        );
    }

    #[test]
    fn encrypted_file_secret_store_round_trip_and_zero_plaintext() {
        let temp_dir = tempfile::tempdir().unwrap();
        let store = EncryptedFileSecretStore::new(temp_dir.path());
        let secret_val = "test-vault-secret-value-987654321";

        store.set("google_drive_api_key", secret_val).unwrap();
        let loaded = store.get("google_drive_api_key").unwrap().unwrap();
        assert_eq!(loaded.as_str(), secret_val);

        // Verify encrypted vault on disk never contains plaintext secret
        let vault_bytes = std::fs::read(temp_dir.path().join(".cofestory_vault.enc")).unwrap();
        let vault_text = String::from_utf8_lossy(&vault_bytes);
        assert!(!vault_text.contains(secret_val));

        store.delete("google_drive_api_key").unwrap();
        assert!(store.get("google_drive_api_key").unwrap().is_none());
    }

    fn cloud_config(provider: &str, mode: &str, root: &str, api_key: &str) -> CloudBackendConfig {
        serde_json::from_value(serde_json::json!({
            "provider": provider, "mode": mode, "root": root, "api_key": api_key
        }))
        .unwrap()
    }

    fn sync_manager(
        repo: SqliteRepository,
    ) -> (
        std::sync::Arc<SqliteRepository>,
        std::sync::Arc<MemorySecretStore>,
        SyncManager,
    ) {
        let repo = std::sync::Arc::new(repo);
        let secrets = std::sync::Arc::new(MemorySecretStore::new());
        let manager = SyncManager::new(std::sync::Arc::clone(&repo), secrets.clone());
        (repo, secrets, manager)
    }

    #[tokio::test]
    async fn synced_folder_bidirectional_lww_sync_for_every_cloud_drive() {
        for provider in ["google_drive", "one_drive", "dropbox"] {
            let dir = tempfile::tempdir().unwrap();
            // The folder does not exist yet and the path carries stray whitespace.
            let folder = dir.path().join("My Drive").join("CofeStory");
            let root = format!(" {} ", folder.display());
            let config = cloud_config(provider, "synced_folder", &root, "ignored-key");

            let (repo_a, secrets_a, a) =
                sync_manager(SqliteRepository::connect_in_memory().await.unwrap());
            let (repo_b, _, b) = sync_manager(SqliteRepository::connect_in_memory().await.unwrap());

            let recipe = repo_a
                .create_recipe(sample_recipe_req("From A"))
                .await
                .unwrap();
            a.sync_with_config(&config).await.unwrap();
            assert!(folder.join(SNAPSHOT_PATH).is_file(), "{provider}");

            b.sync_with_config(&config).await.unwrap();
            assert_eq!(repo_b.get_recipe(recipe.id).await.unwrap(), recipe);
            repo_b.delete_recipe(recipe.id).await.unwrap();
            repo_b
                .create_recipe(sample_recipe_req("From B"))
                .await
                .unwrap();
            // Both devices now use the persisted configuration.
            b.sync_configured().await.unwrap();
            a.sync_configured().await.unwrap();
            let names: Vec<String> = repo_a
                .list_recipes()
                .await
                .unwrap()
                .into_iter()
                .map(|r| r.name)
                .collect();
            assert_eq!(names, ["From B"], "{provider}");

            // Synced folders never persist an API key anywhere.
            let overview = a.overview().await.unwrap();
            assert_eq!(overview.settings.active_provider.as_deref(), Some(provider));
            let json = overview.settings.backend_config_json.unwrap();
            assert!(json.contains("synced_folder") && !json.contains("ignored-key"));
            assert!(!overview.secrets.has_google_drive_key);
            assert!(!overview.secrets.has_one_drive_key);
            assert!(!overview.secrets.has_dropbox_key);
            assert!(
                secrets_a
                    .get(crate::secrets::KEY_GOOGLE_DRIVE_TOKEN)
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[tokio::test]
    async fn api_keys_are_stored_in_vault_kept_when_blank_and_deletable() {
        let save = |config| cofestory_core::UpdateSyncSettingsRequest {
            trigger_mode: Some(cofestory_core::SyncTriggerMode::OnExit),
            backend_config: Some(Some(config)),
            ..Default::default()
        };
        for (provider, secret_key) in [
            ("google_drive", crate::secrets::KEY_GOOGLE_DRIVE_TOKEN),
            ("one_drive", crate::secrets::KEY_ONEDRIVE_TOKEN),
            ("dropbox", crate::secrets::KEY_DROPBOX_TOKEN),
        ] {
            let (_, secrets, manager) =
                sync_manager(SqliteRepository::connect_in_memory().await.unwrap());
            let stored = || secrets.get(secret_key).unwrap().map(|s| s.to_string());

            let overview = manager
                .update_settings(save(cloud_config(provider, "api_key", "", " tok-123 ")))
                .await
                .unwrap();
            assert_eq!(stored().as_deref(), Some("tok-123"));
            assert!(
                !serde_json::to_string(&overview)
                    .unwrap()
                    .contains("tok-123")
            );
            assert_eq!(
                (
                    overview.secrets.has_google_drive_key,
                    overview.secrets.has_one_drive_key,
                    overview.secrets.has_dropbox_key,
                ),
                (
                    provider == "google_drive",
                    provider == "one_drive",
                    provider == "dropbox",
                )
            );
            assert!(manager.should_sync_on_exit().await);

            // A blank key keeps the stored one.
            manager
                .update_settings(save(cloud_config(provider, "api_key", "/coffee", "")))
                .await
                .unwrap();
            assert_eq!(stored().as_deref(), Some("tok-123"));

            manager.delete_provider_secret(provider).await.unwrap();
            assert_eq!(stored(), None);
            assert!(!manager.should_sync_on_exit().await);
            assert!(matches!(
                manager.sync_configured().await,
                Err(StorageError::SyncNotConfigured(_))
            ));
        }
    }

    #[tokio::test]
    async fn unconfigured_sync_and_unknown_provider_are_rejected() {
        let (_, _, manager) = sync_manager(SqliteRepository::connect_in_memory().await.unwrap());
        assert!(matches!(
            manager.sync_configured().await,
            Err(StorageError::SyncNotConfigured(_))
        ));
        assert!(matches!(
            manager.delete_provider_secret("icloud").await,
            Err(StorageError::SyncNotConfigured(_))
        ));
        for config in [
            CloudBackendConfig::LocalFs {
                root: "  ".to_string(),
            },
            cloud_config("google_drive", "synced_folder", " ", ""),
            cloud_config("one_drive", "api_key", "/", " "),
        ] {
            assert!(matches!(
                manager.sync_with_config(&config).await,
                Err(StorageError::SyncNotConfigured(_))
            ));
        }
        for provider in ["google_drive", "one_drive", "dropbox"] {
            let config = cloud_config(provider, "api_key", "", "tok");
            assert!(CloudSyncService::build_operator(&config).is_ok());
        }
    }

    /// `sync_with_config` must fill a blank secret from the vault before contacting the remote.
    #[tokio::test]
    async fn explicit_sync_reuses_stored_secret_when_left_blank() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = stream.read(&mut buf).await.unwrap();
            stream
                .write_all(
                    b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await
                .unwrap();
            String::from_utf8_lossy(&buf[..n]).to_lowercase()
        });

        let (_, secrets, manager) =
            sync_manager(SqliteRepository::connect_in_memory().await.unwrap());
        secrets
            .set(crate::secrets::KEY_WEBDAV_PASSWORD, "pass")
            .unwrap();
        let result = manager
            .sync_with_config(&CloudBackendConfig::WebDav {
                endpoint,
                root: "/".to_string(),
                username: Some("user".to_string()),
                password: None,
            })
            .await;
        assert!(matches!(result, Err(StorageError::Cloud(_))));
        // base64("user:pass"), lowercased.
        let request = server.await.unwrap();
        assert!(
            request.contains("authorization: basic dxnlcjpwyxnz"),
            "{request}"
        );
    }

    #[test]
    fn detect_cloud_sync_folders_smoke() {
        let found = detect_cloud_sync_folders();
        for path in found
            .google_drive
            .iter()
            .chain(&found.one_drive)
            .chain(&found.dropbox)
        {
            let path = std::path::Path::new(path);
            assert!(path.ends_with("CofeStory"));
            assert!(path.parent().unwrap().is_dir());
        }
    }

    #[tokio::test]
    async fn quota_429_and_403_pause_sync_for_day_until_explicit_override() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let mock_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mock_port = mock_listener.local_addr().unwrap().port();
        let base_url = format!("http://127.0.0.1:{mock_port}");

        let server_task = tokio::spawn(async move {
            let responses = [
                (
                    "429 Too Many Requests",
                    r#"{"error":{"code":429,"message":"Rate limit exceeded"}}"#,
                ),
                (
                    "403 Forbidden",
                    r#"{"error":{"code":403,"message":"Quota exceeded for quota metric","errors":[{"reason":"quotaExceeded"}]}}"#,
                ),
            ];
            for (status, body) in responses {
                let Ok((mut stream, _)) = mock_listener.accept().await else {
                    break;
                };
                let mut buf = vec![0u8; 4096];
                let _ = stream.read(&mut buf).await;
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            }
        });

        let repo = std::sync::Arc::new(SqliteRepository::connect_in_memory().await.unwrap());
        let secrets = std::sync::Arc::new(MemorySecretStore::new());
        let manager = SyncManager::new(std::sync::Arc::clone(&repo), secrets);
        manager
            .update_settings(cofestory_core::UpdateSyncSettingsRequest {
                backend_config: Some(Some(CloudBackendConfig::WebDav {
                    endpoint: base_url,
                    root: "/".to_string(),
                    username: None,
                    password: None,
                })),
                ..Default::default()
            })
            .await
            .unwrap();

        // First call gets HTTP 429 -> QuotaExceeded & pauses today
        let err1 = manager.sync_configured_for_date("2026-12-26").await;
        assert!(matches!(
            err1,
            Err(StorageError::QuotaExceeded { status: 429, .. })
        ));

        // Second call same day is blocked locally without hitting network
        let err2 = manager.sync_configured_for_date("2026-12-26").await;
        assert!(matches!(
            err2,
            Err(StorageError::QuotaPausedForToday { status: 429, .. })
        ));

        // Reject override without explicit cost acknowledgment
        let rej = manager
            .approve_quota_override_for_date(
                cofestory_core::QuotaOverrideRequest {
                    acknowledged_cost_warning: false,
                },
                "2026-12-26",
            )
            .await;
        assert!(matches!(
            rej,
            Err(StorageError::QuotaOverrideNotAcknowledged)
        ));

        // Explicit acknowledgment re-enables sync for today; next hit returns 403 quotaExceeded
        let ov = manager
            .approve_quota_override_for_date(
                cofestory_core::QuotaOverrideRequest {
                    acknowledged_cost_warning: true,
                },
                "2026-12-26",
            )
            .await
            .unwrap();
        assert!(!ov.quota_blocked_today);
        assert!(ov.quota_override_active_today);

        let err3 = manager.sync_configured_for_date("2026-12-26").await;
        assert!(matches!(
            err3,
            Err(StorageError::QuotaExceeded { status: 403, .. })
        ));

        server_task.abort();
    }

    #[tokio::test]
    async fn sqlite_migrates_legacy_pour_intervals_v1_to_v2_idempotently() {
        let temp_dir = tempfile::tempdir().unwrap();
        let db_path = temp_dir.path().join("legacy_intervals.db");

        // Initialize schema at latest migration
        let repo = SqliteRepository::connect_path(&db_path).await.unwrap();
        let r1 = repo
            .create_recipe(sample_recipe_req("Legacy With Total"))
            .await
            .unwrap();
        let r2 = repo
            .create_recipe(sample_recipe_req("Legacy No Total"))
            .await
            .unwrap();
        drop(repo);

        // Overwrite rows with v1 ("since previous pour") payloads and pour_interval_v2 = 0
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&db_path))
            .await
            .unwrap();

        let v1_with_total = serde_json::to_string(&vec![
            simple_pour(1, 90.0, 0),
            simple_pour(2, 80.0, 40),
            simple_pour(3, 80.0, 40),
        ])
        .unwrap();
        sqlx::query(
            "UPDATE recipes SET pours_json = ?1, total_time_min_sec = 140, total_time_max_sec = NULL, pour_interval_v2 = 0 WHERE id = ?2",
        )
        .bind(v1_with_total)
        .bind(r1.id.to_string())
        .execute(&pool)
        .await
        .unwrap();

        let v1_no_total = serde_json::to_string(&vec![
            simple_pour(1, 60.0, 0),
            simple_pour(2, 60.0, 30),
            simple_pour(3, 160.0, 45),
        ])
        .unwrap();
        sqlx::query(
            "UPDATE recipes SET pours_json = ?1, total_time_min_sec = NULL, total_time_max_sec = NULL, pour_interval_v2 = 0 WHERE id = ?2",
        )
        .bind(v1_no_total)
        .bind(r2.id.to_string())
        .execute(&pool)
        .await
        .unwrap();
        pool.close().await;

        // First reopen migrates v1 -> v2
        let repo = SqliteRepository::connect_path(&db_path).await.unwrap();
        let m1 = repo.get_recipe(r1.id).await.unwrap();
        let m2 = repo.get_recipe(r2.id).await.unwrap();
        assert_eq!(
            m1.pours.iter().map(|p| p.interval_sec).collect::<Vec<_>>(),
            vec![40, 40, 60]
        );
        assert_eq!(
            m2.pours.iter().map(|p| p.interval_sec).collect::<Vec<_>>(),
            vec![30, 45, 0]
        );
        assert_eq!(m1.updated_at, r1.updated_at);
        assert_eq!(m2.updated_at, r2.updated_at);
        drop(repo);

        // Second reopen must be a no-op (idempotent)
        let repo2 = SqliteRepository::connect_path(&db_path).await.unwrap();
        let m1_again = repo2.get_recipe(r1.id).await.unwrap();
        let m2_again = repo2.get_recipe(r2.id).await.unwrap();
        assert_eq!(
            m1_again
                .pours
                .iter()
                .map(|p| p.interval_sec)
                .collect::<Vec<_>>(),
            vec![40, 40, 60]
        );
        assert_eq!(
            m2_again
                .pours
                .iter()
                .map(|p| p.interval_sec)
                .collect::<Vec<_>>(),
            vec![30, 45, 0]
        );
    }

    #[tokio::test]
    async fn sqlite_database_export_import_merge_replace_and_settings_isolation() {
        let src = SqliteRepository::connect_in_memory().await.unwrap();
        let dst = SqliteRepository::connect_in_memory().await.unwrap();

        // Seed source DB with recipe, bean, roastery, equipment, and note
        let r_src = src
            .create_recipe(sample_recipe_req("Source Recipe"))
            .await
            .unwrap();
        let _b_src = src
            .create_bean(CreateBeanRequest {
                name: "Source Bean".to_string(),
                roastery: Some("Source Roastery".to_string()),
                ..CreateBeanRequest::default()
            })
            .await
            .unwrap();
        let _n_src = src
            .create_note(sample_note_req(r_src.id, "Source Bean", RoastLevel::Light))
            .await
            .unwrap();
        let exported = src.export_snapshot().await.unwrap();

        // Seed destination DB with different data and non-default sync_settings
        let r_dst = dst
            .create_recipe(sample_recipe_req("Dest Recipe"))
            .await
            .unwrap();
        let mut settings = dst.load_sync_settings().await.unwrap();
        settings.trigger_mode = cofestory_core::SyncTriggerMode::OnExit;
        dst.save_sync_settings(&settings).await.unwrap();

        // 1. Merge mode preserves both source & destination records
        let merged = dst
            .import_database(&cofestory_core::DbImportRequest {
                mode: cofestory_core::DbImportMode::Merge,
                snapshot: exported.clone(),
            })
            .await
            .unwrap();
        assert_eq!(merged.mode, cofestory_core::DbImportMode::Merge);
        assert_eq!(merged.counts.recipes, 2);
        assert_eq!(merged.counts.cupping_notes, 1);
        assert_eq!(merged.counts.beans, 1);
        assert!(merged.merge_report.is_some());
        assert!(dst.get_recipe(r_dst.id).await.is_ok());

        // 2. Replace mode wipes destination data atomically and keeps sync_settings intact
        let replaced = dst
            .import_database(&cofestory_core::DbImportRequest {
                mode: cofestory_core::DbImportMode::Replace,
                snapshot: exported,
            })
            .await
            .unwrap();
        assert_eq!(replaced.mode, cofestory_core::DbImportMode::Replace);
        assert_eq!(replaced.counts.recipes, 1);
        assert_eq!(replaced.counts.cupping_notes, 1);
        assert!(replaced.merge_report.is_none());
        assert!(dst.get_recipe(r_dst.id).await.is_err());
        assert_eq!(
            dst.load_sync_settings().await.unwrap().trigger_mode,
            cofestory_core::SyncTriggerMode::OnExit
        );

        // 3. Orphan cupping note in Replace mode fails and leaves existing data untouched
        let mut orphan_snap = cofestory_core::SyncSnapshot::empty(chrono::Utc::now());
        orphan_snap.cupping_notes.push(
            cofestory_core::CuppingNote::from_create_request(
                sample_note_req(uuid::Uuid::new_v4(), "Orphan", RoastLevel::Medium),
                chrono::Utc::now(),
            )
            .unwrap(),
        );
        let err = dst
            .import_database(&cofestory_core::DbImportRequest {
                mode: cofestory_core::DbImportMode::Replace,
                snapshot: orphan_snap,
            })
            .await;
        assert!(matches!(
            err,
            Err(StorageError::Core(
                cofestory_core::CoreError::OrphanCuppingNote { .. }
            ))
        ));
        assert_eq!(dst.list_recipes().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn sqlite_persists_tds_extraction_yield_and_coe_scores_across_export_import() {
        let src = SqliteRepository::connect_in_memory().await.unwrap();
        let dst = SqliteRepository::connect_in_memory().await.unwrap();

        let recipe = src
            .create_recipe(sample_recipe_req("CoE Recipe"))
            .await
            .unwrap();
        let coe = cofestory_core::CoeScores {
            clean_cup: 7.0,
            sweetness: 6.5,
            acidity: 7.0,
            mouthfeel: 6.0,
            flavor: 7.0,
            aftertaste: 6.5,
            balance: 6.5,
            overall: 6.0,
        };
        let mut req = sample_note_req(recipe.id, "CoE Geisha", RoastLevel::Light);
        req.actual_coffee_g = 16.0;
        req.actual_yield_g = Some(235.0);
        req.tds_percent = Some(1.38);
        req.scores = CuppingScores::from_coe(coe);

        let created = src.create_note(req).await.unwrap();
        assert_eq!(created.tds_percent, Some(1.38));
        assert_eq!(created.extraction_yield_percent, Some(20.27));
        assert_eq!(created.scores.system, cofestory_core::ScoreSystem::Coe);
        assert!((created.scores.overall_score - 88.5).abs() < 1e-6);

        let fetched = src.get_note(created.id).await.unwrap();
        assert_eq!(fetched.tds_percent, Some(1.38));
        assert_eq!(fetched.extraction_yield_percent, Some(20.27));
        assert_eq!(fetched.scores.coe, Some(coe));

        let snap = src.export_snapshot().await.unwrap();
        dst.import_database(&cofestory_core::DbImportRequest {
            mode: cofestory_core::DbImportMode::Replace,
            snapshot: snap,
        })
        .await
        .unwrap();
        let imported = dst.get_note(created.id).await.unwrap();
        assert_eq!(imported.tds_percent, Some(1.38));
        assert_eq!(imported.extraction_yield_percent, Some(20.27));
        assert_eq!(imported.scores.system, cofestory_core::ScoreSystem::Coe);
        assert_eq!(imported.scores.coe, Some(coe));
    }

    #[tokio::test]
    async fn v030_migration_persists_recipe_bean_fields_and_preferences_across_restart() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("v030_prefs.db");

        {
            let repo = SqliteRepository::connect_path(&db_path).await.unwrap();
            let mut req = sample_recipe_req("Switch Flow");
            req.description = Some("Clean immersion hybrid".to_string());
            req.water_recommendation = Some(cofestory_core::WaterRecommendation {
                kind: cofestory_core::WaterRecommendationKind::Blend,
                value: "평창수 8 : 딥스 골드 2".to_string(),
            });
            req.pours[0].flow_rate_g_per_sec = Some(5.0);
            req.pours[0].pour_method = Some(cofestory_core::PourMethod::Center);
            let recipe = repo.create_recipe(req).await.unwrap();
            assert_eq!(
                recipe.description.as_deref(),
                Some("Clean immersion hybrid")
            );
            assert_eq!(recipe.pours[0].flow_rate_g_per_sec, Some(5.0));

            let bean = repo
                .create_bean(CreateBeanRequest {
                    name: "Gesha Village".to_string(),
                    country: Some("Ethiopia".to_string()),
                    variety: Some("Gori Gesha".to_string()),
                    process: Some("Natural".to_string()),
                    crop_lot_id: Some("GV-2026-09".to_string()),
                    crop_year: Some("2026".to_string()),
                    harvest_date: Some("2026-01-15".to_string()),
                    roaster_type: Some("Loring S15".to_string()),
                    roast_lot_id: Some("RL-42".to_string()),
                    roast_duration: Some("08:30".to_string()),
                    roast_color: Some("Agtron 72".to_string()),
                    moisture: Some("10.5%".to_string()),
                    bulk_density: Some("0.70".to_string()),
                    true_density: Some("1.21".to_string()),
                    avg_bean_diameter: Some("6.5mm".to_string()),
                    screen_size: Some("15/16".to_string()),
                    size_grade: Some("G1".to_string()),
                    ..CreateBeanRequest::default()
                })
                .await
                .unwrap();
            assert_eq!(bean.country.as_deref(), Some("Ethiopia"));

            let mut prefs = cofestory_core::UserPreferences::default();
            prefs.bean_fields.crop_lot_id = true;
            prefs.bean_fields.quality_roast_color = true;
            prefs.bean_filter.search_q = "gesha".to_string();
            prefs.bean_filter.list_filter = "all".to_string();
            repo.save_user_preferences(&prefs).await.unwrap();
        }

        // Reconnect from scratch to simulate full app/server restart
        let repo2 = SqliteRepository::connect_path(&db_path).await.unwrap();
        let recipes = repo2.list_recipes().await.unwrap();
        assert_eq!(recipes.len(), 1);
        assert_eq!(
            recipes[0].description.as_deref(),
            Some("Clean immersion hybrid")
        );
        assert_eq!(
            recipes[0]
                .water_recommendation
                .as_ref()
                .map(|w| w.formatted())
                .as_deref(),
            Some("평창수 8 : 딥스 골드 2")
        );
        assert_eq!(recipes[0].pours[0].flow_rate_g_per_sec, Some(5.0));
        assert_eq!(
            recipes[0].pours[0].pour_method,
            Some(cofestory_core::PourMethod::Center)
        );

        let beans = repo2.list_beans().await.unwrap();
        assert_eq!(beans.len(), 1);
        assert_eq!(beans[0].country.as_deref(), Some("Ethiopia"));
        assert_eq!(beans[0].variety.as_deref(), Some("Gori Gesha"));
        assert_eq!(beans[0].crop_lot_id.as_deref(), Some("GV-2026-09"));
        assert_eq!(beans[0].harvest_date.as_deref(), Some("2026-01-15"));
        assert_eq!(beans[0].roaster_type.as_deref(), Some("Loring S15"));
        assert_eq!(beans[0].roast_color.as_deref(), Some("Agtron 72"));
        assert_eq!(beans[0].size_grade.as_deref(), Some("G1"));

        let loaded_prefs = repo2.load_user_preferences().await.unwrap();
        assert!(loaded_prefs.bean_fields.crop_lot_id);
        assert!(loaded_prefs.bean_fields.quality_roast_color);
        assert_eq!(loaded_prefs.bean_filter.search_q, "gesha");
        assert_eq!(loaded_prefs.bean_filter.list_filter, "all");

        // replace_snapshot must preserve user_preferences
        let empty = cofestory_core::SyncSnapshot::empty(chrono::Utc::now());
        repo2.replace_snapshot(&empty).await.unwrap();
        assert!(repo2.list_beans().await.unwrap().is_empty());
        assert_eq!(
            repo2
                .load_user_preferences()
                .await
                .unwrap()
                .bean_filter
                .search_q,
            "gesha"
        );
    }

    #[tokio::test]
    async fn ai_tools_crud_read_only_and_no_delete_enforcement() {
        let repo = SqliteRepository::connect_in_memory().await.unwrap();

        let rw_specs = cofestory_tool_specs(false);
        let ro_specs = cofestory_tool_specs(true);
        assert!(rw_specs.iter().any(|s| s.name == "create_recipe"));
        assert!(rw_specs.iter().any(|s| s.name == "update_recipe"));
        assert!(!rw_specs.iter().any(|s| s.name.starts_with("delete_")));
        assert!(ro_specs.iter().all(|s| !s.is_write));
        assert!(ro_specs.iter().any(|s| s.name == "list_recipes"));

        // Create & update recipe
        let r_out = execute_cofestory_tool(
            &repo,
            false,
            "create_recipe",
            &serde_json::json!({
                "name": "AI V60",
                "dripper": "Hario V60",
                "ref_coffee_g": 15.0,
                "description": "Sweet balanced cup",
                "water_recommendation": { "kind": "ppm", "value": "80" },
                "pours": [
                    { "water_g": 45.0, "interval_sec": 45, "flow_rate_g_per_sec": 4.5, "pour_method": "center" },
                    { "water_g": 195.0, "interval_sec": 90, "pour_method": "circle" }
                ]
            }),
        )
        .await;
        assert!(!r_out.is_error && r_out.mutated);
        let recipe_id = r_out.result_json["id"].as_str().unwrap().to_string();

        let r_upd = execute_cofestory_tool(
            &repo,
            false,
            "update_recipe",
            &serde_json::json!({ "id": recipe_id, "description": "Updated by AI" }),
        )
        .await;
        assert!(!r_upd.is_error && r_upd.mutated);
        assert_eq!(r_upd.result_json["description"], "Updated by AI");
        assert_eq!(r_upd.result_json["name"], "AI V60");

        // Create bean with lossless image directly in repo, then update via AI preserving image
        let img = "data:image/png;base64,iVBORw0KGgo=";
        let bean = repo
            .create_bean(CreateBeanRequest {
                name: "Colombia Pink Bourbon".to_string(),
                image_data_url: Some(img.to_string()),
                ..CreateBeanRequest::default()
            })
            .await
            .unwrap();
        let b_upd = execute_cofestory_tool(
            &repo,
            false,
            "update_bean",
            &serde_json::json!({ "id": bean.id.to_string(), "flavor_notes": "Pink grapefruit, honey" }),
        )
        .await;
        assert!(!b_upd.is_error && b_upd.mutated);
        assert_eq!(b_upd.result_json["has_image"], true);
        assert!(b_upd.result_json.get("image_data_url").is_none());
        assert_eq!(
            repo.get_bean(bean.id)
                .await
                .unwrap()
                .image_data_url
                .as_deref(),
            Some(img)
        );

        // Read-only mode blocks writes even if invoked directly
        let blocked = execute_cofestory_tool(
            &repo,
            true,
            "create_equipment",
            &serde_json::json!({ "kind": "dripper", "name": "Blocked Dripper" }),
        )
        .await;
        assert!(blocked.is_error && !blocked.mutated);

        // Delete tools are always rejected
        let del_out = execute_cofestory_tool(
            &repo,
            false,
            "delete_recipe",
            &serde_json::json!({ "id": recipe_id }),
        )
        .await;
        assert!(del_out.is_error && !del_out.mutated);
    }

    #[tokio::test]
    async fn mcp_protocol_negotiation_and_openapi_spec() {
        let repo = SqliteRepository::connect_in_memory().await.unwrap();

        let init_new = handle_mcp_request(
            &repo,
            false,
            &serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2025-03-26" }
            }),
        )
        .await;
        assert_eq!(
            init_new.response.unwrap()["result"]["protocolVersion"],
            "2025-03-26"
        );

        let init_old = handle_mcp_request(
            &repo,
            false,
            &serde_json::json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "initialize",
                "params": { "protocolVersion": "2024-11-05" }
            }),
        )
        .await;
        assert_eq!(
            init_old.response.unwrap()["result"]["protocolVersion"],
            "2024-11-05"
        );

        let notif = handle_mcp_request(
            &repo,
            false,
            &serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        )
        .await;
        assert!(notif.response.is_none());

        let ro_tools = handle_mcp_request(
            &repo,
            true,
            &serde_json::json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }),
        )
        .await;
        let tool_names: Vec<String> = ro_tools.response.unwrap()["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str().map(ToOwned::to_owned))
            .collect();
        assert!(tool_names.contains(&"list_recipes".to_string()));
        assert!(!tool_names.contains(&"create_recipe".to_string()));

        let rw_spec = build_openapi_spec("https://coffee.example.com", false, true);
        assert_eq!(rw_spec["openapi"], "3.1.0");
        assert!(rw_spec["paths"]["/api/ai/v1/recipes"].get("post").is_some());
        assert!(
            rw_spec["paths"]["/api/ai/v1/recipes/{id}"]
                .get("delete")
                .is_none()
        );
        assert!(rw_spec["components"]["securitySchemes"]["bearerAuth"].is_object());

        let ro_spec = build_openapi_spec("https://coffee.example.com", true, false);
        assert!(ro_spec["paths"]["/api/ai/v1/recipes"].get("post").is_none());
        assert!(ro_spec["paths"]["/api/ai/v1/recipes"].get("get").is_some());
        assert!(ro_spec.get("security").is_none());
    }

    #[tokio::test]
    async fn ai_service_local_llm_probe_tool_call_and_remote_token_vault() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let mock = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = mock.local_addr().unwrap().port();
        let base_url = format!("http://127.0.0.1:{port}/v1");

        let server_task = tokio::spawn(async move {
            let mut chat_round = 0usize;
            for _ in 0..4 {
                let Ok((mut stream, _)) = mock.accept().await else {
                    break;
                };
                let mut buf = vec![0u8; 65536];
                let mut total = 0usize;
                let mut header_end: Option<usize> = None;
                let mut content_len: usize = 0;
                loop {
                    let n = stream.read(&mut buf[total..]).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    total += n;
                    if header_end.is_none()
                        && let Some(pos) = buf[..total].windows(4).position(|w| w == b"\r\n\r\n")
                    {
                        header_end = Some(pos + 4);
                        let hdr = String::from_utf8_lossy(&buf[..pos]);
                        for line in hdr.lines() {
                            if let Some((k, v)) = line.split_once(':')
                                && k.eq_ignore_ascii_case("content-length")
                            {
                                content_len = v.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                    if let Some(he) = header_end
                        && total >= he + content_len
                    {
                        break;
                    }
                }
                let req = String::from_utf8_lossy(&buf[..total]).to_string();
                let first = req.lines().next().unwrap_or("");
                let resp_body = if first.starts_with("GET /v1/models ") {
                    r#"{"data":[{"id":"llama3.2"},{"id":"qwen2.5:7b"}]}"#.to_string()
                } else if first.starts_with("POST /v1/chat/completions ") {
                    chat_round += 1;
                    if chat_round == 1 {
                        // Return JSON object arguments (common in Ollama/LM Studio)
                        serde_json::json!({
                            "choices": [{
                                "message": {
                                    "role": "assistant",
                                    "tool_calls": [{
                                        "id": "call_1",
                                        "type": "function",
                                        "function": {
                                            "name": "create_equipment",
                                            "arguments": { "kind": "dripper", "name": "Origami S" }
                                        }
                                    }]
                                }
                            }]
                        })
                        .to_string()
                    } else {
                        serde_json::json!({
                            "choices": [{
                                "message": {
                                    "role": "assistant",
                                    "content": "Origami S 드리퍼를 등록했습니다."
                                }
                            }]
                        })
                        .to_string()
                    }
                } else {
                    "{}".to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                    resp_body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            }
        });

        let repo = std::sync::Arc::new(SqliteRepository::connect_in_memory().await.unwrap());
        let secrets = std::sync::Arc::new(MemorySecretStore::new());
        let ai = AiService::new(
            std::sync::Arc::clone(&repo),
            secrets,
            AiProviderEndpoints::default(),
        );

        let probe = ai
            .probe_local_llm(cofestory_core::LocalLlmProbeRequest {
                base_url: base_url.clone(),
                api_key: None,
            })
            .await
            .unwrap();
        assert!(probe.reachable);
        assert_eq!(probe.models, vec!["llama3.2", "qwen2.5:7b"]);

        let updated = ai
            .update_config(
                cofestory_core::UpdateAiConfigRequest {
                    active_provider: Some(cofestory_core::AiProvider::LocalLlm),
                    model: Some("qwen2.5:7b".to_string()),
                    local_llm_base_url: Some(base_url),
                    ..Default::default()
                },
                cofestory_core::AiRuntimeInfoDto::default(),
            )
            .await
            .unwrap();
        assert_eq!(updated.local_llm_model, "qwen2.5:7b");

        let chat = ai
            .chat(cofestory_core::AiChatRequest {
                messages: vec![cofestory_core::AiChatMessage {
                    role: cofestory_core::AiChatRole::User,
                    content: "Origami S 드리퍼 등록해줘".to_string(),
                    attachments: Vec::new(),
                }],
                provider: Some(cofestory_core::AiProvider::LocalLlm),
                model: None,
                thinking_level: None,
            })
            .await
            .unwrap();
        assert!(chat.mutated);
        assert_eq!(chat.reply, "Origami S 드리퍼를 등록했습니다.");
        assert_eq!(repo.list_equipment(None).await.unwrap().len(), 1);

        // Remote Bearer token generation & masking (never returned from get_config)
        let generated = ai
            .generate_remote_api_token(cofestory_core::AiRuntimeInfoDto::default())
            .await
            .unwrap();
        assert!(generated.token.starts_with("cofestory_"));
        assert!(generated.config.runtime.has_remote_api_token);
        let cfg_json = serde_json::to_string(&generated.config).unwrap();
        assert!(!cfg_json.contains(&generated.token));
        assert_eq!(
            ai.effective_remote_api_token(None).unwrap().as_str(),
            generated.token
        );
        ai.delete_remote_api_token(cofestory_core::AiRuntimeInfoDto::default())
            .await
            .unwrap();
        assert!(ai.effective_remote_api_token(None).is_none());

        server_task.abort();
    }

    #[tokio::test]
    async fn grinder_calibration_and_recipe_field_prefs_round_trip() {
        let repo = SqliteRepository::connect_in_memory().await.unwrap();
        let cal = cofestory_core::GrinderClickCalibration {
            max_clicks: Some(60.0),
            calibration_points: vec![
                cofestory_core::GrinderCalibrationPoint {
                    click: 10.0,
                    micron: 300,
                },
                cofestory_core::GrinderCalibrationPoint {
                    click: 25.0,
                    micron: 750,
                },
                cofestory_core::GrinderCalibrationPoint {
                    click: 40.0,
                    micron: 1200,
                },
            ],
        };
        let created = repo
            .create_equipment(cofestory_core::CreateEquipmentRequest {
                kind: EquipmentKind::Grinder,
                name: "Comandante C40".to_string(),
                is_switch: false,
                dripper_shape: None,
                filter_shape: None,
                grinder_calibration: Some(cal.clone()),
                memo: Some("Red Clix 미장착".to_string()),
            })
            .await
            .unwrap();
        assert_eq!(created.grinder_calibration, Some(cal.clone()));

        let listed = repo
            .list_equipment(Some(EquipmentKind::Grinder))
            .await
            .unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].grinder_calibration, Some(cal.clone()));

        let snapshot = repo.export_snapshot().await.unwrap();
        let repo2 = SqliteRepository::connect_in_memory().await.unwrap();
        repo2
            .import_database(&cofestory_core::DbImportRequest {
                mode: cofestory_core::DbImportMode::Replace,
                snapshot,
            })
            .await
            .unwrap();
        let imported = repo2.get_equipment(created.id).await.unwrap();
        assert_eq!(imported.grinder_calibration, Some(cal));

        let mut prefs = cofestory_core::UserPreferences::default();
        prefs.recipe_fields.equip_grinder = false;
        repo.save_user_preferences(&prefs).await.unwrap();
        let loaded = repo.load_user_preferences().await.unwrap();
        assert!(!loaded.recipe_fields.equip_grinder);
    }

    #[tokio::test]
    async fn ai_cloud_model_discovery_thinking_level_and_attachment_errors() {
        use std::sync::{Arc, Mutex};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let captured: Arc<Mutex<Vec<serde_json::Value>>> = Arc::new(Mutex::new(Vec::new()));
        let cap_srv = Arc::clone(&captured);

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let mut buf = vec![0u8; 65_536];
                let mut total = 0usize;
                let mut header_end = None;
                let mut content_len = 0usize;
                while let Ok(n) = stream.read(&mut buf[total..]).await {
                    if n == 0 {
                        break;
                    }
                    total += n;
                    if header_end.is_none()
                        && let Some(pos) = buf[..total].windows(4).position(|w| w == b"\r\n\r\n")
                    {
                        header_end = Some(pos + 4);
                        let hdr = String::from_utf8_lossy(&buf[..pos]);
                        for line in hdr.lines() {
                            if let Some((k, v)) = line.split_once(':')
                                && k.eq_ignore_ascii_case("content-length")
                            {
                                content_len = v.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                    if let Some(he) = header_end
                        && total >= he + content_len
                    {
                        break;
                    }
                }
                let raw_req = String::from_utf8_lossy(&buf[..total]).to_string();
                let first = raw_req.lines().next().unwrap_or("");
                let body_str = header_end.map(|he| &raw_req[he..]).unwrap_or("");
                let body_json: serde_json::Value =
                    serde_json::from_str(body_str).unwrap_or(serde_json::Value::Null);

                let (status_line, resp_body) = if first.starts_with("GET /anthropic/models ") {
                    (
                        "200 OK",
                        serde_json::json!({
                            "data": [
                                { "id": "claude-sonnet-4-20250514", "display_name": "Claude Sonnet 4" },
                                { "id": "claude-opus-4-20250514", "display_name": "Claude Opus 4" }
                            ]
                        })
                        .to_string(),
                    )
                } else if first.starts_with("POST /anthropic/messages ") {
                    cap_srv.lock().unwrap().push(body_json);
                    (
                        "200 OK",
                        serde_json::json!({
                            "content": [{ "type": "text", "text": "Anthropic ok" }]
                        })
                        .to_string(),
                    )
                } else if first.starts_with("GET /gemini/models?") {
                    (
                        "200 OK",
                        serde_json::json!({
                            "models": [
                                {
                                    "name": "models/gemini-2.5-flash",
                                    "displayName": "Gemini 2.5 Flash",
                                    "supportedGenerationMethods": ["generateContent"]
                                },
                                {
                                    "name": "models/embedding-001",
                                    "displayName": "Embedding",
                                    "supportedGenerationMethods": ["embedContent"]
                                }
                            ]
                        })
                        .to_string(),
                    )
                } else if first.starts_with("POST /gemini/models/") {
                    cap_srv.lock().unwrap().push(body_json);
                    (
                        "200 OK",
                        serde_json::json!({
                            "candidates": [{
                                "content": { "parts": [{ "text": "Gemini ok" }] }
                            }]
                        })
                        .to_string(),
                    )
                } else if first.starts_with("GET /openai/models ") {
                    (
                        "200 OK",
                        serde_json::json!({
                            "data": [
                                { "id": "gpt-4o-mini" },
                                { "id": "o3-mini" },
                                { "id": "text-embedding-3-small" }
                            ]
                        })
                        .to_string(),
                    )
                } else if first.starts_with("POST /openai/chat ") {
                    let has_effort = body_json.get("reasoning_effort").is_some();
                    cap_srv.lock().unwrap().push(body_json);
                    if has_effort {
                        (
                            "400 Bad Request",
                            serde_json::json!({
                                "error": { "message": "Unrecognized request argument: reasoning_effort" }
                            })
                            .to_string(),
                        )
                    } else {
                        (
                            "200 OK",
                            serde_json::json!({
                                "choices": [{ "message": { "role": "assistant", "content": "OpenAI fallback ok" } }]
                            })
                            .to_string(),
                        )
                    }
                } else if first.starts_with("POST /local/v1/chat/completions ") {
                    if body_str.contains("image_url") {
                        (
                            "400 Bad Request",
                            serde_json::json!({
                                "error": { "message": "This model does not support image input" }
                            })
                            .to_string(),
                        )
                    } else {
                        (
                            "200 OK",
                            serde_json::json!({
                                "choices": [{ "message": { "role": "assistant", "content": "Local text ok" } }]
                            })
                            .to_string(),
                        )
                    }
                } else {
                    ("404 Not Found", "{}".to_string())
                };

                let resp = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                    resp_body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            }
        });

        let repo = Arc::new(SqliteRepository::connect_in_memory().await.unwrap());
        let secrets = Arc::new(MemorySecretStore::new());
        let ai = AiService::new(
            Arc::clone(&repo),
            secrets,
            AiProviderEndpoints {
                anthropic_messages_url: format!("http://{addr}/anthropic/messages"),
                anthropic_models_url: format!("http://{addr}/anthropic/models"),
                gemini_api_base: format!("http://{addr}/gemini/models"),
                openai_chat_url: format!("http://{addr}/openai/chat"),
                openai_models_url: format!("http://{addr}/openai/models"),
            },
        );

        // Save keys + thinking level
        let cfg = ai
            .update_config(
                cofestory_core::UpdateAiConfigRequest {
                    active_provider: Some(cofestory_core::AiProvider::Anthropic),
                    api_key: Some("sk-ant-test".to_string()),
                    key_provider: Some(cofestory_core::AiProvider::Anthropic),
                    thinking_level: Some(cofestory_core::AiThinkingLevel::Low),
                    local_llm_base_url: Some(format!("http://{addr}/local/v1")),
                    ..Default::default()
                },
                cofestory_core::AiRuntimeInfoDto::default(),
            )
            .await
            .unwrap();
        assert_eq!(cfg.thinking_level, cofestory_core::AiThinkingLevel::Low);

        // Cloud model discovery: Anthropic
        let anth_models = ai
            .list_models(cofestory_core::AiModelsRequest {
                provider: cofestory_core::AiProvider::Anthropic,
                ..Default::default()
            })
            .await
            .unwrap();
        assert!(anth_models.ok);
        assert_eq!(anth_models.models.len(), 2);
        assert_eq!(
            anth_models.models[1].display_name.as_deref(),
            Some("Claude Sonnet 4")
        );

        // Cloud model discovery: Gemini (filters out embedContent, strips models/)
        let gem_models = ai
            .list_models(cofestory_core::AiModelsRequest {
                provider: cofestory_core::AiProvider::Gemini,
                api_key: Some("gem-key".to_string()),
                base_url: None,
            })
            .await
            .unwrap();
        assert!(gem_models.ok);
        assert_eq!(gem_models.models.len(), 1);
        assert_eq!(gem_models.models[0].id, "gemini-2.5-flash");

        // Cloud model discovery: OpenAI (filters out embeddings)
        let oai_models = ai
            .list_models(cofestory_core::AiModelsRequest {
                provider: cofestory_core::AiProvider::OpenAi,
                api_key: Some("sk-oai-test".to_string()),
                base_url: None,
            })
            .await
            .unwrap();
        assert!(oai_models.ok);
        assert_eq!(oai_models.models.len(), 2);
        assert!(!oai_models.models.iter().any(|m| m.id.contains("embedding")));

        // Anthropic sends thinking budget + base64 image block
        let img = cofestory_core::AiAttachment {
            name: "roast.png".to_string(),
            mime_type: "image/png".to_string(),
            text_content: None,
            data_url: Some("data:image/png;base64,iVBORw0KGgo=".to_string()),
            size_bytes: 8,
        };
        let anth_resp = ai
            .chat(cofestory_core::AiChatRequest {
                messages: vec![cofestory_core::AiChatMessage {
                    role: cofestory_core::AiChatRole::User,
                    content: "이 사진 분석해줘".to_string(),
                    attachments: vec![img.clone()],
                }],
                provider: Some(cofestory_core::AiProvider::Anthropic),
                model: None,
                thinking_level: Some(cofestory_core::AiThinkingLevel::Low),
            })
            .await
            .unwrap();
        assert_eq!(anth_resp.reply, "Anthropic ok");

        // Gemini sends thinkingConfig + inlineData
        ai.update_config(
            cofestory_core::UpdateAiConfigRequest {
                api_key: Some("gem-key".to_string()),
                key_provider: Some(cofestory_core::AiProvider::Gemini),
                ..Default::default()
            },
            cofestory_core::AiRuntimeInfoDto::default(),
        )
        .await
        .unwrap();
        let gem_resp = ai
            .chat(cofestory_core::AiChatRequest {
                messages: vec![cofestory_core::AiChatMessage {
                    role: cofestory_core::AiChatRole::User,
                    content: "확인해줘".to_string(),
                    attachments: vec![img.clone()],
                }],
                provider: Some(cofestory_core::AiProvider::Gemini),
                model: None,
                thinking_level: Some(cofestory_core::AiThinkingLevel::Medium),
            })
            .await
            .unwrap();
        assert_eq!(gem_resp.reply, "Gemini ok");

        // OpenAI retries cleanly without reasoning_effort when model rejects it
        ai.update_config(
            cofestory_core::UpdateAiConfigRequest {
                api_key: Some("sk-oai-test".to_string()),
                key_provider: Some(cofestory_core::AiProvider::OpenAi),
                ..Default::default()
            },
            cofestory_core::AiRuntimeInfoDto::default(),
        )
        .await
        .unwrap();
        let oai_resp = ai
            .chat(cofestory_core::AiChatRequest {
                messages: vec![cofestory_core::AiChatMessage {
                    role: cofestory_core::AiChatRole::User,
                    content: "테스트".to_string(),
                    attachments: vec![],
                }],
                provider: Some(cofestory_core::AiProvider::OpenAi),
                model: None,
                thinking_level: Some(cofestory_core::AiThinkingLevel::High),
            })
            .await
            .unwrap();
        assert_eq!(oai_resp.reply, "OpenAI fallback ok");

        {
            let log = captured.lock().unwrap();
            assert_eq!(log[0]["thinking"]["budget_tokens"], 1024);
            assert_eq!(log[0]["messages"][0]["content"][1]["type"], "image");
            assert_eq!(
                log[1]["generationConfig"]["thinkingConfig"]["thinkingBudget"],
                4096
            );
            assert_eq!(
                log[1]["contents"][0]["parts"][1]["inlineData"]["mimeType"],
                "image/png"
            );
            assert_eq!(log[2]["reasoning_effort"], "high");
            assert!(log[3].get("reasoning_effort").is_none());
        }

        // Local LLM text attachment succeeds
        let txt_att = cofestory_core::AiAttachment {
            name: "recipe.txt".to_string(),
            mime_type: "text/plain".to_string(),
            text_content: Some("V60 15g / 240g".to_string()),
            data_url: None,
            size_bytes: 14,
        };
        let local_txt = ai
            .chat(cofestory_core::AiChatRequest {
                messages: vec![cofestory_core::AiChatMessage {
                    role: cofestory_core::AiChatRole::User,
                    content: "요약해줘".to_string(),
                    attachments: vec![txt_att],
                }],
                provider: Some(cofestory_core::AiProvider::LocalLlm),
                model: None,
                thinking_level: None,
            })
            .await
            .unwrap();
        assert_eq!(local_txt.reply, "Local text ok");

        // Local LLM Vision error returns friendly Korean guidance
        let local_img_err = ai
            .chat(cofestory_core::AiChatRequest {
                messages: vec![cofestory_core::AiChatMessage {
                    role: cofestory_core::AiChatRole::User,
                    content: "이미지 봐줘".to_string(),
                    attachments: vec![img],
                }],
                provider: Some(cofestory_core::AiProvider::LocalLlm),
                model: Some("llama3.2".to_string()),
                thinking_level: None,
            })
            .await
            .unwrap_err();
        let err_msg = local_img_err.to_string();
        assert!(err_msg.contains("Vision") && err_msg.contains("llama3.2"));

        // Local LLM PDF attachment returns friendly Korean guidance
        let pdf_att = cofestory_core::AiAttachment {
            name: "spec.pdf".to_string(),
            mime_type: "application/pdf".to_string(),
            text_content: None,
            data_url: Some("data:application/pdf;base64,JVBERi0xLjQ=".to_string()),
            size_bytes: 8,
        };
        let local_pdf_err = ai
            .chat(cofestory_core::AiChatRequest {
                messages: vec![cofestory_core::AiChatMessage {
                    role: cofestory_core::AiChatRole::User,
                    content: "PDF 읽어줘".to_string(),
                    attachments: vec![pdf_att],
                }],
                provider: Some(cofestory_core::AiProvider::LocalLlm),
                model: None,
                thinking_level: None,
            })
            .await
            .unwrap_err();
        assert!(local_pdf_err.to_string().contains("바이너리 파일"));

        server_task.abort();
    }

    fn bean_req(name: &str) -> CreateBeanRequest {
        CreateBeanRequest {
            name: name.to_string(),
            ..CreateBeanRequest::default()
        }
    }

    #[tokio::test]
    async fn bean_archive_numbers_are_sequential_never_reused_and_toggleable() {
        let repo = SqliteRepository::connect_in_memory().await.unwrap();
        let b1 = repo.create_bean(bean_req("One")).await.unwrap();
        let b2 = repo.create_bean(bean_req("Two")).await.unwrap();
        assert_eq!((b1.archive_number, b2.archive_number), (Some(1), Some(2)));

        repo.delete_bean(b1.id).await.unwrap();
        let b3 = repo.create_bean(bean_req("Three")).await.unwrap();
        assert_eq!(b3.archive_number, Some(3));

        let mut prefs = repo.load_user_preferences().await.unwrap();
        prefs.bean_archive_numbering = false;
        repo.save_user_preferences(&prefs).await.unwrap();
        let unnumbered = repo.create_bean(bean_req("Unnumbered")).await.unwrap();
        assert_eq!(unnumbered.archive_number, None);

        prefs.bean_archive_numbering = true;
        repo.save_user_preferences(&prefs).await.unwrap();
        let b4 = repo.create_bean(bean_req("Four")).await.unwrap();
        assert_eq!(b4.archive_number, Some(4));

        let updated = repo
            .update_bean(b4.id, b4.to_update_request(true))
            .await
            .unwrap();
        assert_eq!(updated.archive_number, Some(4));
        assert_eq!(repo.get_bean(b4.id).await.unwrap(), updated);
        assert_eq!(repo.get_bean(unnumbered.id).await.unwrap(), unnumbered);
    }

    #[tokio::test]
    async fn concurrent_bean_creation_allocates_unique_archive_numbers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("concurrent.db");
        // Two pools on one file stand in for the server and an external `--mcp` process.
        let a = SqliteRepository::connect_path(&path).await.unwrap();
        let b = SqliteRepository::connect_path(&path).await.unwrap();
        let tasks: Vec<_> = (0..12)
            .map(|i| {
                let repo = if i % 2 == 0 { a.clone() } else { b.clone() };
                tokio::spawn(async move { repo.create_bean(bean_req(&format!("B{i}"))).await })
            })
            .collect();
        let mut numbers = Vec::new();
        for task in tasks {
            numbers.push(task.await.unwrap().unwrap().archive_number.unwrap());
        }
        numbers.sort_unstable();
        assert_eq!(numbers, (1..=12).collect::<Vec<u64>>());
    }

    #[tokio::test]
    async fn snapshot_persists_archive_numbers_and_advances_sequence() {
        let src = SqliteRepository::connect_in_memory().await.unwrap();
        src.create_bean(bean_req("One")).await.unwrap();
        let two = src.create_bean(bean_req("Two")).await.unwrap();
        let mut snapshot = src.export_snapshot().await.unwrap();

        let dst = SqliteRepository::connect_in_memory().await.unwrap();
        dst.replace_snapshot(&snapshot).await.unwrap();
        assert_eq!(dst.get_bean(two.id).await.unwrap(), two);
        let three = dst.create_bean(bean_req("Three")).await.unwrap();
        assert_eq!(three.archive_number, Some(3));

        // Older clients send no number; the stored one must survive.
        for b in &mut snapshot.beans {
            b.archive_number = None;
        }
        dst.apply_snapshot(&snapshot).await.unwrap();
        assert_eq!(dst.get_bean(two.id).await.unwrap().archive_number, Some(2));

        // Wiping all beans must not rewind the sequence.
        let empty = cofestory_core::SyncSnapshot::empty(chrono::Utc::now());
        dst.replace_snapshot(&empty).await.unwrap();
        let four = dst.create_bean(bean_req("Four")).await.unwrap();
        assert_eq!(four.archive_number, Some(4));

        // Out-of-range numbers are rejected without poisoning the sequence.
        snapshot.beans[0].archive_number = Some(u64::MAX);
        assert!(dst.apply_snapshot(&snapshot).await.is_err());
        let five = dst.create_bean(bean_req("Five")).await.unwrap();
        assert_eq!(five.archive_number, Some(5));
    }

    #[tokio::test]
    async fn migration_0014_backfills_archive_numbers_by_creation_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("legacy_beans.db");
        let repo = SqliteRepository::connect_path(&path).await.unwrap();
        let mut ids = Vec::new();
        for name in ["A", "B", "C"] {
            ids.push(repo.create_bean(bean_req(name)).await.unwrap().id);
        }
        drop(repo);

        // Revert to the v0.4.3 schema, with creation order C, A, B.
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
        let triggers: Vec<String> =
            sqlx::query_scalar("SELECT name FROM sqlite_master WHERE type = 'trigger'")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(triggers.len(), 18);
        for name in triggers {
            sqlx::query(&format!("DROP TRIGGER {name}"))
                .execute(&pool)
                .await
                .unwrap();
        }
        for sql in [
            "DROP TABLE db_revision",
            "DROP TABLE app_sequences",
            "ALTER TABLE beans DROP COLUMN archive_number",
            "DELETE FROM _sqlx_migrations WHERE version = 14",
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        for (id, created) in [(ids[2], "01"), (ids[0], "02"), (ids[1], "03")] {
            sqlx::query("UPDATE beans SET created_at = ?1 WHERE id = ?2")
                .bind(format!("2026-01-{created}T00:00:00+00:00"))
                .bind(id.to_string())
                .execute(&pool)
                .await
                .unwrap();
        }
        pool.close().await;

        let repo = SqliteRepository::connect_path(&path).await.unwrap();
        for (id, expected) in [(ids[2], 1), (ids[0], 2), (ids[1], 3)] {
            assert_eq!(
                repo.get_bean(id).await.unwrap().archive_number,
                Some(expected)
            );
        }
        let next = repo.create_bean(bean_req("D")).await.unwrap();
        assert_eq!(next.archive_number, Some(4));
    }

    #[tokio::test]
    async fn db_revision_increments_on_every_mutation_only() {
        let repo = SqliteRepository::connect_in_memory().await.unwrap();
        let mut last = repo.get_db_revision().await.unwrap();
        assert!(last >= 1);

        let bean = repo.create_bean(bean_req("Rev")).await.unwrap();
        let rev = repo.get_db_revision().await.unwrap();
        assert!(rev > last, "create");
        last = rev;

        repo.update_bean(bean.id, bean.to_update_request(true))
            .await
            .unwrap();
        let rev = repo.get_db_revision().await.unwrap();
        assert!(rev > last, "update");
        last = rev;

        repo.list_beans().await.unwrap();
        assert_eq!(repo.get_db_revision().await.unwrap(), last, "read");

        repo.delete_bean(bean.id).await.unwrap();
        let rev = repo.get_db_revision().await.unwrap();
        assert!(rev > last, "delete");
        last = rev;

        repo.save_user_preferences(&cofestory_core::UserPreferences::default())
            .await
            .unwrap();
        let rev = repo.get_db_revision().await.unwrap();
        assert!(rev > last, "preferences");
        last = rev;

        repo.create_recipe(sample_recipe_req("Rev")).await.unwrap();
        assert!(repo.get_db_revision().await.unwrap() > last, "recipe");
    }

    #[tokio::test]
    async fn ai_tools_look_up_beans_by_archive_number() {
        let repo = SqliteRepository::connect_in_memory().await.unwrap();
        repo.create_bean(bean_req("Ethiopia")).await.unwrap();
        repo.create_bean(bean_req("Kenya Lot #1")).await.unwrap();

        for args in [
            serde_json::json!({ "archive_number": 1 }),
            serde_json::json!({ "archive_number": "#1" }),
            serde_json::json!({ "archive_number": 1, "name": "Kenya" }),
            serde_json::json!({ "name": "#1" }),
            serde_json::json!({ "name": "#1 - Ethiopia" }),
            serde_json::json!({ "name": "ethio" }),
        ] {
            let out = execute_cofestory_tool(&repo, true, "get_bean", &args).await;
            assert!(!out.is_error, "{args}: {}", out.summary);
            assert_eq!(out.result_json["name"], "Ethiopia", "{args}");
            assert_eq!(out.result_json["archive_number"], 1);
            assert_eq!(out.result_json["display_name"], "#1 - Ethiopia");
        }
        for args in [
            serde_json::json!({ "archive_number": 99 }),
            serde_json::json!({ "archive_number": -1 }),
            serde_json::json!({}),
        ] {
            let out = execute_cofestory_tool(&repo, true, "get_bean", &args).await;
            assert!(out.is_error, "{args}");
        }

        for (args, expected) in [
            (serde_json::json!({ "archive_number": 2 }), 1),
            (serde_json::json!({ "query": "2" }), 1),
            (serde_json::json!({ "query": "#2" }), 1),
            // Matches bean #1 by number and "Kenya Lot #1" by name.
            (serde_json::json!({ "query": "#1" }), 2),
            (serde_json::json!({ "archive_number": null }), 2),
        ] {
            let out = execute_cofestory_tool(&repo, true, "list_beans", &args).await;
            let beans = out.result_json["beans"].as_array().unwrap();
            assert_eq!(beans.len(), expected, "{args}");
        }

        let mut prefs = repo.load_user_preferences().await.unwrap();
        prefs.bean_archive_numbering = false;
        repo.save_user_preferences(&prefs).await.unwrap();
        let out = execute_cofestory_tool(
            &repo,
            true,
            "get_bean",
            &serde_json::json!({ "archive_number": 1 }),
        )
        .await;
        assert_eq!(out.result_json["display_name"], "Ethiopia");
    }

    fn milk() -> RecipeAdditive {
        RecipeAdditive {
            name: "우유".to_string(),
            amount: 120.0,
            unit: "ml".to_string(),
            temp_c: Some(60.0),
            timing: AdditiveTiming::AfterBrew,
            note: Some("스팀".to_string()),
        }
    }

    #[tokio::test]
    async fn variation_recipe_crud_and_snapshot_round_trip() {
        let repo = SqliteRepository::connect_in_memory().await.unwrap();
        let plain = repo
            .create_recipe(sample_recipe_req("Plain"))
            .await
            .unwrap();
        assert_eq!(plain.recipe_category, RecipeCategory::Filter);

        let created = repo
            .create_recipe(CreateRecipeRequest {
                additives: vec![milk()],
                ..sample_recipe_req("Latte")
            })
            .await
            .unwrap();
        assert_eq!(created.recipe_category, RecipeCategory::Variation);
        assert_eq!(repo.get_recipe(created.id).await.unwrap(), created);

        let mut req: UpdateRecipeRequest =
            serde_json::from_value(serde_json::to_value(&created).unwrap()).unwrap();
        req.additives.push(RecipeAdditive {
            name: "시럽".to_string(),
            timing: AdditiveTiming::BeforeBrew,
            temp_c: None,
            ..milk()
        });
        let updated = repo.update_recipe(created.id, req.clone()).await.unwrap();
        assert_eq!(updated.additives.len(), 2);
        assert_eq!(repo.get_recipe(created.id).await.unwrap(), updated);

        // LWW sync: insert on a new device, then overwrite the older copy.
        let dir = tempfile::tempdir().unwrap();
        let backend = CloudBackendConfig::LocalFs {
            root: dir.path().to_string_lossy().to_string(),
        };
        let other = SqliteRepository::connect_in_memory().await.unwrap();
        CloudSyncService::sync(&repo, &backend).await.unwrap();
        CloudSyncService::sync(&other, &backend).await.unwrap();
        assert_eq!(other.get_recipe(created.id).await.unwrap(), updated);

        req.additives.clear();
        req.recipe_category = RecipeCategory::Filter;
        let reverted = other.update_recipe(created.id, req).await.unwrap();
        assert!(!reverted.is_variation());
        CloudSyncService::sync(&other, &backend).await.unwrap();
        CloudSyncService::sync(&repo, &backend).await.unwrap();
        assert_eq!(repo.get_recipe(created.id).await.unwrap(), reverted);
    }

    #[tokio::test]
    async fn ai_tools_support_recipe_category_and_additives() {
        let repo = SqliteRepository::connect_in_memory().await.unwrap();
        repo.create_recipe(sample_recipe_req("Plain"))
            .await
            .unwrap();
        let run = async |tool: &str, args: serde_json::Value| {
            execute_cofestory_tool(&repo, false, tool, &args).await
        };
        let create_args = |additives: serde_json::Value| {
            serde_json::json!({
                "name": "Latte", "dripper": "V60", "ref_coffee_g": 15.0,
                "pours": [{ "water_g": 200.0 }], "additives": additives
            })
        };

        let out = run(
            "create_recipe",
            create_args(serde_json::json!([
                { "name": "우유", "amount": 120, "unit": "ml", "temp_c": 60 },
                { "name": "시럽", "amount": 10, "timing": "before_brew" }
            ])),
        )
        .await;
        assert!(!out.is_error, "{}", out.summary);
        assert_eq!(out.result_json["recipe_category"], "variation");
        assert_eq!(out.result_json["additives"][0]["timing"], "after_brew");
        assert_eq!(out.result_json["additives"][1]["unit"], "g");
        let id = out.result_json["id"].clone();

        for (category, name) in [("variation", "Latte"), ("filter", "Plain")] {
            let out = run(
                "list_recipes",
                serde_json::json!({ "recipe_category": category }),
            )
            .await;
            let recipes = out.result_json["recipes"].as_array().unwrap();
            assert_eq!(recipes.len(), 1);
            assert_eq!(recipes[0]["name"], name);
            assert_eq!(recipes[0]["recipe_category"], category);
            assert!(recipes[0]["additives"].is_array());
        }

        // Unrelated updates keep the additives; an explicit empty list removes them.
        let out = run(
            "update_recipe",
            serde_json::json!({ "id": id, "memo": "hi" }),
        )
        .await;
        assert_eq!(out.result_json["additives"].as_array().unwrap().len(), 2);
        let out = run(
            "update_recipe",
            serde_json::json!({ "id": id, "recipe_category": "filter", "additives": [] }),
        )
        .await;
        assert_eq!(out.result_json["recipe_category"], "filter");
        assert_eq!(out.result_json["additives"], serde_json::json!([]));

        for additives in [
            serde_json::json!([{ "amount": 1 }]),
            serde_json::json!([{ "name": "우유" }]),
            serde_json::json!([{ "name": "우유", "amount": 0 }]),
            serde_json::json!([{ "name": "우유", "amount": 1, "timing": "later" }]),
            serde_json::json!("우유"),
        ] {
            let out = run("create_recipe", create_args(additives.clone())).await;
            assert!(out.is_error, "{additives}");
        }
        let out = run(
            "list_recipes",
            serde_json::json!({ "recipe_category": "tea" }),
        )
        .await;
        assert!(out.is_error);

        let spec = build_openapi_spec("https://coffee.example.com", false, true);
        let props = &spec["paths"]["/api/ai/v1/recipes"]["post"]["requestBody"]["content"]["application/json"]
            ["schema"]["properties"];
        assert_eq!(props["recipe_category"]["enum"][1], "variation");
        assert_eq!(props["additives"]["type"], "array");
    }
}
