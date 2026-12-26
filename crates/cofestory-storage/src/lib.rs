//! Storage repository trait, SQLite (`sqlx`) implementation, and OpenDAL cloud sync for CofeStory.

pub mod error;
pub mod repository;
pub mod sqlite;
pub mod sync;

pub use error::StorageError;
pub use repository::StorageRepository;
pub use sqlite::SqliteRepository;
pub use sync::{CloudSyncService, SNAPSHOT_PATH};

#[cfg(test)]
mod tests {
    use super::*;
    use cofestory_core::{
        BrewStyle, CloudBackendConfig, CreateBeanRequest, CreateCuppingNoteRequest,
        CreateRecipeRequest, CuppingScores, EquipmentKind, GrindSpec, NoteFilter, PourStep,
        RoastLevel, SwitchState, UpdateRecipeRequest,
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
        }
    }

    fn sample_recipe_req(name: &str) -> CreateRecipeRequest {
        CreateRecipeRequest {
            name: name.to_string(),
            grinder: Some("Comandante C40".to_string()),
            dripper: "Hario Switch".to_string(),
            filter: Some("Cafec Abaca".to_string()),
            brew_style: BrewStyle::Hot,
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
                    ..simple_pour(1, 45.0, 0)
                },
                simple_pour(2, 60.0, 45),
                simple_pour(3, 60.0, 45),
                simple_pour(4, 75.0, 45),
            ],
            memo: Some("4:6 hybrid".to_string()),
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
            scores: CuppingScores {
                aroma: 4.0,
                acidity: 4.5,
                sweetness: 4.0,
                bitterness: 2.0,
                overall_score: 88.5,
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
}
