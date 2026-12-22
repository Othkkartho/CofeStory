use async_trait::async_trait;
use cofestory_core::{
    CreateCuppingNoteRequest, CreateRecipeRequest, CuppingNote, NoteFilter, Recipe, SyncSnapshot,
    UpdateCuppingNoteRequest, UpdateRecipeRequest,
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

    /// Exports all records including tombstones (`is_deleted = true`) for sync.
    async fn export_snapshot(&self) -> Result<SyncSnapshot, StorageError>;

    /// Upserts all recipes and cupping notes from a merged snapshot transactionally.
    async fn apply_snapshot(&self, snapshot: &SyncSnapshot) -> Result<(), StorageError>;
}
