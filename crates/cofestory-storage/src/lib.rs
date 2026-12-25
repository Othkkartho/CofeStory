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
        CloudBackendConfig, CreateCuppingNoteRequest, CreateRecipeRequest, CuppingScores,
        NoteFilter, PourStep, RoastLevel, UpdateRecipeRequest,
    };

    fn sample_recipe_req(name: &str) -> CreateRecipeRequest {
        CreateRecipeRequest {
            name: name.to_string(),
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
                    water_g: 60.0,
                    interval_sec: 45,
                },
                PourStep {
                    step_order: 3,
                    water_g: 60.0,
                    interval_sec: 45,
                },
                PourStep {
                    step_order: 4,
                    water_g: 75.0,
                    interval_sec: 45,
                },
            ],
            memo: Some("4:6 method".to_string()),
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
            bean_name: bean_name.to_string(),
            roastery: Some("Roast Lab".to_string()),
            roast_level,
            grinder_setting: "24 clicks".to_string(),
            water_temp_c: 93.0,
            total_time_sec: Some(180),
            actual_coffee_g: 16.2,
            actual_water_g: 242.0,
            scores: CuppingScores {
                aroma: 4.0,
                acidity: 4.5,
                sweetness: 4.0,
                bitterness: 2.5,
                body: 3.5,
                balance: 4.0,
                overall: 4.5,
            },
            tasting_notes: Some("Bergamot, white peach".to_string()),
            next_adjustment: Some("Try 92C".to_string()),
        }
    }

    #[tokio::test]
    async fn sqlite_crud_filter_and_soft_delete() {
        let repo = SqliteRepository::connect_in_memory().await.unwrap();

        let recipe = repo.create_recipe(sample_recipe_req("V60")).await.unwrap();
        assert_eq!(repo.list_recipes().await.unwrap().len(), 1);

        let updated = repo
            .update_recipe(
                recipe.id,
                UpdateRecipeRequest {
                    name: "V60 Revised".to_string(),
                    grinder: recipe.grinder.clone(),
                    dripper: recipe.dripper.clone(),
                    ref_coffee_g: 16.0,
                    pours: recipe.pours.clone(),
                    memo: Some("Updated".to_string()),
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.name, "V60 Revised");

        let note_eth = repo
            .create_note(sample_note_req(
                recipe.id,
                "Ethiopia Guji",
                RoastLevel::Light,
            ))
            .await
            .unwrap();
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

        let by_query = repo
            .list_notes(&NoteFilter {
                q: Some("huila".to_string()),
                ..NoteFilter::default()
            })
            .await
            .unwrap();
        assert_eq!(by_query.len(), 1);
        assert_eq!(by_query[0].bean_name, "Colombia Huila");

        // Soft delete hides note from normal queries but retains tombstone in snapshot.
        repo.delete_note(note_eth.id).await.unwrap();
        assert_eq!(
            repo.list_notes(&NoteFilter::default()).await.unwrap().len(),
            1
        );
        assert!(matches!(
            repo.get_note(note_eth.id).await,
            Err(StorageError::NoteNotFound(_))
        ));
        let snap = repo.export_snapshot().await.unwrap();
        assert_eq!(snap.cupping_notes.len(), 2);
        assert!(
            snap.cupping_notes
                .iter()
                .find(|n| n.id == note_eth.id)
                .unwrap()
                .is_deleted
        );

        // Creating a note referencing a non-existent recipe fails.
        let orphan = repo
            .create_note(sample_note_req(
                uuid::Uuid::new_v4(),
                "Orphan",
                RoastLevel::Dark,
            ))
            .await;
        assert!(matches!(orphan, Err(StorageError::RecipeNotFound(_))));
    }

    #[tokio::test]
    async fn cloud_sync_local_fs_bidirectional_lww_and_tombstone() {
        let temp_dir = tempfile::tempdir().unwrap();
        let backend = CloudBackendConfig::LocalFs {
            root: temp_dir.path().to_string_lossy().to_string(),
        };

        let device_a = SqliteRepository::connect_in_memory().await.unwrap();
        let device_b = SqliteRepository::connect_in_memory().await.unwrap();

        // Device A creates a recipe and a note, then syncs up.
        let recipe = device_a
            .create_recipe(sample_recipe_req("Kalita Wave"))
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

        // Device B syncs and receives both records.
        CloudSyncService::sync(&device_b, &backend).await.unwrap();
        assert_eq!(device_b.list_recipes().await.unwrap().len(), 1);
        assert_eq!(
            device_b
                .list_notes(&NoteFilter::default())
                .await
                .unwrap()
                .len(),
            1
        );

        // Device B soft-deletes the note and syncs.
        tokio::time::sleep(std::time::Duration::from_millis(15)).await;
        device_b.delete_note(note.id).await.unwrap();
        CloudSyncService::sync(&device_b, &backend).await.unwrap();

        // Device A syncs and receives the tombstone.
        CloudSyncService::sync(&device_a, &backend).await.unwrap();
        assert!(
            device_a
                .list_notes(&NoteFilter::default())
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(device_a.list_recipes().await.unwrap().len(), 1);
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
}
