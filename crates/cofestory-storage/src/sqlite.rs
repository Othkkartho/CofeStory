use std::path::Path;
use std::str::FromStr;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use cofestory_core::{
    CreateCuppingNoteRequest, CreateRecipeRequest, CuppingNote, CuppingScores, NoteFilter,
    PourStep, Recipe, RoastLevel, SyncSnapshot, UpdateCuppingNoteRequest, UpdateRecipeRequest,
};
use sqlx::Row;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions, SqliteRow};
use uuid::Uuid;

use crate::error::StorageError;
use crate::repository::StorageRepository;

/// Local-First SQLite implementation of [`StorageRepository`].
#[derive(Debug, Clone)]
pub struct SqliteRepository {
    pool: SqlitePool,
}

impl SqliteRepository {
    /// Connects to a SQLite database file (creating parent directories if needed)
    /// and runs schema migrations.
    pub async fn connect(database_url: &str) -> Result<Self, StorageError> {
        ensure_parent_dir(database_url)?;

        let options = SqliteConnectOptions::from_str(database_url)?
            .create_if_missing(true)
            .foreign_keys(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;

        Self::init_pool(pool).await
    }

    /// Connects to a SQLite database file using a native filesystem path
    /// (safe for Windows drive letters, backslashes, spaces, and Unicode paths).
    pub async fn connect_path(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }

        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;

        Self::init_pool(pool).await
    }

    /// Creates an isolated in-memory SQLite repository for tests.
    pub async fn connect_in_memory() -> Result<Self, StorageError> {
        let options = SqliteConnectOptions::from_str("sqlite::memory:")?.foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;

        Self::init_pool(pool).await
    }

    async fn init_pool(pool: SqlitePool) -> Result<Self, StorageError> {
        sqlx::query("PRAGMA foreign_keys = ON;")
            .execute(&pool)
            .await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
    }

    async fn get_recipe_including_deleted(&self, id: Uuid) -> Result<Option<Recipe>, StorageError> {
        let row = sqlx::query(
            "SELECT id, name, grinder, dripper, ref_coffee_g, pours_json, memo, \
                    created_at, updated_at, is_deleted \
             FROM recipes WHERE id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_recipe).transpose()
    }

    async fn get_note_including_deleted(
        &self,
        id: Uuid,
    ) -> Result<Option<CuppingNote>, StorageError> {
        let row = sqlx::query(
            "SELECT id, recipe_id, brewed_at, bean_name, roastery, roast_level, \
                    grinder_setting, water_temp_c, total_time_sec, actual_coffee_g, \
                    actual_water_g, scores_json, tasting_notes, next_adjustment, \
                    created_at, updated_at, is_deleted \
             FROM cupping_notes WHERE id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_note).transpose()
    }
}

#[async_trait]
impl StorageRepository for SqliteRepository {
    async fn list_recipes(&self) -> Result<Vec<Recipe>, StorageError> {
        let rows = sqlx::query(
            "SELECT id, name, grinder, dripper, ref_coffee_g, pours_json, memo, \
                    created_at, updated_at, is_deleted \
             FROM recipes \
             WHERE is_deleted = 0 \
             ORDER BY updated_at DESC, name ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_recipe).collect()
    }

    async fn get_recipe(&self, id: Uuid) -> Result<Recipe, StorageError> {
        match self.get_recipe_including_deleted(id).await? {
            Some(recipe) if !recipe.is_deleted => Ok(recipe),
            _ => Err(StorageError::RecipeNotFound(id)),
        }
    }

    async fn create_recipe(&self, req: CreateRecipeRequest) -> Result<Recipe, StorageError> {
        let recipe = Recipe::from_create_request(req, Utc::now())?;
        let pours_json = serde_json::to_string(&recipe.pours)?;

        sqlx::query(
            "INSERT INTO recipes \
             (id, name, grinder, dripper, ref_coffee_g, pours_json, memo, created_at, updated_at, is_deleted) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        )
        .bind(recipe.id.to_string())
        .bind(&recipe.name)
        .bind(&recipe.grinder)
        .bind(&recipe.dripper)
        .bind(recipe.ref_coffee_g)
        .bind(pours_json)
        .bind(&recipe.memo)
        .bind(recipe.created_at.to_rfc3339())
        .bind(recipe.updated_at.to_rfc3339())
        .bind(i64::from(recipe.is_deleted))
        .execute(&self.pool)
        .await?;

        Ok(recipe)
    }

    async fn update_recipe(
        &self,
        id: Uuid,
        req: UpdateRecipeRequest,
    ) -> Result<Recipe, StorageError> {
        let mut recipe = self.get_recipe(id).await?;
        recipe.apply_update(req, Utc::now())?;
        let pours_json = serde_json::to_string(&recipe.pours)?;

        sqlx::query(
            "UPDATE recipes \
             SET name = ?1, grinder = ?2, dripper = ?3, ref_coffee_g = ?4, \
                 pours_json = ?5, memo = ?6, updated_at = ?7 \
             WHERE id = ?8 AND is_deleted = 0",
        )
        .bind(&recipe.name)
        .bind(&recipe.grinder)
        .bind(&recipe.dripper)
        .bind(recipe.ref_coffee_g)
        .bind(pours_json)
        .bind(&recipe.memo)
        .bind(recipe.updated_at.to_rfc3339())
        .bind(id.to_string())
        .execute(&self.pool)
        .await?;

        Ok(recipe)
    }

    async fn delete_recipe(&self, id: Uuid) -> Result<(), StorageError> {
        let mut recipe = self.get_recipe(id).await?;
        recipe.soft_delete(Utc::now());

        sqlx::query("UPDATE recipes SET is_deleted = 1, updated_at = ?1 WHERE id = ?2")
            .bind(recipe.updated_at.to_rfc3339())
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    async fn list_notes(&self, filter: &NoteFilter) -> Result<Vec<CuppingNote>, StorageError> {
        let rows = sqlx::query(
            "SELECT id, recipe_id, brewed_at, bean_name, roastery, roast_level, \
                    grinder_setting, water_temp_c, total_time_sec, actual_coffee_g, \
                    actual_water_g, scores_json, tasting_notes, next_adjustment, \
                    created_at, updated_at, is_deleted \
             FROM cupping_notes \
             WHERE is_deleted = 0 \
             ORDER BY brewed_at DESC, updated_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        let query = filter
            .q
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);

        let mut notes = Vec::new();
        for row in rows {
            let note = row_to_note(row)?;
            if let Some(recipe_id) = filter.recipe_id
                && note.recipe_id != recipe_id
            {
                continue;
            }
            if let Some(roast_level) = filter.roast_level
                && note.roast_level != roast_level
            {
                continue;
            }
            if let Some(ref q) = query {
                let haystack = [
                    note.bean_name.as_str(),
                    note.roastery.as_deref().unwrap_or(""),
                    note.grinder_setting.as_str(),
                    note.tasting_notes.as_deref().unwrap_or(""),
                    note.next_adjustment.as_deref().unwrap_or(""),
                ]
                .join(" ")
                .to_lowercase();
                if !haystack.contains(q) {
                    continue;
                }
            }
            notes.push(note);
        }

        Ok(notes)
    }

    async fn get_note(&self, id: Uuid) -> Result<CuppingNote, StorageError> {
        match self.get_note_including_deleted(id).await? {
            Some(note) if !note.is_deleted => Ok(note),
            _ => Err(StorageError::NoteNotFound(id)),
        }
    }

    async fn create_note(
        &self,
        req: CreateCuppingNoteRequest,
    ) -> Result<CuppingNote, StorageError> {
        // Ensure referenced recipe exists and is not deleted.
        let _ = self.get_recipe(req.recipe_id).await?;

        let note = CuppingNote::from_create_request(req, Utc::now())?;
        let scores_json = serde_json::to_string(&note.scores)?;

        sqlx::query(
            "INSERT INTO cupping_notes \
             (id, recipe_id, brewed_at, bean_name, roastery, roast_level, grinder_setting, \
              water_temp_c, total_time_sec, actual_coffee_g, actual_water_g, scores_json, \
              tasting_notes, next_adjustment, created_at, updated_at, is_deleted) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        )
        .bind(note.id.to_string())
        .bind(note.recipe_id.to_string())
        .bind(note.brewed_at.to_rfc3339())
        .bind(&note.bean_name)
        .bind(&note.roastery)
        .bind(note.roast_level.as_str())
        .bind(&note.grinder_setting)
        .bind(note.water_temp_c)
        .bind(note.total_time_sec.map(i64::from))
        .bind(note.actual_coffee_g)
        .bind(note.actual_water_g)
        .bind(scores_json)
        .bind(&note.tasting_notes)
        .bind(&note.next_adjustment)
        .bind(note.created_at.to_rfc3339())
        .bind(note.updated_at.to_rfc3339())
        .bind(i64::from(note.is_deleted))
        .execute(&self.pool)
        .await?;

        Ok(note)
    }

    async fn update_note(
        &self,
        id: Uuid,
        req: UpdateCuppingNoteRequest,
    ) -> Result<CuppingNote, StorageError> {
        let _ = self.get_recipe(req.recipe_id).await?;

        let mut note = self.get_note(id).await?;
        note.apply_update(req, Utc::now())?;
        let scores_json = serde_json::to_string(&note.scores)?;

        sqlx::query(
            "UPDATE cupping_notes \
             SET recipe_id = ?1, brewed_at = ?2, bean_name = ?3, roastery = ?4, \
                 roast_level = ?5, grinder_setting = ?6, water_temp_c = ?7, \
                 total_time_sec = ?8, actual_coffee_g = ?9, actual_water_g = ?10, \
                 scores_json = ?11, tasting_notes = ?12, next_adjustment = ?13, \
                 updated_at = ?14 \
             WHERE id = ?15 AND is_deleted = 0",
        )
        .bind(note.recipe_id.to_string())
        .bind(note.brewed_at.to_rfc3339())
        .bind(&note.bean_name)
        .bind(&note.roastery)
        .bind(note.roast_level.as_str())
        .bind(&note.grinder_setting)
        .bind(note.water_temp_c)
        .bind(note.total_time_sec.map(i64::from))
        .bind(note.actual_coffee_g)
        .bind(note.actual_water_g)
        .bind(scores_json)
        .bind(&note.tasting_notes)
        .bind(&note.next_adjustment)
        .bind(note.updated_at.to_rfc3339())
        .bind(id.to_string())
        .execute(&self.pool)
        .await?;

        Ok(note)
    }

    async fn delete_note(&self, id: Uuid) -> Result<(), StorageError> {
        let mut note = self.get_note(id).await?;
        note.soft_delete(Utc::now());

        sqlx::query("UPDATE cupping_notes SET is_deleted = 1, updated_at = ?1 WHERE id = ?2")
            .bind(note.updated_at.to_rfc3339())
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    async fn export_snapshot(&self) -> Result<SyncSnapshot, StorageError> {
        let recipe_rows = sqlx::query(
            "SELECT id, name, grinder, dripper, ref_coffee_g, pours_json, memo, \
                    created_at, updated_at, is_deleted \
             FROM recipes ORDER BY created_at ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let note_rows = sqlx::query(
            "SELECT id, recipe_id, brewed_at, bean_name, roastery, roast_level, \
                    grinder_setting, water_temp_c, total_time_sec, actual_coffee_g, \
                    actual_water_g, scores_json, tasting_notes, next_adjustment, \
                    created_at, updated_at, is_deleted \
             FROM cupping_notes ORDER BY created_at ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let recipes = recipe_rows
            .into_iter()
            .map(row_to_recipe)
            .collect::<Result<Vec<_>, _>>()?;
        let cupping_notes = note_rows
            .into_iter()
            .map(row_to_note)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(SyncSnapshot {
            schema_version: SyncSnapshot::CURRENT_SCHEMA_VERSION,
            exported_at: Utc::now(),
            recipes,
            cupping_notes,
        })
    }

    async fn apply_snapshot(&self, snapshot: &SyncSnapshot) -> Result<(), StorageError> {
        let mut tx = self.pool.begin().await?;

        // Upsert recipes first so foreign keys on cupping_notes always hold.
        for recipe in &snapshot.recipes {
            let pours_json = serde_json::to_string(&recipe.pours)?;
            sqlx::query(
                "INSERT INTO recipes \
                 (id, name, grinder, dripper, ref_coffee_g, pours_json, memo, created_at, updated_at, is_deleted) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
                 ON CONFLICT(id) DO UPDATE SET \
                   name = excluded.name, \
                   grinder = excluded.grinder, \
                   dripper = excluded.dripper, \
                   ref_coffee_g = excluded.ref_coffee_g, \
                   pours_json = excluded.pours_json, \
                   memo = excluded.memo, \
                   created_at = excluded.created_at, \
                   updated_at = excluded.updated_at, \
                   is_deleted = excluded.is_deleted",
            )
            .bind(recipe.id.to_string())
            .bind(&recipe.name)
            .bind(&recipe.grinder)
            .bind(&recipe.dripper)
            .bind(recipe.ref_coffee_g)
            .bind(pours_json)
            .bind(&recipe.memo)
            .bind(recipe.created_at.to_rfc3339())
            .bind(recipe.updated_at.to_rfc3339())
            .bind(i64::from(recipe.is_deleted))
            .execute(&mut *tx)
            .await?;
        }

        for note in &snapshot.cupping_notes {
            let scores_json = serde_json::to_string(&note.scores)?;
            sqlx::query(
                "INSERT INTO cupping_notes \
                 (id, recipe_id, brewed_at, bean_name, roastery, roast_level, grinder_setting, \
                  water_temp_c, total_time_sec, actual_coffee_g, actual_water_g, scores_json, \
                  tasting_notes, next_adjustment, created_at, updated_at, is_deleted) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17) \
                 ON CONFLICT(id) DO UPDATE SET \
                   recipe_id = excluded.recipe_id, \
                   brewed_at = excluded.brewed_at, \
                   bean_name = excluded.bean_name, \
                   roastery = excluded.roastery, \
                   roast_level = excluded.roast_level, \
                   grinder_setting = excluded.grinder_setting, \
                   water_temp_c = excluded.water_temp_c, \
                   total_time_sec = excluded.total_time_sec, \
                   actual_coffee_g = excluded.actual_coffee_g, \
                   actual_water_g = excluded.actual_water_g, \
                   scores_json = excluded.scores_json, \
                   tasting_notes = excluded.tasting_notes, \
                   next_adjustment = excluded.next_adjustment, \
                   created_at = excluded.created_at, \
                   updated_at = excluded.updated_at, \
                   is_deleted = excluded.is_deleted",
            )
            .bind(note.id.to_string())
            .bind(note.recipe_id.to_string())
            .bind(note.brewed_at.to_rfc3339())
            .bind(&note.bean_name)
            .bind(&note.roastery)
            .bind(note.roast_level.as_str())
            .bind(&note.grinder_setting)
            .bind(note.water_temp_c)
            .bind(note.total_time_sec.map(i64::from))
            .bind(note.actual_coffee_g)
            .bind(note.actual_water_g)
            .bind(scores_json)
            .bind(&note.tasting_notes)
            .bind(&note.next_adjustment)
            .bind(note.created_at.to_rfc3339())
            .bind(note.updated_at.to_rfc3339())
            .bind(i64::from(note.is_deleted))
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }
}

fn ensure_parent_dir(database_url: &str) -> Result<(), StorageError> {
    if database_url.contains(":memory:") {
        return Ok(());
    }
    let raw_path = database_url
        .strip_prefix("sqlite://")
        .or_else(|| database_url.strip_prefix("sqlite:"))
        .unwrap_or(database_url);
    let path_without_query = raw_path.split('?').next().unwrap_or(raw_path);
    if path_without_query.is_empty() {
        return Ok(());
    }
    let path = Path::new(path_without_query);
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    Ok(())
}

fn row_to_recipe(row: SqliteRow) -> Result<Recipe, StorageError> {
    let id_str: String = row.try_get("id")?;
    let pours_json: String = row.try_get("pours_json")?;
    let created_str: String = row.try_get("created_at")?;
    let updated_str: String = row.try_get("updated_at")?;
    let is_deleted_int: i64 = row.try_get("is_deleted")?;

    let id = parse_uuid("recipes.id", &id_str)?;
    let pours: Vec<PourStep> = serde_json::from_str(&pours_json)?;
    let created_at = parse_datetime("recipes.created_at", &created_str)?;
    let updated_at = parse_datetime("recipes.updated_at", &updated_str)?;

    Ok(Recipe {
        id,
        name: row.try_get("name")?,
        grinder: row.try_get("grinder")?,
        dripper: row.try_get("dripper")?,
        ref_coffee_g: row.try_get("ref_coffee_g")?,
        pours,
        memo: row.try_get("memo")?,
        created_at,
        updated_at,
        is_deleted: is_deleted_int != 0,
    })
}

fn row_to_note(row: SqliteRow) -> Result<CuppingNote, StorageError> {
    let id_str: String = row.try_get("id")?;
    let recipe_id_str: String = row.try_get("recipe_id")?;
    let brewed_str: String = row.try_get("brewed_at")?;
    let roast_str: String = row.try_get("roast_level")?;
    let total_time_opt: Option<i64> = row.try_get("total_time_sec")?;
    let scores_json: String = row.try_get("scores_json")?;
    let created_str: String = row.try_get("created_at")?;
    let updated_str: String = row.try_get("updated_at")?;
    let is_deleted_int: i64 = row.try_get("is_deleted")?;

    let total_time_sec = total_time_opt
        .map(|val| {
            u32::try_from(val).map_err(|_| StorageError::DataCorruption {
                field: "cupping_notes.total_time_sec",
                message: format!("out of u32 range: {val}"),
            })
        })
        .transpose()?;

    Ok(CuppingNote {
        id: parse_uuid("cupping_notes.id", &id_str)?,
        recipe_id: parse_uuid("cupping_notes.recipe_id", &recipe_id_str)?,
        brewed_at: parse_datetime("cupping_notes.brewed_at", &brewed_str)?,
        bean_name: row.try_get("bean_name")?,
        roastery: row.try_get("roastery")?,
        roast_level: roast_str.parse::<RoastLevel>()?,
        grinder_setting: row.try_get("grinder_setting")?,
        water_temp_c: row.try_get("water_temp_c")?,
        total_time_sec,
        actual_coffee_g: row.try_get("actual_coffee_g")?,
        actual_water_g: row.try_get("actual_water_g")?,
        scores: serde_json::from_str::<CuppingScores>(&scores_json)?,
        tasting_notes: row.try_get("tasting_notes")?,
        next_adjustment: row.try_get("next_adjustment")?,
        created_at: parse_datetime("cupping_notes.created_at", &created_str)?,
        updated_at: parse_datetime("cupping_notes.updated_at", &updated_str)?,
        is_deleted: is_deleted_int != 0,
    })
}

fn parse_uuid(field: &'static str, raw: &str) -> Result<Uuid, StorageError> {
    Uuid::parse_str(raw).map_err(|err| StorageError::DataCorruption {
        field,
        message: err.to_string(),
    })
}

fn parse_datetime(field: &'static str, raw: &str) -> Result<DateTime<Utc>, StorageError> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|err| StorageError::DataCorruption {
            field,
            message: err.to_string(),
        })
}
