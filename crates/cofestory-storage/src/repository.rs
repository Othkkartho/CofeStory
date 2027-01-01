use async_trait::async_trait;
use cofestory_core::{
    Bean, CreateBeanRequest, CreateCuppingNoteRequest, CreateEquipmentRequest, CreateRecipeRequest,
    CreateRoasteryRequest, CuppingNote, DbImportRequest, DbImportResultDto, EquipmentItem,
    EquipmentKind, NoteFilter, Recipe, Roastery, SyncSettings, SyncSnapshot, UpdateBeanRequest,
    UpdateCuppingNoteRequest, UpdateEquipmentRequest, UpdateRecipeRequest, UpdateRoasteryRequest,
    UserPreferences,
};
use uuid::Uuid;

use crate::error::StorageError;

/// Abstract local persistence layer for CofeStory.
#[async_trait]
pub trait StorageRepository: Send + Sync {
    async fn list_recipes(&self) -> Result<Vec<Recipe>, StorageError>;
    async fn get_recipe(&self, id: Uuid) -> Result<Recipe, StorageError>;
    async fn create_recipe(&self, req: CreateRecipeRequest) -> Result<Recipe, StorageError>;
    async fn update_recipe(
        &self,
        id: Uuid,
        req: UpdateRecipeRequest,
    ) -> Result<Recipe, StorageError>;
    async fn delete_recipe(&self, id: Uuid) -> Result<(), StorageError>;

    async fn list_notes(&self, filter: &NoteFilter) -> Result<Vec<CuppingNote>, StorageError>;
    async fn get_note(&self, id: Uuid) -> Result<CuppingNote, StorageError>;
    async fn create_note(&self, req: CreateCuppingNoteRequest)
    -> Result<CuppingNote, StorageError>;
    async fn update_note(
        &self,
        id: Uuid,
        req: UpdateCuppingNoteRequest,
    ) -> Result<CuppingNote, StorageError>;
    async fn delete_note(&self, id: Uuid) -> Result<(), StorageError>;

    async fn list_equipment(
        &self,
        kind: Option<EquipmentKind>,
    ) -> Result<Vec<EquipmentItem>, StorageError>;
    async fn get_equipment(&self, id: Uuid) -> Result<EquipmentItem, StorageError>;
    async fn create_equipment(
        &self,
        req: CreateEquipmentRequest,
    ) -> Result<EquipmentItem, StorageError>;
    async fn update_equipment(
        &self,
        id: Uuid,
        req: UpdateEquipmentRequest,
    ) -> Result<EquipmentItem, StorageError>;
    async fn delete_equipment(&self, id: Uuid) -> Result<(), StorageError>;
    async fn ensure_equipment(
        &self,
        kind: EquipmentKind,
        name: &str,
        is_switch: bool,
    ) -> Result<EquipmentItem, StorageError>;

    async fn list_beans(&self) -> Result<Vec<Bean>, StorageError>;
    async fn get_bean(&self, id: Uuid) -> Result<Bean, StorageError>;
    async fn create_bean(&self, req: CreateBeanRequest) -> Result<Bean, StorageError>;
    async fn update_bean(&self, id: Uuid, req: UpdateBeanRequest) -> Result<Bean, StorageError>;
    async fn delete_bean(&self, id: Uuid) -> Result<(), StorageError>;

    async fn list_roasteries(&self) -> Result<Vec<Roastery>, StorageError>;
    async fn get_roastery(&self, id: Uuid) -> Result<Roastery, StorageError>;
    async fn create_roastery(&self, req: CreateRoasteryRequest) -> Result<Roastery, StorageError>;
    async fn update_roastery(
        &self,
        id: Uuid,
        req: UpdateRoasteryRequest,
    ) -> Result<Roastery, StorageError>;
    async fn delete_roastery(&self, id: Uuid) -> Result<(), StorageError>;
    async fn ensure_roastery(&self, name: &str) -> Result<Roastery, StorageError>;

    /// Exports all records including tombstones (`is_deleted = true`) for sync.
    async fn export_snapshot(&self) -> Result<SyncSnapshot, StorageError>;

    /// Upserts all entities from a merged snapshot transactionally.
    async fn apply_snapshot(&self, snapshot: &SyncSnapshot) -> Result<(), StorageError>;

    /// Atomically replaces all data tables (excluding local `sync_settings`) with `snapshot`.
    async fn replace_snapshot(&self, snapshot: &SyncSnapshot) -> Result<(), StorageError>;

    /// Imports a portable database backup using either LWW `Merge` or atomic `Replace`.
    async fn import_database(
        &self,
        req: &DbImportRequest,
    ) -> Result<DbImportResultDto, StorageError>;

    /// Loads non-secret local sync settings (never exported to cloud snapshots).
    async fn load_sync_settings(&self) -> Result<SyncSettings, StorageError>;

    /// Persists non-secret local sync settings.
    async fn save_sync_settings(&self, settings: &SyncSettings) -> Result<(), StorageError>;

    /// Loads persisted cross-restart user preferences (bean filters, field visibility).
    async fn load_user_preferences(&self) -> Result<UserPreferences, StorageError>;

    /// Saves persisted cross-restart user preferences.
    async fn save_user_preferences(
        &self,
        prefs: &UserPreferences,
    ) -> Result<UserPreferences, StorageError>;

    /// Loads an arbitrary JSON preference value by key.
    async fn load_pref_json(&self, key: &str) -> Result<Option<String>, StorageError>;

    /// Saves an arbitrary JSON preference value by key.
    async fn save_pref_json(&self, key: &str, value_json: &str) -> Result<(), StorageError>;

    /// Returns the monotonic revision bumped by SQLite triggers on every user-visible data change.
    async fn get_db_revision(&self) -> Result<u64, StorageError>;
}
