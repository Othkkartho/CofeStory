use std::borrow::Cow;
use std::path::Path;
use std::str::FromStr;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use cofestory_core::{
    Bean, BeanType, BlendComponent, BrewStyle, CreateBeanRequest, CreateCuppingNoteRequest,
    CreateEquipmentRequest, CreateRecipeRequest, CreateRoasteryRequest, CuppingNote, CuppingScores,
    DbImportMode, DbImportRequest, DbImportResultDto, DripperShape, EquipmentItem, EquipmentKind,
    FilterShape, GrindSpec, GrinderClickCalibration, NoteFilter, NoteSortBy, PourStep, Recipe,
    RecipeCategory, RoastLevel, Roastery, SyncQuotaState, SyncSettings, SyncSnapshot,
    SyncTriggerMode, UpdateBeanRequest, UpdateCuppingNoteRequest, UpdateEquipmentRequest,
    UpdateRecipeRequest, UpdateRoasteryRequest, UserPreferences, WaterRecommendation,
    WaterRecommendationKind, merge_lww,
};
use sqlx::Row;
use sqlx::migrate::{Migration, Migrator};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions, SqliteRow};
use uuid::Uuid;

use crate::error::StorageError;
use crate::repository::StorageRepository;

static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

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
        reconcile_migration_line_endings(&pool, &MIGRATOR).await?;
        MIGRATOR.run(&pool).await?;
        let repo = Self { pool };
        repo.migrate_pour_intervals_v2().await?;
        repo.backfill_roasteries_from_beans().await?;
        Ok(repo)
    }

    /// One-time idempotent conversion of `PourStep.interval_sec` from
    /// "seconds since previous pour" (step 1 = 0) to "seconds until next pour / finish".
    async fn migrate_pour_intervals_v2(&self) -> Result<(), StorageError> {
        let rows = sqlx::query(
            "SELECT id, pours_json, total_time_min_sec, total_time_max_sec \
             FROM recipes \
             WHERE pour_interval_v2 = 0",
        )
        .fetch_all(&self.pool)
        .await?;

        for row in rows {
            let id: String = row.try_get("id")?;
            let pours_json: String = row.try_get("pours_json")?;
            let total_min: Option<u32> = row
                .try_get::<Option<i64>, _>("total_time_min_sec")?
                .and_then(|v| u32::try_from(v).ok());
            let total_max: Option<u32> = row
                .try_get::<Option<i64>, _>("total_time_max_sec")?
                .and_then(|v| u32::try_from(v).ok());

            let mut pours = serde_json::from_str::<Vec<PourStep>>(&pours_json)?;
            if !pours.is_empty() {
                let len = pours.len();
                for i in 0..len.saturating_sub(1) {
                    let next_interval = pours[i + 1].interval_sec;
                    pours[i].interval_sec = next_interval;
                }
                if let Some((last, rest)) = pours.split_last_mut() {
                    let pre_last_sum = rest
                        .iter()
                        .map(|s| s.interval_sec)
                        .fold(0u32, u32::saturating_add);
                    last.interval_sec = match total_min.or(total_max) {
                        Some(target) if target >= pre_last_sum => target - pre_last_sum,
                        _ => 0,
                    };
                }
                let updated_json = serde_json::to_string(&pours)?;
                sqlx::query(
                    "UPDATE recipes SET pours_json = ?1, pour_interval_v2 = 1 WHERE id = ?2",
                )
                .bind(updated_json)
                .bind(id)
                .execute(&self.pool)
                .await?;
            } else {
                sqlx::query("UPDATE recipes SET pour_interval_v2 = 1 WHERE id = ?1")
                    .bind(id)
                    .execute(&self.pool)
                    .await?;
            }
        }
        Ok(())
    }

    async fn backfill_roasteries_from_beans(&self) -> Result<(), StorageError> {
        let rows = sqlx::query(
            "SELECT DISTINCT TRIM(roastery) AS rname \
             FROM beans \
             WHERE is_deleted = 0 AND roastery IS NOT NULL AND TRIM(roastery) != ''",
        )
        .fetch_all(&self.pool)
        .await?;

        for row in rows {
            let name: String = row.try_get("rname")?;
            if !name.trim().is_empty() {
                let _ = self.ensure_roastery(&name).await?;
            }
        }
        Ok(())
    }

    async fn get_roastery_including_deleted(
        &self,
        id: Uuid,
    ) -> Result<Option<Roastery>, StorageError> {
        let row = sqlx::query(
            "SELECT id, name, created_at, updated_at, is_deleted FROM roasteries WHERE id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_roastery).transpose()
    }

    async fn get_recipe_including_deleted(&self, id: Uuid) -> Result<Option<Recipe>, StorageError> {
        let row = sqlx::query(
            "SELECT id, name, grinder, dripper, filter, brew_style, ice_g, is_switch_dripper, grind_json, \
                    water_temp_min_c, water_temp_max_c, ref_coffee_g, ref_yield_g, ref_yield_max_g, \
                    total_time_min_sec, total_time_max_sec, pours_json, description, water_rec_kind, water_rec_value, memo, \
                    recipe_category, additives_json, created_at, updated_at, is_deleted \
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
            "SELECT id, recipe_id, brewed_at, consumed_date, bean_id, bean_name, roastery, roast_date, \
                    roast_level, actual_grinder, actual_filter, grinder_setting, actual_micron, \
                    water_temp_c, total_time_sec, actual_coffee_g, actual_water_g, \
                    actual_yield_g, tds_percent, extraction_yield_percent, scores_json, tasting_notes, next_adjustment, \
                    created_at, updated_at, is_deleted \
             FROM cupping_notes WHERE id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_note).transpose()
    }

    async fn get_equipment_including_deleted(
        &self,
        id: Uuid,
    ) -> Result<Option<EquipmentItem>, StorageError> {
        let row = sqlx::query(
            "SELECT id, kind, name, is_switch, dripper_shape, filter_shape, grinder_calibration_json, memo, \
                    created_at, updated_at, is_deleted \
             FROM equipment WHERE id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_equipment).transpose()
    }

    async fn get_bean_including_deleted(&self, id: Uuid) -> Result<Option<Bean>, StorageError> {
        let row = sqlx::query(
            "SELECT id, name, bean_type, blend_components_json, roastery, roast_date, roast_level, flavor_notes, memo, \
                    CAST(acidity AS REAL) AS acidity, CAST(body AS REAL) AS body, CAST(fermentation AS REAL) AS fermentation, recommended_degassing_date, is_archived, \
                    image_data_url, purchase_url, region, farm, washing_station, producer, \
                    altitude, country, variety, process, crop_lot_id, crop_year, harvest_date, \
                    roaster_type, roast_lot_id, roast_duration, roast_color, moisture, \
                    bulk_density, true_density, avg_bean_diameter, screen_size, size_grade, \
                    created_at, updated_at, is_deleted, archive_number \
             FROM beans WHERE id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_bean).transpose()
    }

    async fn auto_save_note_equipment(&self, note: &CuppingNote) -> Result<(), StorageError> {
        if let Some(ref grinder) = note.actual_grinder {
            let _ = self
                .ensure_equipment(EquipmentKind::Grinder, grinder, false)
                .await?;
        }
        if let Some(ref filter) = note.actual_filter {
            let _ = self
                .ensure_equipment(EquipmentKind::Filter, filter, false)
                .await?;
        }
        Ok(())
    }
}

#[async_trait]
impl StorageRepository for SqliteRepository {
    async fn list_recipes(&self) -> Result<Vec<Recipe>, StorageError> {
        let rows = sqlx::query(
            "SELECT id, name, grinder, dripper, filter, brew_style, ice_g, is_switch_dripper, grind_json, \
                    water_temp_min_c, water_temp_max_c, ref_coffee_g, ref_yield_g, ref_yield_max_g, \
                    total_time_min_sec, total_time_max_sec, pours_json, description, water_rec_kind, water_rec_value, memo, \
                    recipe_category, additives_json, created_at, updated_at, is_deleted \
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
        let grind_json = serde_json::to_string(&recipe.grind)?;
        let additives_json = serde_json::to_string(&recipe.additives)?;

        sqlx::query(
            "INSERT INTO recipes \
             (id, name, grinder, dripper, filter, brew_style, ice_g, is_switch_dripper, grind_json, \
              water_temp_min_c, water_temp_max_c, ref_coffee_g, ref_yield_g, ref_yield_max_g, \
              total_time_min_sec, total_time_max_sec, pours_json, pour_interval_v2, \
              description, water_rec_kind, water_rec_value, memo, \
              created_at, updated_at, is_deleted, recipe_category, additives_json) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, 1, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26)",
        )
        .bind(recipe.id.to_string())
        .bind(&recipe.name)
        .bind(recipe.grinder.as_deref().unwrap_or(""))
        .bind(&recipe.dripper)
        .bind(&recipe.filter)
        .bind(recipe.brew_style.as_str())
        .bind(recipe.ice_g)
        .bind(i64::from(recipe.is_switch_dripper))
        .bind(grind_json)
        .bind(recipe.water_temp_min_c)
        .bind(recipe.water_temp_max_c)
        .bind(recipe.ref_coffee_g)
        .bind(recipe.ref_yield_g)
        .bind(recipe.ref_yield_max_g)
        .bind(recipe.total_time_min_sec.map(i64::from))
        .bind(recipe.total_time_max_sec.map(i64::from))
        .bind(pours_json)
        .bind(&recipe.description)
        .bind(recipe.water_recommendation.as_ref().map(|w| w.kind.as_str()))
        .bind(recipe.water_recommendation.as_ref().map(|w| w.value.as_str()))
        .bind(&recipe.memo)
        .bind(recipe.created_at.to_rfc3339())
        .bind(recipe.updated_at.to_rfc3339())
        .bind(i64::from(recipe.is_deleted))
        .bind(recipe.recipe_category.as_str())
        .bind(additives_json)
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
        let grind_json = serde_json::to_string(&recipe.grind)?;
        let additives_json = serde_json::to_string(&recipe.additives)?;

        sqlx::query(
            "UPDATE recipes \
             SET name = ?1, grinder = ?2, dripper = ?3, filter = ?4, brew_style = ?5, ice_g = ?6, \
                 is_switch_dripper = ?7, grind_json = ?8, water_temp_min_c = ?9, water_temp_max_c = ?10, \
                 ref_coffee_g = ?11, ref_yield_g = ?12, ref_yield_max_g = ?13, \
                 total_time_min_sec = ?14, total_time_max_sec = ?15, \
                 pours_json = ?16, pour_interval_v2 = 1, description = ?17, \
                 water_rec_kind = ?18, water_rec_value = ?19, memo = ?20, updated_at = ?21, \
                 recipe_category = ?22, additives_json = ?23 \
             WHERE id = ?24 AND is_deleted = 0",
        )
        .bind(&recipe.name)
        .bind(recipe.grinder.as_deref().unwrap_or(""))
        .bind(&recipe.dripper)
        .bind(&recipe.filter)
        .bind(recipe.brew_style.as_str())
        .bind(recipe.ice_g)
        .bind(i64::from(recipe.is_switch_dripper))
        .bind(grind_json)
        .bind(recipe.water_temp_min_c)
        .bind(recipe.water_temp_max_c)
        .bind(recipe.ref_coffee_g)
        .bind(recipe.ref_yield_g)
        .bind(recipe.ref_yield_max_g)
        .bind(recipe.total_time_min_sec.map(i64::from))
        .bind(recipe.total_time_max_sec.map(i64::from))
        .bind(pours_json)
        .bind(&recipe.description)
        .bind(recipe.water_recommendation.as_ref().map(|w| w.kind.as_str()))
        .bind(recipe.water_recommendation.as_ref().map(|w| w.value.as_str()))
        .bind(&recipe.memo)
        .bind(recipe.updated_at.to_rfc3339())
        .bind(recipe.recipe_category.as_str())
        .bind(additives_json)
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
            "SELECT id, recipe_id, brewed_at, consumed_date, bean_id, bean_name, roastery, roast_date, \
                    roast_level, actual_grinder, actual_filter, grinder_setting, actual_micron, \
                    water_temp_c, total_time_sec, actual_coffee_g, actual_water_g, \
                    actual_yield_g, tds_percent, extraction_yield_percent, scores_json, tasting_notes, next_adjustment, \
                    created_at, updated_at, is_deleted \
             FROM cupping_notes \
             WHERE is_deleted = 0",
        )
        .fetch_all(&self.pool)
        .await?;

        let norm = |s: &Option<String>| {
            s.as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_lowercase)
        };
        let norm_date = |s: &Option<String>| {
            s.as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(ToString::to_string)
        };
        let query = norm(&filter.q);
        let bean_q = norm(&filter.bean_q);
        let roastery_q = norm(&filter.roastery_q);
        let tasting_q = norm(&filter.tasting_q);
        let consumed_from = norm_date(&filter.consumed_from);
        let consumed_to = norm_date(&filter.consumed_to);
        let created_from = norm_date(&filter.created_from);
        let created_to = norm_date(&filter.created_to);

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
            if let Some(ref bq) = bean_q
                && !note.bean_name.to_lowercase().contains(bq)
            {
                continue;
            }
            if let Some(ref rq) = roastery_q
                && !note
                    .roastery
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(rq)
            {
                continue;
            }
            if let Some(ref tq) = tasting_q
                && !note
                    .tasting_notes
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(tq)
            {
                continue;
            }
            let consumed = note.effective_consumed_date();
            if let Some(ref from) = consumed_from
                && consumed.as_str() < from.as_str()
            {
                continue;
            }
            if let Some(ref to) = consumed_to
                && consumed.as_str() > to.as_str()
            {
                continue;
            }
            let created_date = note.created_at.format("%Y-%m-%d").to_string();
            if let Some(ref from) = created_from
                && created_date.as_str() < from.as_str()
            {
                continue;
            }
            if let Some(ref to) = created_to
                && created_date.as_str() > to.as_str()
            {
                continue;
            }
            if let Some(ref q) = query {
                let haystack = [
                    note.bean_name.as_str(),
                    note.roastery.as_deref().unwrap_or(""),
                    note.actual_grinder.as_deref().unwrap_or(""),
                    note.actual_filter.as_deref().unwrap_or(""),
                    note.grinder_setting.as_str(),
                    note.tasting_notes.as_deref().unwrap_or(""),
                    note.cupping_memo.as_deref().unwrap_or(""),
                ]
                .join(" ")
                .to_lowercase();
                if !haystack.contains(q) {
                    continue;
                }
            }
            notes.push(note);
        }

        notes.sort_by(|a, b| match filter.sort_by {
            NoteSortBy::ConsumedDateDesc => b
                .effective_consumed_date()
                .cmp(&a.effective_consumed_date())
                .then_with(|| b.created_at.cmp(&a.created_at)),
            NoteSortBy::ConsumedDateAsc => a
                .effective_consumed_date()
                .cmp(&b.effective_consumed_date())
                .then_with(|| a.created_at.cmp(&b.created_at)),
            NoteSortBy::CreatedAtDesc => b.created_at.cmp(&a.created_at),
            NoteSortBy::CreatedAtAsc => a.created_at.cmp(&b.created_at),
            NoteSortBy::OverallScoreDesc => b
                .scores
                .overall_score
                .total_cmp(&a.scores.overall_score)
                .then_with(|| b.created_at.cmp(&a.created_at)),
            NoteSortBy::OverallScoreAsc => a
                .scores
                .overall_score
                .total_cmp(&b.scores.overall_score)
                .then_with(|| a.created_at.cmp(&b.created_at)),
            NoteSortBy::BeanNameAsc => a
                .bean_name
                .to_lowercase()
                .cmp(&b.bean_name.to_lowercase())
                .then_with(|| b.created_at.cmp(&a.created_at)),
        });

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
        let _ = self.get_recipe(req.recipe_id).await?;

        let note = CuppingNote::from_create_request(req, Utc::now())?;
        let scores_json = serde_json::to_string(&note.scores)?;

        sqlx::query(
            "INSERT INTO cupping_notes \
             (id, recipe_id, brewed_at, consumed_date, bean_id, bean_name, roastery, roast_date, roast_level, \
              actual_grinder, actual_filter, grinder_setting, actual_micron, water_temp_c, \
              total_time_sec, actual_coffee_g, actual_water_g, actual_yield_g, tds_percent, \
              extraction_yield_percent, scores_json, tasting_notes, next_adjustment, \
              created_at, updated_at, is_deleted) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26)",
        )
        .bind(note.id.to_string())
        .bind(note.recipe_id.to_string())
        .bind(note.brewed_at.to_rfc3339())
        .bind(&note.consumed_date)
        .bind(note.bean_id.map(|id| id.to_string()))
        .bind(&note.bean_name)
        .bind(&note.roastery)
        .bind(&note.roast_date)
        .bind(note.roast_level.as_str())
        .bind(&note.actual_grinder)
        .bind(&note.actual_filter)
        .bind(&note.grinder_setting)
        .bind(note.actual_micron.map(i64::from))
        .bind(note.water_temp_c)
        .bind(note.total_time_sec.map(i64::from))
        .bind(note.actual_coffee_g)
        .bind(note.actual_water_g)
        .bind(note.actual_yield_g)
        .bind(note.tds_percent)
        .bind(note.extraction_yield_percent)
        .bind(scores_json)
        .bind(&note.tasting_notes)
        .bind(&note.cupping_memo)
        .bind(note.created_at.to_rfc3339())
        .bind(note.updated_at.to_rfc3339())
        .bind(i64::from(note.is_deleted))
        .execute(&self.pool)
        .await?;

        self.auto_save_note_equipment(&note).await?;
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
             SET recipe_id = ?1, brewed_at = ?2, consumed_date = ?3, bean_id = ?4, bean_name = ?5, roastery = ?6, \
                 roast_date = ?7, roast_level = ?8, actual_grinder = ?9, actual_filter = ?10, \
                 grinder_setting = ?11, actual_micron = ?12, water_temp_c = ?13, \
                 total_time_sec = ?14, actual_coffee_g = ?15, actual_water_g = ?16, \
                 actual_yield_g = ?17, tds_percent = ?18, extraction_yield_percent = ?19, \
                 scores_json = ?20, tasting_notes = ?21, next_adjustment = ?22, updated_at = ?23 \
             WHERE id = ?24 AND is_deleted = 0",
        )
        .bind(note.recipe_id.to_string())
        .bind(note.brewed_at.to_rfc3339())
        .bind(&note.consumed_date)
        .bind(note.bean_id.map(|id| id.to_string()))
        .bind(&note.bean_name)
        .bind(&note.roastery)
        .bind(&note.roast_date)
        .bind(note.roast_level.as_str())
        .bind(&note.actual_grinder)
        .bind(&note.actual_filter)
        .bind(&note.grinder_setting)
        .bind(note.actual_micron.map(i64::from))
        .bind(note.water_temp_c)
        .bind(note.total_time_sec.map(i64::from))
        .bind(note.actual_coffee_g)
        .bind(note.actual_water_g)
        .bind(note.actual_yield_g)
        .bind(note.tds_percent)
        .bind(note.extraction_yield_percent)
        .bind(scores_json)
        .bind(&note.tasting_notes)
        .bind(&note.cupping_memo)
        .bind(note.updated_at.to_rfc3339())
        .bind(id.to_string())
        .execute(&self.pool)
        .await?;

        self.auto_save_note_equipment(&note).await?;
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

    async fn list_equipment(
        &self,
        kind: Option<EquipmentKind>,
    ) -> Result<Vec<EquipmentItem>, StorageError> {
        let rows = match kind {
            Some(k) => {
                sqlx::query(
                    "SELECT id, kind, name, is_switch, dripper_shape, filter_shape, grinder_calibration_json, memo, \
                            created_at, updated_at, is_deleted \
                     FROM equipment WHERE is_deleted = 0 AND kind = ?1 \
                     ORDER BY name COLLATE NOCASE ASC",
                )
                .bind(k.as_str())
                .fetch_all(&self.pool)
                .await?
            }
            None => {
                sqlx::query(
                    "SELECT id, kind, name, is_switch, dripper_shape, filter_shape, grinder_calibration_json, memo, \
                            created_at, updated_at, is_deleted \
                     FROM equipment WHERE is_deleted = 0 \
                     ORDER BY kind ASC, name COLLATE NOCASE ASC",
                )
                .fetch_all(&self.pool)
                .await?
            }
        };

        rows.into_iter().map(row_to_equipment).collect()
    }

    async fn get_equipment(&self, id: Uuid) -> Result<EquipmentItem, StorageError> {
        match self.get_equipment_including_deleted(id).await? {
            Some(item) if !item.is_deleted => Ok(item),
            _ => Err(StorageError::EquipmentNotFound(id)),
        }
    }

    async fn create_equipment(
        &self,
        req: CreateEquipmentRequest,
    ) -> Result<EquipmentItem, StorageError> {
        let item = EquipmentItem::from_create_request(req, Utc::now())?;
        let cal_json = item
            .grinder_calibration
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        sqlx::query(
            "INSERT INTO equipment \
             (id, kind, name, is_switch, dripper_shape, filter_shape, grinder_calibration_json, memo, \
              created_at, updated_at, is_deleted) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )
        .bind(item.id.to_string())
        .bind(item.kind.as_str())
        .bind(&item.name)
        .bind(i64::from(item.is_switch))
        .bind(item.dripper_shape.map(|s| s.as_str()))
        .bind(item.filter_shape.map(|s| s.as_str()))
        .bind(&cal_json)
        .bind(&item.memo)
        .bind(item.created_at.to_rfc3339())
        .bind(item.updated_at.to_rfc3339())
        .bind(i64::from(item.is_deleted))
        .execute(&self.pool)
        .await?;

        Ok(item)
    }

    async fn update_equipment(
        &self,
        id: Uuid,
        req: UpdateEquipmentRequest,
    ) -> Result<EquipmentItem, StorageError> {
        let mut item = self.get_equipment(id).await?;
        item.apply_update(req, Utc::now())?;
        let cal_json = item
            .grinder_calibration
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;

        sqlx::query(
            "UPDATE equipment \
             SET kind = ?1, name = ?2, is_switch = ?3, dripper_shape = ?4, filter_shape = ?5, \
                 grinder_calibration_json = ?6, memo = ?7, updated_at = ?8 \
             WHERE id = ?9 AND is_deleted = 0",
        )
        .bind(item.kind.as_str())
        .bind(&item.name)
        .bind(i64::from(item.is_switch))
        .bind(item.dripper_shape.map(|s| s.as_str()))
        .bind(item.filter_shape.map(|s| s.as_str()))
        .bind(&cal_json)
        .bind(&item.memo)
        .bind(item.updated_at.to_rfc3339())
        .bind(id.to_string())
        .execute(&self.pool)
        .await?;

        Ok(item)
    }

    async fn delete_equipment(&self, id: Uuid) -> Result<(), StorageError> {
        let mut item = self.get_equipment(id).await?;
        item.soft_delete(Utc::now());

        sqlx::query("UPDATE equipment SET is_deleted = 1, updated_at = ?1 WHERE id = ?2")
            .bind(item.updated_at.to_rfc3339())
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    async fn ensure_equipment(
        &self,
        kind: EquipmentKind,
        name: &str,
        is_switch: bool,
    ) -> Result<EquipmentItem, StorageError> {
        let trimmed = name.trim();
        let existing = sqlx::query(
            "SELECT id, kind, name, is_switch, dripper_shape, filter_shape, grinder_calibration_json, memo, \
                    created_at, updated_at, is_deleted \
             FROM equipment \
             WHERE is_deleted = 0 AND kind = ?1 AND lower(name) = lower(?2) \
             LIMIT 1",
        )
        .bind(kind.as_str())
        .bind(trimmed)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(row) = existing {
            let mut item = row_to_equipment(row)?;
            if kind == EquipmentKind::Dripper && is_switch && !item.is_switch {
                item.is_switch = true;
                item.updated_at = Utc::now();
                sqlx::query("UPDATE equipment SET is_switch = 1, updated_at = ?1 WHERE id = ?2")
                    .bind(item.updated_at.to_rfc3339())
                    .bind(item.id.to_string())
                    .execute(&self.pool)
                    .await?;
            }
            return Ok(item);
        }

        self.create_equipment(CreateEquipmentRequest {
            kind,
            name: trimmed.to_string(),
            is_switch,
            dripper_shape: None,
            filter_shape: None,
            grinder_calibration: None,
            memo: None,
        })
        .await
    }

    async fn list_beans(&self) -> Result<Vec<Bean>, StorageError> {
        let rows = sqlx::query(
            "SELECT id, name, bean_type, blend_components_json, roastery, roast_date, roast_level, flavor_notes, memo, \
                    CAST(acidity AS REAL) AS acidity, CAST(body AS REAL) AS body, CAST(fermentation AS REAL) AS fermentation, recommended_degassing_date, is_archived, \
                    image_data_url, purchase_url, region, farm, washing_station, producer, \
                    altitude, country, variety, process, crop_lot_id, crop_year, harvest_date, \
                    roaster_type, roast_lot_id, roast_duration, roast_color, moisture, \
                    bulk_density, true_density, avg_bean_diameter, screen_size, size_grade, \
                    created_at, updated_at, is_deleted, archive_number \
             FROM beans \
             WHERE is_deleted = 0 \
             ORDER BY is_archived ASC, COALESCE(roast_date, '') DESC, updated_at DESC, name COLLATE NOCASE ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_bean).collect()
    }

    async fn get_bean(&self, id: Uuid) -> Result<Bean, StorageError> {
        match self.get_bean_including_deleted(id).await? {
            Some(bean) if !bean.is_deleted => Ok(bean),
            _ => Err(StorageError::BeanNotFound(id)),
        }
    }

    async fn create_bean(&self, req: CreateBeanRequest) -> Result<Bean, StorageError> {
        let mut bean = Bean::from_create_request(req, Utc::now())?;
        let blend_json = serde_json::to_string(&bean.blend_components)?;

        // Take the write lock up front so concurrent writers (including other processes such as
        // `--mcp` stdio) can never read the same sequence value.
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if bean_archive_numbering_enabled(&mut tx).await? {
            bean.archive_number = Some(allocate_bean_archive_number(&mut tx).await?);
        }
        sqlx::query(
            "INSERT INTO beans \
             (id, name, bean_type, blend_components_json, roastery, roast_date, roast_level, flavor_notes, memo, \
              acidity, body, fermentation, recommended_degassing_date, is_archived, \
              image_data_url, purchase_url, region, farm, washing_station, producer, \
              altitude, country, variety, process, crop_lot_id, crop_year, harvest_date, \
              roaster_type, roast_lot_id, roast_duration, roast_color, moisture, \
              bulk_density, true_density, avg_bean_diameter, screen_size, size_grade, \
              created_at, updated_at, is_deleted, archive_number) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37, ?38, ?39, ?40, ?41)",
        )
        .bind(bean.id.to_string())
        .bind(&bean.name)
        .bind(bean.bean_type.as_str())
        .bind(blend_json)
        .bind(&bean.roastery)
        .bind(&bean.roast_date)
        .bind(bean.roast_level.map(|rl| rl.as_str()))
        .bind(&bean.flavor_notes)
        .bind(&bean.memo)
        .bind(bean.acidity)
        .bind(bean.body)
        .bind(bean.fermentation)
        .bind(&bean.recommended_degassing_date)
        .bind(i64::from(bean.is_archived))
        .bind(&bean.image_data_url)
        .bind(&bean.purchase_url)
        .bind(&bean.region)
        .bind(&bean.farm)
        .bind(&bean.washing_station)
        .bind(&bean.producer)
        .bind(&bean.altitude)
        .bind(&bean.country)
        .bind(&bean.variety)
        .bind(&bean.process)
        .bind(&bean.crop_lot_id)
        .bind(&bean.crop_year)
        .bind(&bean.harvest_date)
        .bind(&bean.roaster_type)
        .bind(&bean.roast_lot_id)
        .bind(&bean.roast_duration)
        .bind(&bean.roast_color)
        .bind(&bean.moisture)
        .bind(&bean.bulk_density)
        .bind(&bean.true_density)
        .bind(&bean.avg_bean_diameter)
        .bind(&bean.screen_size)
        .bind(&bean.size_grade)
        .bind(bean.created_at.to_rfc3339())
        .bind(bean.updated_at.to_rfc3339())
        .bind(i64::from(bean.is_deleted))
        .bind(archive_number_to_db(bean.archive_number)?)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        if let Some(ref r) = bean.roastery {
            let _ = self.ensure_roastery(r).await?;
        }
        Ok(bean)
    }

    async fn update_bean(&self, id: Uuid, req: UpdateBeanRequest) -> Result<Bean, StorageError> {
        let mut bean = self.get_bean(id).await?;
        bean.apply_update(req, Utc::now())?;
        let blend_json = serde_json::to_string(&bean.blend_components)?;

        sqlx::query(
            "UPDATE beans \
             SET name = ?1, bean_type = ?2, blend_components_json = ?3, roastery = ?4, \
                 roast_date = ?5, roast_level = ?6, flavor_notes = ?7, \
                 memo = ?8, acidity = ?9, body = ?10, fermentation = ?11, \
                 recommended_degassing_date = ?12, is_archived = ?13, image_data_url = ?14, \
                 purchase_url = ?15, region = ?16, farm = ?17, washing_station = ?18, \
                 producer = ?19, altitude = ?20, \
                 country = ?21, variety = ?22, process = ?23, crop_lot_id = ?24, crop_year = ?25, \
                 harvest_date = ?26, roaster_type = ?27, roast_lot_id = ?28, roast_duration = ?29, \
                 roast_color = ?30, moisture = ?31, bulk_density = ?32, true_density = ?33, \
                 avg_bean_diameter = ?34, screen_size = ?35, size_grade = ?36, updated_at = ?37, \
                 archive_number = ?38 \
             WHERE id = ?39 AND is_deleted = 0",
        )
        .bind(&bean.name)
        .bind(bean.bean_type.as_str())
        .bind(blend_json)
        .bind(&bean.roastery)
        .bind(&bean.roast_date)
        .bind(bean.roast_level.map(|rl| rl.as_str()))
        .bind(&bean.flavor_notes)
        .bind(&bean.memo)
        .bind(bean.acidity)
        .bind(bean.body)
        .bind(bean.fermentation)
        .bind(&bean.recommended_degassing_date)
        .bind(i64::from(bean.is_archived))
        .bind(&bean.image_data_url)
        .bind(&bean.purchase_url)
        .bind(&bean.region)
        .bind(&bean.farm)
        .bind(&bean.washing_station)
        .bind(&bean.producer)
        .bind(&bean.altitude)
        .bind(&bean.country)
        .bind(&bean.variety)
        .bind(&bean.process)
        .bind(&bean.crop_lot_id)
        .bind(&bean.crop_year)
        .bind(&bean.harvest_date)
        .bind(&bean.roaster_type)
        .bind(&bean.roast_lot_id)
        .bind(&bean.roast_duration)
        .bind(&bean.roast_color)
        .bind(&bean.moisture)
        .bind(&bean.bulk_density)
        .bind(&bean.true_density)
        .bind(&bean.avg_bean_diameter)
        .bind(&bean.screen_size)
        .bind(&bean.size_grade)
        .bind(bean.updated_at.to_rfc3339())
        .bind(archive_number_to_db(bean.archive_number)?)
        .bind(id.to_string())
        .execute(&self.pool)
        .await?;

        if let Some(ref r) = bean.roastery {
            let _ = self.ensure_roastery(r).await?;
        }
        Ok(bean)
    }

    async fn delete_bean(&self, id: Uuid) -> Result<(), StorageError> {
        let mut bean = self.get_bean(id).await?;
        bean.soft_delete(Utc::now());

        sqlx::query("UPDATE beans SET is_deleted = 1, updated_at = ?1 WHERE id = ?2")
            .bind(bean.updated_at.to_rfc3339())
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    async fn list_roasteries(&self) -> Result<Vec<Roastery>, StorageError> {
        let rows = sqlx::query(
            "SELECT id, name, created_at, updated_at, is_deleted \
             FROM roasteries WHERE is_deleted = 0 \
             ORDER BY name COLLATE NOCASE ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_roastery).collect()
    }

    async fn get_roastery(&self, id: Uuid) -> Result<Roastery, StorageError> {
        match self.get_roastery_including_deleted(id).await? {
            Some(item) if !item.is_deleted => Ok(item),
            _ => Err(StorageError::RoasteryNotFound(id)),
        }
    }

    async fn create_roastery(&self, req: CreateRoasteryRequest) -> Result<Roastery, StorageError> {
        let trimmed = req.name.trim();
        let candidate = Roastery::from_create_request(req.clone(), Utc::now())?;
        if let Some(existing) = sqlx::query(
            "SELECT id, name, created_at, updated_at, is_deleted \
             FROM roasteries \
             WHERE is_deleted = 0 AND LOWER(TRIM(name)) = LOWER(TRIM(?1)) \
             LIMIT 1",
        )
        .bind(trimmed)
        .fetch_optional(&self.pool)
        .await?
        {
            return row_to_roastery(existing);
        }

        sqlx::query(
            "INSERT INTO roasteries (id, name, created_at, updated_at, is_deleted) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(candidate.id.to_string())
        .bind(&candidate.name)
        .bind(candidate.created_at.to_rfc3339())
        .bind(candidate.updated_at.to_rfc3339())
        .bind(i64::from(candidate.is_deleted))
        .execute(&self.pool)
        .await?;

        Ok(candidate)
    }

    async fn update_roastery(
        &self,
        id: Uuid,
        req: UpdateRoasteryRequest,
    ) -> Result<Roastery, StorageError> {
        let mut item = self.get_roastery(id).await?;
        let old_name = item.name.clone();
        item.apply_update(req, Utc::now())?;

        if let Some(conflict_row) = sqlx::query(
            "SELECT id FROM roasteries \
             WHERE is_deleted = 0 AND id != ?1 AND LOWER(TRIM(name)) = LOWER(TRIM(?2)) \
             LIMIT 1",
        )
        .bind(id.to_string())
        .bind(&item.name)
        .fetch_optional(&self.pool)
        .await?
        {
            let _ = conflict_row;
            return Err(StorageError::DuplicateRoastery(item.name));
        }

        let mut tx = self.pool.begin().await?;
        let now_str = item.updated_at.to_rfc3339();
        sqlx::query(
            "UPDATE roasteries SET name = ?1, updated_at = ?2 WHERE id = ?3 AND is_deleted = 0",
        )
        .bind(&item.name)
        .bind(&now_str)
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE beans SET roastery = ?1, updated_at = ?2 \
             WHERE is_deleted = 0 AND roastery IS NOT NULL AND LOWER(TRIM(roastery)) = LOWER(TRIM(?3))",
        )
        .bind(&item.name)
        .bind(&now_str)
        .bind(&old_name)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(item)
    }

    async fn delete_roastery(&self, id: Uuid) -> Result<(), StorageError> {
        let mut item = self.get_roastery(id).await?;
        item.soft_delete(Utc::now());

        sqlx::query("UPDATE roasteries SET is_deleted = 1, updated_at = ?1 WHERE id = ?2")
            .bind(item.updated_at.to_rfc3339())
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    async fn ensure_roastery(&self, name: &str) -> Result<Roastery, StorageError> {
        let trimmed = name.trim();
        self.create_roastery(CreateRoasteryRequest {
            name: trimmed.to_string(),
        })
        .await
    }

    async fn export_snapshot(&self) -> Result<SyncSnapshot, StorageError> {
        let recipe_rows = sqlx::query(
            "SELECT id, name, grinder, dripper, filter, brew_style, ice_g, is_switch_dripper, grind_json, \
                    water_temp_min_c, water_temp_max_c, ref_coffee_g, ref_yield_g, ref_yield_max_g, \
                    total_time_min_sec, total_time_max_sec, pours_json, description, water_rec_kind, water_rec_value, memo, \
                    recipe_category, additives_json, created_at, updated_at, is_deleted \
             FROM recipes ORDER BY created_at ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let note_rows = sqlx::query(
            "SELECT id, recipe_id, brewed_at, consumed_date, bean_id, bean_name, roastery, roast_date, \
                    roast_level, actual_grinder, actual_filter, grinder_setting, actual_micron, \
                    water_temp_c, total_time_sec, actual_coffee_g, actual_water_g, \
                    actual_yield_g, tds_percent, extraction_yield_percent, scores_json, tasting_notes, next_adjustment, \
                    created_at, updated_at, is_deleted \
             FROM cupping_notes ORDER BY created_at ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let equipment_rows = sqlx::query(
            "SELECT id, kind, name, is_switch, dripper_shape, filter_shape, grinder_calibration_json, memo, \
                    created_at, updated_at, is_deleted \
             FROM equipment ORDER BY created_at ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let bean_rows = sqlx::query(
            "SELECT id, name, bean_type, blend_components_json, roastery, roast_date, roast_level, flavor_notes, memo, \
                    CAST(acidity AS REAL) AS acidity, CAST(body AS REAL) AS body, CAST(fermentation AS REAL) AS fermentation, recommended_degassing_date, is_archived, \
                    image_data_url, purchase_url, region, farm, washing_station, producer, \
                    altitude, country, variety, process, crop_lot_id, crop_year, harvest_date, \
                    roaster_type, roast_lot_id, roast_duration, roast_color, moisture, \
                    bulk_density, true_density, avg_bean_diameter, screen_size, size_grade, \
                    created_at, updated_at, is_deleted, archive_number \
             FROM beans ORDER BY created_at ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let roastery_rows = sqlx::query(
            "SELECT id, name, created_at, updated_at, is_deleted \
             FROM roasteries ORDER BY created_at ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(SyncSnapshot {
            schema_version: SyncSnapshot::CURRENT_SCHEMA_VERSION,
            exported_at: Utc::now(),
            recipes: recipe_rows
                .into_iter()
                .map(row_to_recipe)
                .collect::<Result<Vec<_>, _>>()?,
            cupping_notes: note_rows
                .into_iter()
                .map(row_to_note)
                .collect::<Result<Vec<_>, _>>()?,
            equipment: equipment_rows
                .into_iter()
                .map(row_to_equipment)
                .collect::<Result<Vec<_>, _>>()?,
            beans: bean_rows
                .into_iter()
                .map(row_to_bean)
                .collect::<Result<Vec<_>, _>>()?,
            roasteries: roastery_rows
                .into_iter()
                .map(row_to_roastery)
                .collect::<Result<Vec<_>, _>>()?,
        })
    }

    async fn apply_snapshot(&self, snapshot: &SyncSnapshot) -> Result<(), StorageError> {
        let mut tx = self.pool.begin().await?;
        upsert_snapshot_in_tx(&mut tx, snapshot).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn replace_snapshot(&self, snapshot: &SyncSnapshot) -> Result<(), StorageError> {
        snapshot.validate_schema_and_entities()?;
        snapshot.validate_referential_integrity()?;
        let mut tx = self.pool.begin().await?;
        // Wipe only data tables in FK-safe order; never touch local `sync_settings`.
        sqlx::query("DELETE FROM cupping_notes")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM recipes").execute(&mut *tx).await?;
        sqlx::query("DELETE FROM beans").execute(&mut *tx).await?;
        sqlx::query("DELETE FROM equipment")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM roasteries")
            .execute(&mut *tx)
            .await?;
        upsert_snapshot_in_tx(&mut tx, snapshot).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn import_database(
        &self,
        req: &DbImportRequest,
    ) -> Result<DbImportResultDto, StorageError> {
        req.snapshot.validate_schema_and_entities()?;
        match req.mode {
            DbImportMode::Merge => {
                let local = self.export_snapshot().await?;
                let (merged, report) = merge_lww(&local, &req.snapshot);
                merged.validate_referential_integrity()?;
                self.apply_snapshot(&merged).await?;
                self.backfill_roasteries_from_beans().await?;
                let final_snap = self.export_snapshot().await?;
                Ok(DbImportResultDto {
                    mode: DbImportMode::Merge,
                    imported_at: Utc::now(),
                    counts: final_snap.counts(),
                    merge_report: Some(report),
                })
            }
            DbImportMode::Replace => {
                req.snapshot.validate_referential_integrity()?;
                self.replace_snapshot(&req.snapshot).await?;
                self.backfill_roasteries_from_beans().await?;
                let final_snap = self.export_snapshot().await?;
                Ok(DbImportResultDto {
                    mode: DbImportMode::Replace,
                    imported_at: Utc::now(),
                    counts: final_snap.counts(),
                    merge_report: None,
                })
            }
        }
    }

    async fn load_sync_settings(&self) -> Result<SyncSettings, StorageError> {
        let row = sqlx::query(
            "SELECT trigger_mode, active_provider, backend_config_json, \
                    quota_paused_date, quota_last_status, quota_last_message, quota_override_date, \
                    last_synced_at, last_sync_error, updated_at \
             FROM sync_settings WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await?;

        let Some(row) = row else {
            return Ok(SyncSettings::default_at(Utc::now()));
        };

        let trigger_str: String = row.try_get("trigger_mode")?;
        let trigger_mode =
            trigger_str
                .parse::<SyncTriggerMode>()
                .map_err(|err| StorageError::DataCorruption {
                    field: "sync_settings.trigger_mode",
                    message: err.to_string(),
                })?;

        let quota_last_status_i64: Option<i64> = row.try_get("quota_last_status")?;
        let quota_last_status = quota_last_status_i64
            .map(|v| {
                u16::try_from(v).map_err(|_| StorageError::DataCorruption {
                    field: "sync_settings.quota_last_status",
                    message: format!("out of u16 range: {v}"),
                })
            })
            .transpose()?;

        let last_synced_opt: Option<String> = row.try_get("last_synced_at")?;
        let last_synced_at = last_synced_opt
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|s| parse_datetime("sync_settings.last_synced_at", s))
            .transpose()?;

        let updated_str: String = row.try_get("updated_at")?;
        let updated_at = parse_datetime("sync_settings.updated_at", &updated_str)?;

        Ok(SyncSettings {
            trigger_mode,
            active_provider: row.try_get("active_provider")?,
            backend_config_json: row.try_get("backend_config_json")?,
            quota: SyncQuotaState {
                paused_date: row.try_get("quota_paused_date")?,
                last_error_status: quota_last_status,
                last_error_message: row.try_get("quota_last_message")?,
                override_approved_date: row.try_get("quota_override_date")?,
            },
            last_synced_at,
            last_sync_error: row.try_get("last_sync_error")?,
            updated_at,
        })
    }

    async fn save_sync_settings(&self, settings: &SyncSettings) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO sync_settings \
             (id, trigger_mode, active_provider, backend_config_json, \
              quota_paused_date, quota_last_status, quota_last_message, quota_override_date, \
              last_synced_at, last_sync_error, updated_at) \
             VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
             ON CONFLICT(id) DO UPDATE SET \
               trigger_mode = excluded.trigger_mode, \
               active_provider = excluded.active_provider, \
               backend_config_json = excluded.backend_config_json, \
               quota_paused_date = excluded.quota_paused_date, \
               quota_last_status = excluded.quota_last_status, \
               quota_last_message = excluded.quota_last_message, \
               quota_override_date = excluded.quota_override_date, \
               last_synced_at = excluded.last_synced_at, \
               last_sync_error = excluded.last_sync_error, \
               updated_at = excluded.updated_at",
        )
        .bind(settings.trigger_mode.as_str())
        .bind(&settings.active_provider)
        .bind(&settings.backend_config_json)
        .bind(&settings.quota.paused_date)
        .bind(settings.quota.last_error_status.map(i64::from))
        .bind(&settings.quota.last_error_message)
        .bind(&settings.quota.override_approved_date)
        .bind(settings.last_synced_at.map(|dt| dt.to_rfc3339()))
        .bind(&settings.last_sync_error)
        .bind(settings.updated_at.to_rfc3339())
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    async fn load_user_preferences(&self) -> Result<UserPreferences, StorageError> {
        let Some(raw) = self.load_pref_json("user_preferences").await? else {
            return Ok(UserPreferences::default());
        };
        serde_json::from_str::<UserPreferences>(&raw).map_err(StorageError::from)
    }

    async fn save_user_preferences(
        &self,
        prefs: &UserPreferences,
    ) -> Result<UserPreferences, StorageError> {
        let mut stored = prefs.clone();
        stored.updated_at = Some(Utc::now().to_rfc3339());
        let json = serde_json::to_string(&stored)?;
        self.save_pref_json("user_preferences", &json).await?;
        Ok(stored)
    }

    async fn load_pref_json(&self, key: &str) -> Result<Option<String>, StorageError> {
        let row = sqlx::query("SELECT value_json FROM user_preferences WHERE pref_key = ?1")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some(r.try_get("value_json")?)),
            None => Ok(None),
        }
    }

    async fn save_pref_json(&self, key: &str, value_json: &str) -> Result<(), StorageError> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT INTO user_preferences (pref_key, value_json, updated_at) \
             VALUES (?1, ?2, ?3) \
             ON CONFLICT(pref_key) DO UPDATE SET \
               value_json = excluded.value_json, \
               updated_at = excluded.updated_at",
        )
        .bind(key)
        .bind(value_json)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_db_revision(&self) -> Result<u64, StorageError> {
        let rev = sqlx::query_scalar::<_, i64>("SELECT rev FROM db_revision WHERE id = 1")
            .fetch_optional(&self.pool)
            .await?
            .unwrap_or(1);
        u64::try_from(rev).map_err(|_| StorageError::DataCorruption {
            field: "db_revision.rev",
            message: format!("out of u64 range: {rev}"),
        })
    }
}

/// Reads `bean_archive_numbering` inside `tx`. Missing or unreadable preferences mean enabled,
/// so a corrupt preferences row never blocks saving beans.
async fn bean_archive_numbering_enabled(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
) -> Result<bool, StorageError> {
    let raw = sqlx::query_scalar::<_, String>(
        "SELECT value_json FROM user_preferences WHERE pref_key = 'user_preferences'",
    )
    .fetch_optional(&mut **tx)
    .await?;
    let Some(raw) = raw else {
        return Ok(UserPreferences::default().bean_archive_numbering);
    };
    let prefs = serde_json::from_str::<UserPreferences>(&raw).unwrap_or_else(|err| {
        tracing::warn!("unreadable user preferences, using archive numbering default: {err}");
        UserPreferences::default()
    });
    Ok(prefs.bean_archive_numbering)
}

/// Consumes and returns the next permanent bean archive number.
async fn allocate_bean_archive_number(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
) -> Result<u64, StorageError> {
    sqlx::query(
        "INSERT OR IGNORE INTO app_sequences (seq_name, next_value) \
         VALUES ('bean_archive_number', COALESCE((SELECT MAX(archive_number) FROM beans), 0) + 1)",
    )
    .execute(&mut **tx)
    .await?;
    let allocated = sqlx::query_scalar::<_, i64>(
        "UPDATE app_sequences SET next_value = next_value + 1 \
         WHERE seq_name = 'bean_archive_number' \
         RETURNING next_value - 1",
    )
    .fetch_one(&mut **tx)
    .await?;
    archive_number_from_db(allocated)
}

/// Moves the archive sequence past every stored number. It never moves backwards.
async fn advance_bean_archive_sequence(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO app_sequences (seq_name, next_value) \
         VALUES ('bean_archive_number', COALESCE((SELECT MAX(archive_number) FROM beans), 0) + 1) \
         ON CONFLICT(seq_name) DO UPDATE SET \
           next_value = MAX(app_sequences.next_value, excluded.next_value)",
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Rejects values that would overflow SQLite's signed integers once the sequence advances past them.
fn archive_number_to_db(value: Option<u64>) -> Result<Option<i64>, StorageError> {
    value
        .map(|n| {
            i64::try_from(n)
                .ok()
                .filter(|v| *v < i64::MAX)
                .ok_or_else(|| StorageError::DataCorruption {
                    field: "beans.archive_number",
                    message: format!("out of supported range: {n}"),
                })
        })
        .transpose()
}

fn archive_number_from_db(value: i64) -> Result<u64, StorageError> {
    u64::try_from(value).map_err(|_| StorageError::DataCorruption {
        field: "beans.archive_number",
        message: format!("out of u64 range: {value}"),
    })
}

async fn reconcile_migration_line_endings(
    pool: &SqlitePool,
    migrator: &Migrator,
) -> Result<(), StorageError> {
    let table_exists = sqlx::query_scalar::<_, i64>(
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_optional(pool)
    .await?
    .is_some();
    if !table_exists {
        return Ok(());
    }

    let rows = sqlx::query("SELECT version, checksum FROM _sqlx_migrations")
        .fetch_all(pool)
        .await?;

    for row in rows {
        let version: i64 = row.try_get("version")?;
        let db_checksum: Vec<u8> = row.try_get("checksum")?;
        let Some(m) = migrator.iter().find(|item| item.version == version) else {
            continue;
        };
        if db_checksum.as_slice() == m.checksum.as_ref() {
            continue;
        }

        let lf_sql = m.sql.replace("\r\n", "\n");
        let crlf_sql = lf_sql.replace('\n', "\r\n");
        let lf_checksum = Migration::new(
            m.version,
            m.description.clone(),
            m.migration_type,
            Cow::Owned(lf_sql),
            m.no_tx,
        )
        .checksum;
        let crlf_checksum = Migration::new(
            m.version,
            m.description.clone(),
            m.migration_type,
            Cow::Owned(crlf_sql),
            m.no_tx,
        )
        .checksum;

        if db_checksum.as_slice() == lf_checksum.as_ref()
            || db_checksum.as_slice() == crlf_checksum.as_ref()
        {
            sqlx::query("UPDATE _sqlx_migrations SET checksum = ?1 WHERE version = ?2")
                .bind(m.checksum.as_ref())
                .bind(version)
                .execute(pool)
                .await?;
        }
    }

    Ok(())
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
    let grinder_raw: String = row.try_get("grinder")?;
    let brew_style_str: String = row.try_get("brew_style")?;
    let ice_g: Option<f64> = row.try_get("ice_g")?;
    let is_switch_int: i64 = row.try_get("is_switch_dripper")?;
    let grind_json_opt: Option<String> = row.try_get("grind_json")?;
    let total_time_min_opt: Option<i64> = row.try_get("total_time_min_sec")?;
    let total_time_max_opt: Option<i64> = row.try_get("total_time_max_sec")?;
    let pours_json: String = row.try_get("pours_json")?;
    let created_str: String = row.try_get("created_at")?;
    let updated_str: String = row.try_get("updated_at")?;
    let is_deleted_int: i64 = row.try_get("is_deleted")?;

    let grinder = if grinder_raw.trim().is_empty() {
        None
    } else {
        Some(grinder_raw)
    };
    let grind: GrindSpec = match grind_json_opt.as_deref() {
        Some(raw) if !raw.trim().is_empty() => serde_json::from_str(raw)?,
        _ => GrindSpec::default(),
    };
    let total_time_min_sec = total_time_min_opt
        .map(|val| {
            u32::try_from(val).map_err(|_| StorageError::DataCorruption {
                field: "recipes.total_time_min_sec",
                message: format!("out of u32 range: {val}"),
            })
        })
        .transpose()?;
    let total_time_max_sec = total_time_max_opt
        .map(|val| {
            u32::try_from(val).map_err(|_| StorageError::DataCorruption {
                field: "recipes.total_time_max_sec",
                message: format!("out of u32 range: {val}"),
            })
        })
        .transpose()?;

    let brew_style =
        brew_style_str
            .parse::<BrewStyle>()
            .map_err(|err| StorageError::DataCorruption {
                field: "recipes.brew_style",
                message: err.to_string(),
            })?;

    let recipe_category_str: String = row.try_get("recipe_category")?;
    let recipe_category = recipe_category_str
        .parse::<RecipeCategory>()
        .map_err(|err| StorageError::DataCorruption {
            field: "recipes.recipe_category",
            message: err.to_string(),
        })?;
    let additives_json: String = row.try_get("additives_json")?;

    let water_rec_kind_opt: Option<String> = row.try_get("water_rec_kind")?;
    let water_rec_val_opt: Option<String> = row.try_get("water_rec_value")?;
    let water_recommendation = match (
        water_rec_kind_opt
            .as_deref()
            .filter(|s| !s.trim().is_empty()),
        water_rec_val_opt.filter(|s| !s.trim().is_empty()),
    ) {
        (Some(k), Some(v)) => {
            let kind = k.parse::<WaterRecommendationKind>().map_err(|err| {
                StorageError::DataCorruption {
                    field: "recipes.water_rec_kind",
                    message: err.to_string(),
                }
            })?;
            Some(WaterRecommendation { kind, value: v })
        }
        _ => None,
    };

    Ok(Recipe {
        id: parse_uuid("recipes.id", &id_str)?,
        name: row.try_get("name")?,
        grinder,
        dripper: row.try_get("dripper")?,
        filter: row.try_get("filter")?,
        brew_style,
        recipe_category,
        additives: serde_json::from_str(&additives_json)?,
        ice_g,
        is_switch_dripper: is_switch_int != 0,
        grind,
        water_temp_min_c: row.try_get("water_temp_min_c")?,
        water_temp_max_c: row.try_get("water_temp_max_c")?,
        ref_coffee_g: row.try_get("ref_coffee_g")?,
        ref_yield_g: row.try_get("ref_yield_g")?,
        ref_yield_max_g: row.try_get("ref_yield_max_g")?,
        total_time_min_sec,
        total_time_max_sec,
        pours: serde_json::from_str::<Vec<PourStep>>(&pours_json)?,
        description: row.try_get("description")?,
        water_recommendation,
        memo: row.try_get("memo")?,
        created_at: parse_datetime("recipes.created_at", &created_str)?,
        updated_at: parse_datetime("recipes.updated_at", &updated_str)?,
        is_deleted: is_deleted_int != 0,
    })
}

fn row_to_note(row: SqliteRow) -> Result<CuppingNote, StorageError> {
    let id_str: String = row.try_get("id")?;
    let recipe_id_str: String = row.try_get("recipe_id")?;
    let bean_id_opt: Option<String> = row.try_get("bean_id")?;
    let brewed_str: String = row.try_get("brewed_at")?;
    let roast_str: String = row.try_get("roast_level")?;
    let actual_micron_opt: Option<i64> = row.try_get("actual_micron")?;
    let total_time_opt: Option<i64> = row.try_get("total_time_sec")?;
    let scores_json: String = row.try_get("scores_json")?;
    let created_str: String = row.try_get("created_at")?;
    let updated_str: String = row.try_get("updated_at")?;
    let is_deleted_int: i64 = row.try_get("is_deleted")?;

    let bean_id = bean_id_opt
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| parse_uuid("cupping_notes.bean_id", s))
        .transpose()?;

    let actual_micron = actual_micron_opt
        .map(|val| {
            u32::try_from(val).map_err(|_| StorageError::DataCorruption {
                field: "cupping_notes.actual_micron",
                message: format!("out of u32 range: {val}"),
            })
        })
        .transpose()?;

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
        consumed_date: row.try_get("consumed_date")?,
        bean_id,
        bean_name: row.try_get("bean_name")?,
        roastery: row.try_get("roastery")?,
        roast_date: row.try_get("roast_date")?,
        roast_level: roast_str.parse::<RoastLevel>()?,
        actual_grinder: row.try_get("actual_grinder")?,
        actual_filter: row.try_get("actual_filter")?,
        grinder_setting: row.try_get("grinder_setting")?,
        actual_micron,
        water_temp_c: row.try_get("water_temp_c")?,
        total_time_sec,
        actual_coffee_g: row.try_get("actual_coffee_g")?,
        actual_water_g: row.try_get("actual_water_g")?,
        actual_yield_g: row.try_get("actual_yield_g")?,
        tds_percent: row.try_get("tds_percent")?,
        extraction_yield_percent: row.try_get("extraction_yield_percent")?,
        scores: parse_scores(&scores_json)?,
        tasting_notes: row.try_get("tasting_notes")?,
        cupping_memo: row.try_get("next_adjustment")?,
        created_at: parse_datetime("cupping_notes.created_at", &created_str)?,
        updated_at: parse_datetime("cupping_notes.updated_at", &updated_str)?,
        is_deleted: is_deleted_int != 0,
    })
}

fn parse_scores(raw: &str) -> Result<CuppingScores, StorageError> {
    if let Ok(scores) = serde_json::from_str::<CuppingScores>(raw) {
        return Ok(scores);
    }
    // Gracefully migrate legacy v0.1.x 7-axis (1..=5) score JSON objects.
    let val: serde_json::Value = serde_json::from_str(raw)?;
    let get = |k: &str| val.get(k).and_then(|v| v.as_f64()).unwrap_or(3.0);
    let legacy_overall = val.get("overall").and_then(|v| v.as_f64()).unwrap_or(4.0);
    Ok(CuppingScores {
        system: cofestory_core::ScoreSystem::Standard,
        aroma: get("aroma"),
        acidity: get("acidity"),
        sweetness: get("sweetness"),
        bitterness: get("bitterness"),
        body: get("body"),
        overall_score: (legacy_overall * 20.0).clamp(0.0, 100.0),
        coe: None,
    })
}

fn row_to_equipment(row: SqliteRow) -> Result<EquipmentItem, StorageError> {
    let id_str: String = row.try_get("id")?;
    let kind_str: String = row.try_get("kind")?;
    let is_switch_int: i64 = row.try_get("is_switch")?;
    let dripper_shape_opt: Option<String> = row.try_get("dripper_shape")?;
    let filter_shape_opt: Option<String> = row.try_get("filter_shape")?;
    let cal_json_opt: Option<String> = row.try_get("grinder_calibration_json")?;
    let created_str: String = row.try_get("created_at")?;
    let updated_str: String = row.try_get("updated_at")?;
    let is_deleted_int: i64 = row.try_get("is_deleted")?;

    let dripper_shape = dripper_shape_opt
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.parse::<DripperShape>())
        .transpose()?;
    let filter_shape = filter_shape_opt
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.parse::<FilterShape>())
        .transpose()?;
    let grinder_calibration: Option<GrinderClickCalibration> = match cal_json_opt.as_deref() {
        Some(raw) if !raw.trim().is_empty() => serde_json::from_str(raw)?,
        _ => None,
    };

    Ok(EquipmentItem {
        id: parse_uuid("equipment.id", &id_str)?,
        kind: kind_str.parse::<EquipmentKind>()?,
        name: row.try_get("name")?,
        is_switch: is_switch_int != 0,
        dripper_shape,
        filter_shape,
        grinder_calibration,
        memo: row.try_get("memo")?,
        created_at: parse_datetime("equipment.created_at", &created_str)?,
        updated_at: parse_datetime("equipment.updated_at", &updated_str)?,
        is_deleted: is_deleted_int != 0,
    })
}

fn row_to_bean(row: SqliteRow) -> Result<Bean, StorageError> {
    let id_str: String = row.try_get("id")?;
    let bean_type_opt: Option<String> = row.try_get("bean_type")?;
    let blend_json_opt: Option<String> = row.try_get("blend_components_json")?;
    let roast_opt: Option<String> = row.try_get("roast_level")?;
    let acidity: Option<f64> = row.try_get("acidity")?;
    let body: Option<f64> = row.try_get("body")?;
    let fermentation: Option<f64> = row.try_get("fermentation")?;
    let is_archived_int: i64 = row.try_get("is_archived")?;
    let created_str: String = row.try_get("created_at")?;
    let updated_str: String = row.try_get("updated_at")?;
    let is_deleted_int: i64 = row.try_get("is_deleted")?;

    let bean_type = bean_type_opt
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.parse::<BeanType>())
        .transpose()?
        .unwrap_or_default();

    let blend_components: Vec<BlendComponent> = match blend_json_opt.as_deref() {
        Some(raw) if !raw.trim().is_empty() => serde_json::from_str(raw)?,
        _ => Vec::new(),
    };

    let roast_level = roast_opt
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.parse::<RoastLevel>())
        .transpose()?;

    Ok(Bean {
        id: parse_uuid("beans.id", &id_str)?,
        archive_number: row
            .try_get::<Option<i64>, _>("archive_number")?
            .map(archive_number_from_db)
            .transpose()?,
        name: row.try_get("name")?,
        bean_type,
        blend_components,
        roastery: row.try_get("roastery")?,
        roast_date: row.try_get("roast_date")?,
        roast_level,
        flavor_notes: row.try_get("flavor_notes")?,
        memo: row.try_get("memo")?,
        acidity,
        body,
        fermentation,
        recommended_degassing_date: row.try_get("recommended_degassing_date")?,
        is_archived: is_archived_int != 0,
        image_data_url: row.try_get("image_data_url")?,
        purchase_url: row.try_get("purchase_url")?,
        region: row.try_get("region")?,
        farm: row.try_get("farm")?,
        washing_station: row.try_get("washing_station")?,
        producer: row.try_get("producer")?,
        altitude: row.try_get("altitude")?,
        country: row.try_get("country")?,
        variety: row.try_get("variety")?,
        process: row.try_get("process")?,
        crop_lot_id: row.try_get("crop_lot_id")?,
        crop_year: row.try_get("crop_year")?,
        harvest_date: row.try_get("harvest_date")?,
        roaster_type: row.try_get("roaster_type")?,
        roast_lot_id: row.try_get("roast_lot_id")?,
        roast_duration: row.try_get("roast_duration")?,
        roast_color: row.try_get("roast_color")?,
        moisture: row.try_get("moisture")?,
        bulk_density: row.try_get("bulk_density")?,
        true_density: row.try_get("true_density")?,
        avg_bean_diameter: row.try_get("avg_bean_diameter")?,
        screen_size: row.try_get("screen_size")?,
        size_grade: row.try_get("size_grade")?,
        created_at: parse_datetime("beans.created_at", &created_str)?,
        updated_at: parse_datetime("beans.updated_at", &updated_str)?,
        is_deleted: is_deleted_int != 0,
    })
}

fn row_to_roastery(row: SqliteRow) -> Result<Roastery, StorageError> {
    let id_str: String = row.try_get("id")?;
    let created_str: String = row.try_get("created_at")?;
    let updated_str: String = row.try_get("updated_at")?;
    let is_deleted_int: i64 = row.try_get("is_deleted")?;

    Ok(Roastery {
        id: parse_uuid("roasteries.id", &id_str)?,
        name: row.try_get("name")?,
        created_at: parse_datetime("roasteries.created_at", &created_str)?,
        updated_at: parse_datetime("roasteries.updated_at", &updated_str)?,
        is_deleted: is_deleted_int != 0,
    })
}

async fn upsert_snapshot_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    snapshot: &SyncSnapshot,
) -> Result<(), StorageError> {
    for roastery in &snapshot.roasteries {
        sqlx::query(
            "INSERT INTO roasteries (id, name, created_at, updated_at, is_deleted) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT(id) DO UPDATE SET \
               name = excluded.name, \
               created_at = excluded.created_at, \
               updated_at = excluded.updated_at, \
               is_deleted = excluded.is_deleted",
        )
        .bind(roastery.id.to_string())
        .bind(&roastery.name)
        .bind(roastery.created_at.to_rfc3339())
        .bind(roastery.updated_at.to_rfc3339())
        .bind(i64::from(roastery.is_deleted))
        .execute(&mut **tx)
        .await?;
    }

    for item in &snapshot.equipment {
        let cal_json = item
            .grinder_calibration
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        sqlx::query(
            "INSERT INTO equipment \
             (id, kind, name, is_switch, dripper_shape, filter_shape, grinder_calibration_json, memo, \
              created_at, updated_at, is_deleted) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
             ON CONFLICT(id) DO UPDATE SET \
               kind = excluded.kind, \
               name = excluded.name, \
               is_switch = excluded.is_switch, \
               dripper_shape = excluded.dripper_shape, \
               filter_shape = excluded.filter_shape, \
               grinder_calibration_json = excluded.grinder_calibration_json, \
               memo = excluded.memo, \
               created_at = excluded.created_at, \
               updated_at = excluded.updated_at, \
               is_deleted = excluded.is_deleted",
        )
        .bind(item.id.to_string())
        .bind(item.kind.as_str())
        .bind(&item.name)
        .bind(i64::from(item.is_switch))
        .bind(item.dripper_shape.map(|s| s.as_str()))
        .bind(item.filter_shape.map(|s| s.as_str()))
        .bind(&cal_json)
        .bind(&item.memo)
        .bind(item.created_at.to_rfc3339())
        .bind(item.updated_at.to_rfc3339())
        .bind(i64::from(item.is_deleted))
        .execute(&mut **tx)
        .await?;
    }

    // Numbers are permanent: a record edited by a pre-v0.4.4 client carries no `archive_number`,
    // so the upsert keeps the local value instead of clearing it.
    for bean in &snapshot.beans {
        let blend_json = serde_json::to_string(&bean.blend_components)?;
        sqlx::query(
            "INSERT INTO beans \
             (id, name, bean_type, blend_components_json, roastery, roast_date, roast_level, flavor_notes, memo, \
              acidity, body, fermentation, recommended_degassing_date, is_archived, \
              image_data_url, purchase_url, region, farm, washing_station, producer, \
              altitude, country, variety, process, crop_lot_id, crop_year, harvest_date, \
              roaster_type, roast_lot_id, roast_duration, roast_color, moisture, \
              bulk_density, true_density, avg_bean_diameter, screen_size, size_grade, \
              created_at, updated_at, is_deleted, archive_number) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37, ?38, ?39, ?40, ?41) \
             ON CONFLICT(id) DO UPDATE SET \
               name = excluded.name, \
               bean_type = excluded.bean_type, \
               blend_components_json = excluded.blend_components_json, \
               roastery = excluded.roastery, \
               roast_date = excluded.roast_date, \
               roast_level = excluded.roast_level, \
               flavor_notes = excluded.flavor_notes, \
               memo = excluded.memo, \
               acidity = excluded.acidity, \
               body = excluded.body, \
               fermentation = excluded.fermentation, \
               recommended_degassing_date = excluded.recommended_degassing_date, \
               is_archived = excluded.is_archived, \
               image_data_url = excluded.image_data_url, \
               purchase_url = excluded.purchase_url, \
               region = excluded.region, \
               farm = excluded.farm, \
               washing_station = excluded.washing_station, \
               producer = excluded.producer, \
               altitude = excluded.altitude, \
               country = excluded.country, \
               variety = excluded.variety, \
               process = excluded.process, \
               crop_lot_id = excluded.crop_lot_id, \
               crop_year = excluded.crop_year, \
               harvest_date = excluded.harvest_date, \
               roaster_type = excluded.roaster_type, \
               roast_lot_id = excluded.roast_lot_id, \
               roast_duration = excluded.roast_duration, \
               roast_color = excluded.roast_color, \
               moisture = excluded.moisture, \
               bulk_density = excluded.bulk_density, \
               true_density = excluded.true_density, \
               avg_bean_diameter = excluded.avg_bean_diameter, \
               screen_size = excluded.screen_size, \
               size_grade = excluded.size_grade, \
               created_at = excluded.created_at, \
               updated_at = excluded.updated_at, \
               is_deleted = excluded.is_deleted, \
               archive_number = COALESCE(excluded.archive_number, beans.archive_number)",
        )
        .bind(bean.id.to_string())
        .bind(&bean.name)
        .bind(bean.bean_type.as_str())
        .bind(blend_json)
        .bind(&bean.roastery)
        .bind(&bean.roast_date)
        .bind(bean.roast_level.map(|rl| rl.as_str()))
        .bind(&bean.flavor_notes)
        .bind(&bean.memo)
        .bind(bean.acidity)
        .bind(bean.body)
        .bind(bean.fermentation)
        .bind(&bean.recommended_degassing_date)
        .bind(i64::from(bean.is_archived))
        .bind(&bean.image_data_url)
        .bind(&bean.purchase_url)
        .bind(&bean.region)
        .bind(&bean.farm)
        .bind(&bean.washing_station)
        .bind(&bean.producer)
        .bind(&bean.altitude)
        .bind(&bean.country)
        .bind(&bean.variety)
        .bind(&bean.process)
        .bind(&bean.crop_lot_id)
        .bind(&bean.crop_year)
        .bind(&bean.harvest_date)
        .bind(&bean.roaster_type)
        .bind(&bean.roast_lot_id)
        .bind(&bean.roast_duration)
        .bind(&bean.roast_color)
        .bind(&bean.moisture)
        .bind(&bean.bulk_density)
        .bind(&bean.true_density)
        .bind(&bean.avg_bean_diameter)
        .bind(&bean.screen_size)
        .bind(&bean.size_grade)
        .bind(bean.created_at.to_rfc3339())
        .bind(bean.updated_at.to_rfc3339())
        .bind(i64::from(bean.is_deleted))
        .bind(archive_number_to_db(bean.archive_number)?)
        .execute(&mut **tx)
        .await?;
    }
    advance_bean_archive_sequence(tx).await?;

    // Upsert recipes before cupping_notes so FK constraints always hold.
    for recipe in &snapshot.recipes {
        let pours_json = serde_json::to_string(&recipe.pours)?;
        let grind_json = serde_json::to_string(&recipe.grind)?;
        let additives_json = serde_json::to_string(&recipe.additives)?;
        sqlx::query(
            "INSERT INTO recipes \
             (id, name, grinder, dripper, filter, brew_style, ice_g, is_switch_dripper, grind_json, \
              water_temp_min_c, water_temp_max_c, ref_coffee_g, ref_yield_g, ref_yield_max_g, \
              total_time_min_sec, total_time_max_sec, pours_json, pour_interval_v2, \
              description, water_rec_kind, water_rec_value, memo, \
              created_at, updated_at, is_deleted, recipe_category, additives_json) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, 1, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26) \
             ON CONFLICT(id) DO UPDATE SET \
               name = excluded.name, \
               grinder = excluded.grinder, \
               dripper = excluded.dripper, \
               filter = excluded.filter, \
               brew_style = excluded.brew_style, \
               ice_g = excluded.ice_g, \
               is_switch_dripper = excluded.is_switch_dripper, \
               grind_json = excluded.grind_json, \
               water_temp_min_c = excluded.water_temp_min_c, \
               water_temp_max_c = excluded.water_temp_max_c, \
               ref_coffee_g = excluded.ref_coffee_g, \
               ref_yield_g = excluded.ref_yield_g, \
               ref_yield_max_g = excluded.ref_yield_max_g, \
               total_time_min_sec = excluded.total_time_min_sec, \
               total_time_max_sec = excluded.total_time_max_sec, \
               pours_json = excluded.pours_json, \
               pour_interval_v2 = 1, \
               description = excluded.description, \
               water_rec_kind = excluded.water_rec_kind, \
               water_rec_value = excluded.water_rec_value, \
               memo = excluded.memo, \
               created_at = excluded.created_at, \
               updated_at = excluded.updated_at, \
               is_deleted = excluded.is_deleted, \
               recipe_category = excluded.recipe_category, \
               additives_json = excluded.additives_json",
        )
        .bind(recipe.id.to_string())
        .bind(&recipe.name)
        .bind(recipe.grinder.as_deref().unwrap_or(""))
        .bind(&recipe.dripper)
        .bind(&recipe.filter)
        .bind(recipe.brew_style.as_str())
        .bind(recipe.ice_g)
        .bind(i64::from(recipe.is_switch_dripper))
        .bind(grind_json)
        .bind(recipe.water_temp_min_c)
        .bind(recipe.water_temp_max_c)
        .bind(recipe.ref_coffee_g)
        .bind(recipe.ref_yield_g)
        .bind(recipe.ref_yield_max_g)
        .bind(recipe.total_time_min_sec.map(i64::from))
        .bind(recipe.total_time_max_sec.map(i64::from))
        .bind(pours_json)
        .bind(&recipe.description)
        .bind(recipe.water_recommendation.as_ref().map(|w| w.kind.as_str()))
        .bind(recipe.water_recommendation.as_ref().map(|w| w.value.as_str()))
        .bind(&recipe.memo)
        .bind(recipe.created_at.to_rfc3339())
        .bind(recipe.updated_at.to_rfc3339())
        .bind(i64::from(recipe.is_deleted))
        .bind(recipe.recipe_category.as_str())
        .bind(additives_json)
        .execute(&mut **tx)
        .await?;
    }

    for note in &snapshot.cupping_notes {
        let scores_json = serde_json::to_string(&note.scores)?;
        sqlx::query(
            "INSERT INTO cupping_notes \
             (id, recipe_id, brewed_at, consumed_date, bean_id, bean_name, roastery, roast_date, roast_level, \
              actual_grinder, actual_filter, grinder_setting, actual_micron, water_temp_c, \
              total_time_sec, actual_coffee_g, actual_water_g, actual_yield_g, tds_percent, \
              extraction_yield_percent, scores_json, tasting_notes, next_adjustment, \
              created_at, updated_at, is_deleted) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26) \
             ON CONFLICT(id) DO UPDATE SET \
               recipe_id = excluded.recipe_id, \
               brewed_at = excluded.brewed_at, \
               consumed_date = excluded.consumed_date, \
               bean_id = excluded.bean_id, \
               bean_name = excluded.bean_name, \
               roastery = excluded.roastery, \
               roast_date = excluded.roast_date, \
               roast_level = excluded.roast_level, \
               actual_grinder = excluded.actual_grinder, \
               actual_filter = excluded.actual_filter, \
               grinder_setting = excluded.grinder_setting, \
               actual_micron = excluded.actual_micron, \
               water_temp_c = excluded.water_temp_c, \
               total_time_sec = excluded.total_time_sec, \
               actual_coffee_g = excluded.actual_coffee_g, \
               actual_water_g = excluded.actual_water_g, \
               actual_yield_g = excluded.actual_yield_g, \
               tds_percent = excluded.tds_percent, \
               extraction_yield_percent = excluded.extraction_yield_percent, \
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
        .bind(&note.consumed_date)
        .bind(note.bean_id.map(|id| id.to_string()))
        .bind(&note.bean_name)
        .bind(&note.roastery)
        .bind(&note.roast_date)
        .bind(note.roast_level.as_str())
        .bind(&note.actual_grinder)
        .bind(&note.actual_filter)
        .bind(&note.grinder_setting)
        .bind(note.actual_micron.map(i64::from))
        .bind(note.water_temp_c)
        .bind(note.total_time_sec.map(i64::from))
        .bind(note.actual_coffee_g)
        .bind(note.actual_water_g)
        .bind(note.actual_yield_g)
        .bind(note.tds_percent)
        .bind(note.extraction_yield_percent)
        .bind(scores_json)
        .bind(&note.tasting_notes)
        .bind(&note.cupping_memo)
        .bind(note.created_at.to_rfc3339())
        .bind(note.updated_at.to_rfc3339())
        .bind(i64::from(note.is_deleted))
        .execute(&mut **tx)
        .await?;
    }

    Ok(())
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
