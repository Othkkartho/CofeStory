use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bean::Bean;
use crate::cupping_note::CuppingNote;
use crate::equipment::EquipmentItem;
use crate::error::CoreError;
use crate::recipe::Recipe;
use crate::roastery::Roastery;

/// When cloud synchronization should run automatically.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncTriggerMode {
    #[default]
    Manual,
    OnSave,
    OnExit,
}

impl SyncTriggerMode {
    pub const fn all() -> [Self; 3] {
        [Self::Manual, Self::OnSave, Self::OnExit]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::OnSave => "on_save",
            Self::OnExit => "on_exit",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Manual => "수동 동기화",
            Self::OnSave => "데이터 저장 시 자동 동기화",
            Self::OnExit => "앱 종료 시 자동 동기화",
        }
    }
}

impl fmt::Display for SyncTriggerMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for SyncTriggerMode {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "manual" => Ok(Self::Manual),
            "on_save" | "onsave" => Ok(Self::OnSave),
            "on_exit" | "onexit" => Ok(Self::OnExit),
            other => Err(CoreError::InvalidSyncTriggerMode {
                value: other.to_string(),
            }),
        }
    }
}

/// Tracks daily quota-exceeded pause state (HTTP 403 quota / 429 rate limit)
/// and explicit same-day user override consent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncQuotaState {
    #[serde(default)]
    pub paused_date: Option<String>,
    #[serde(default)]
    pub last_error_status: Option<u16>,
    #[serde(default)]
    pub last_error_message: Option<String>,
    #[serde(default)]
    pub override_approved_date: Option<String>,
}

impl SyncQuotaState {
    /// Returns `true` if sync is paused for `today` and the user has not explicitly
    /// acknowledged the cost warning to override it today.
    pub fn is_blocked_for_date(&self, today: &str) -> bool {
        self.paused_date.as_deref() == Some(today)
            && self.override_approved_date.as_deref() != Some(today)
    }

    /// Returns `true` if the user explicitly approved bypassing the quota pause for `today`.
    pub fn is_override_active_for_date(&self, today: &str) -> bool {
        self.override_approved_date.as_deref() == Some(today)
    }

    /// Records a quota/rate-limit error (403 quota or 429) for `today`.
    /// Preserves `override_approved_date` if already approved for `today`.
    pub fn record_quota_exceeded(&mut self, today: &str, status: u16, message: impl Into<String>) {
        self.paused_date = Some(today.to_string());
        self.last_error_status = Some(status);
        self.last_error_message = Some(message.into());
    }

    /// Explicitly approves re-enabling sync for `today` after acknowledging cost warning.
    pub fn approve_override_for_date(&mut self, today: &str) {
        self.override_approved_date = Some(today.to_string());
    }

    /// Clears date-scoped pause/override fields belonging to earlier calendar days.
    pub fn clear_stale_dates(&mut self, today: &str) {
        if self.paused_date.as_deref().is_some_and(|d| d != today) {
            self.paused_date = None;
            self.last_error_status = None;
            self.last_error_message = None;
        }
        if self
            .override_approved_date
            .as_deref()
            .is_some_and(|d| d != today)
        {
            self.override_approved_date = None;
        }
    }
}

/// Non-secret persisted cloud sync settings stored locally in SQLite.
/// Secrets (API keys, tokens, passwords) are NEVER stored in this struct or SQLite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncSettings {
    #[serde(default)]
    pub trigger_mode: SyncTriggerMode,
    #[serde(default)]
    pub active_provider: Option<String>,
    #[serde(default)]
    pub backend_config_json: Option<String>,
    #[serde(default)]
    pub quota: SyncQuotaState,
    #[serde(default)]
    pub last_synced_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub last_sync_error: Option<String>,
    pub updated_at: DateTime<Utc>,
}

impl SyncSettings {
    pub fn default_at(now: DateTime<Utc>) -> Self {
        Self {
            trigger_mode: SyncTriggerMode::Manual,
            active_provider: None,
            backend_config_json: None,
            quota: SyncQuotaState::default(),
            last_synced_at: None,
            last_sync_error: None,
            updated_at: now,
        }
    }
}

/// Presence flags for write-only sync secrets; the secret values are never returned to the UI.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncSecretStatus {
    pub secret_storage_backend: String,
    pub has_google_drive_key: bool,
    pub has_one_drive_key: bool,
    pub has_dropbox_key: bool,
    pub has_webdav_password: bool,
}

/// Suggested `CofeStory` folders inside locally installed cloud sync clients.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedCloudFolders {
    pub google_drive: Vec<String>,
    pub one_drive: Vec<String>,
    pub dropbox: Vec<String>,
}

/// Combined sync settings and secret presence flags returned to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncOverviewDto {
    pub settings: SyncSettings,
    pub secrets: SyncSecretStatus,
    pub today_date: String,
    pub quota_blocked_today: bool,
    pub quota_override_active_today: bool,
}

/// Request to update sync trigger mode and/or active provider settings.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateSyncSettingsRequest {
    #[serde(default)]
    pub trigger_mode: Option<SyncTriggerMode>,
    #[serde(default)]
    pub active_provider: Option<Option<String>>,
    #[serde(default)]
    pub backend_config: Option<Option<CloudBackendConfig>>,
}

/// Explicit user acknowledgment to bypass today's 403/429 quota pause.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct QuotaOverrideRequest {
    pub acknowledged_cost_warning: bool,
}

/// How a portable database JSON backup should be imported into local storage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DbImportMode {
    #[default]
    Merge,
    Replace,
}

impl DbImportMode {
    pub const fn all() -> [Self; 2] {
        [Self::Merge, Self::Replace]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Replace => "replace",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Merge => "병합 (LWW, 권장)",
            Self::Replace => "전체 덮어쓰기 (복원)",
        }
    }
}

impl fmt::Display for DbImportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for DbImportMode {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "merge" => Ok(Self::Merge),
            "replace" => Ok(Self::Replace),
            other => Err(CoreError::InvalidImportMode {
                value: other.to_string(),
            }),
        }
    }
}

/// Active entity counts (plus total tombstone count) for a [`SyncSnapshot`] or live database.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbSnapshotCounts {
    pub recipes: usize,
    pub cupping_notes: usize,
    pub equipment: usize,
    pub beans: usize,
    pub roasteries: usize,
    #[serde(default)]
    pub tombstones: usize,
}

/// Request payload for importing a portable database JSON backup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DbImportRequest {
    #[serde(default)]
    pub mode: DbImportMode,
    pub snapshot: SyncSnapshot,
}

/// Result DTO returned after importing a portable database JSON backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbImportResultDto {
    pub mode: DbImportMode,
    pub imported_at: DateTime<Utc>,
    pub counts: DbSnapshotCounts,
    #[serde(default)]
    pub merge_report: Option<SyncMergeReport>,
}

/// Serializable full snapshot of all synced entities (including tombstones).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncSnapshot {
    pub schema_version: u32,
    pub exported_at: DateTime<Utc>,
    pub recipes: Vec<Recipe>,
    pub cupping_notes: Vec<CuppingNote>,
    #[serde(default)]
    pub equipment: Vec<EquipmentItem>,
    #[serde(default)]
    pub beans: Vec<Bean>,
    #[serde(default)]
    pub roasteries: Vec<Roastery>,
}

impl SyncSnapshot {
    pub const CURRENT_SCHEMA_VERSION: u32 = 3;

    /// Creates an empty snapshot stamped at `now`.
    pub fn empty(now: DateTime<Utc>) -> Self {
        Self {
            schema_version: Self::CURRENT_SCHEMA_VERSION,
            exported_at: now,
            recipes: Vec::new(),
            cupping_notes: Vec::new(),
            equipment: Vec::new(),
            beans: Vec::new(),
            roasteries: Vec::new(),
        }
    }

    /// Counts active (`is_deleted == false`) records per entity and total tombstones.
    pub fn counts(&self) -> DbSnapshotCounts {
        let recipes = self.recipes.iter().filter(|r| !r.is_deleted).count();
        let cupping_notes = self.cupping_notes.iter().filter(|n| !n.is_deleted).count();
        let equipment = self.equipment.iter().filter(|e| !e.is_deleted).count();
        let beans = self.beans.iter().filter(|b| !b.is_deleted).count();
        let roasteries = self.roasteries.iter().filter(|r| !r.is_deleted).count();
        let total_all = self.recipes.len()
            + self.cupping_notes.len()
            + self.equipment.len()
            + self.beans.len()
            + self.roasteries.len();
        let total_active = recipes + cupping_notes + equipment + beans + roasteries;
        DbSnapshotCounts {
            recipes,
            cupping_notes,
            equipment,
            beans,
            roasteries,
            tombstones: total_all.saturating_sub(total_active),
        }
    }

    /// Validates snapshot schema version bounds and all non-deleted entity invariants.
    pub fn validate_schema_and_entities(&self) -> Result<(), CoreError> {
        if self.schema_version == 0 || self.schema_version > Self::CURRENT_SCHEMA_VERSION {
            return Err(CoreError::UnsupportedSnapshotSchema {
                version: self.schema_version,
                max_supported: Self::CURRENT_SCHEMA_VERSION,
            });
        }
        for roastery in self.roasteries.iter().filter(|r| !r.is_deleted) {
            roastery.validate()?;
        }
        for item in self.equipment.iter().filter(|e| !e.is_deleted) {
            item.validate()?;
        }
        for bean in self.beans.iter().filter(|b| !b.is_deleted) {
            bean.validate()?;
        }
        for recipe in self.recipes.iter().filter(|r| !r.is_deleted) {
            recipe.validate()?;
        }
        for note in self.cupping_notes.iter().filter(|n| !n.is_deleted) {
            note.validate()?;
        }
        Ok(())
    }

    /// Ensures every cupping note's `recipe_id` exists in `self.recipes` (including tombstones).
    pub fn validate_referential_integrity(&self) -> Result<(), CoreError> {
        let recipe_ids: HashSet<Uuid> = self.recipes.iter().map(|r| r.id).collect();
        for note in &self.cupping_notes {
            if !recipe_ids.contains(&note.recipe_id) {
                return Err(CoreError::OrphanCuppingNote {
                    note_id: note.id,
                    recipe_id: note.recipe_id,
                });
            }
        }
        Ok(())
    }
}

/// Summary statistics returned by [`merge_lww`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncMergeReport {
    pub recipes_total: usize,
    pub recipes_updated_from_remote: usize,
    pub recipes_updated_from_local: usize,
    pub notes_total: usize,
    pub notes_updated_from_remote: usize,
    pub notes_updated_from_local: usize,
    #[serde(default)]
    pub equipment_total: usize,
    #[serde(default)]
    pub equipment_updated_from_remote: usize,
    #[serde(default)]
    pub equipment_updated_from_local: usize,
    #[serde(default)]
    pub beans_total: usize,
    #[serde(default)]
    pub beans_updated_from_remote: usize,
    #[serde(default)]
    pub beans_updated_from_local: usize,
    #[serde(default)]
    pub roasteries_total: usize,
    #[serde(default)]
    pub roasteries_updated_from_remote: usize,
    #[serde(default)]
    pub roasteries_updated_from_local: usize,
}

/// How a consumer cloud drive (Google Drive, OneDrive, Dropbox) is accessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudConnectionMode {
    /// Local folder kept in sync by the provider's desktop client.
    SyncedFolder,
    /// Direct provider API access with a user-supplied API key / access token.
    ApiKey,
}

impl CloudConnectionMode {
    pub const fn all() -> [Self; 2] {
        [Self::SyncedFolder, Self::ApiKey]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SyncedFolder => "synced_folder",
            Self::ApiKey => "api_key",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::SyncedFolder => "동기화 폴더 지정",
            Self::ApiKey => "API 키 연결",
        }
    }
}

/// Configs saved before `mode` existed always used a provider access token.
fn default_legacy_cloud_mode() -> CloudConnectionMode {
    CloudConnectionMode::ApiKey
}

/// Supported cloud/remote synchronization backends backed by Apache OpenDAL.
///
/// For Google Drive, OneDrive, and Dropbox, `root` is a local folder path in
/// [`CloudConnectionMode::SyncedFolder`] and a remote root path in
/// [`CloudConnectionMode::ApiKey`]. `api_key` is write-only and used only by the latter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "provider", rename_all = "snake_case")]
pub enum CloudBackendConfig {
    LocalFs {
        root: String,
    },
    WebDav {
        endpoint: String,
        root: String,
        username: Option<String>,
        password: Option<String>,
    },
    GoogleDrive {
        #[serde(default = "default_legacy_cloud_mode")]
        mode: CloudConnectionMode,
        #[serde(default)]
        root: String,
        #[serde(default, alias = "access_token")]
        api_key: String,
    },
    OneDrive {
        #[serde(default = "default_legacy_cloud_mode")]
        mode: CloudConnectionMode,
        #[serde(default)]
        root: String,
        #[serde(default, alias = "access_token")]
        api_key: String,
    },
    Dropbox {
        #[serde(default = "default_legacy_cloud_mode")]
        mode: CloudConnectionMode,
        #[serde(default)]
        root: String,
        #[serde(default, alias = "access_token")]
        api_key: String,
    },
}

/// Result DTO returned after a bidirectional sync completes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncResultDto {
    pub synced_at: DateTime<Utc>,
    pub remote_path: String,
    pub report: SyncMergeReport,
}

/// Health status response shared by server and Tauri backends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthStatus {
    pub status: String,
    pub service: String,
    pub version: String,
    pub mode: String,
}

/// Deterministically merges two [`SyncSnapshot`] instances using Last-Write-Wins (LWW).
///
/// Tombstones (`is_deleted = true`) are preserved. If `local` and `remote` share
/// the exact same `updated_at` timestamp, a tombstone wins so deletions are not lost.
pub fn merge_lww(local: &SyncSnapshot, remote: &SyncSnapshot) -> (SyncSnapshot, SyncMergeReport) {
    let mut report = SyncMergeReport::default();

    let (recipes, r_remote, r_local) = merge_records(
        &local.recipes,
        &remote.recipes,
        |r| r.id,
        |r| r.updated_at,
        |r| r.is_deleted,
    );
    report.recipes_total = recipes.len();
    report.recipes_updated_from_remote = r_remote;
    report.recipes_updated_from_local = r_local;

    let (cupping_notes, n_remote, n_local) = merge_records(
        &local.cupping_notes,
        &remote.cupping_notes,
        |n| n.id,
        |n| n.updated_at,
        |n| n.is_deleted,
    );
    report.notes_total = cupping_notes.len();
    report.notes_updated_from_remote = n_remote;
    report.notes_updated_from_local = n_local;

    let (equipment, e_remote, e_local) = merge_records(
        &local.equipment,
        &remote.equipment,
        |e| e.id,
        |e| e.updated_at,
        |e| e.is_deleted,
    );
    report.equipment_total = equipment.len();
    report.equipment_updated_from_remote = e_remote;
    report.equipment_updated_from_local = e_local;

    let (beans, b_remote, b_local) = merge_records(
        &local.beans,
        &remote.beans,
        |b| b.id,
        |b| b.updated_at,
        |b| b.is_deleted,
    );
    report.beans_total = beans.len();
    report.beans_updated_from_remote = b_remote;
    report.beans_updated_from_local = b_local;

    let (roasteries, rs_remote, rs_local) = merge_records(
        &local.roasteries,
        &remote.roasteries,
        |r| r.id,
        |r| r.updated_at,
        |r| r.is_deleted,
    );
    report.roasteries_total = roasteries.len();
    report.roasteries_updated_from_remote = rs_remote;
    report.roasteries_updated_from_local = rs_local;

    let exported_at = local.exported_at.max(remote.exported_at);
    let merged = SyncSnapshot {
        schema_version: SyncSnapshot::CURRENT_SCHEMA_VERSION,
        exported_at,
        recipes,
        cupping_notes,
        equipment,
        beans,
        roasteries,
    };

    (merged, report)
}

fn merge_records<T: Clone>(
    local: &[T],
    remote: &[T],
    id_fn: impl Fn(&T) -> Uuid,
    updated_fn: impl Fn(&T) -> DateTime<Utc>,
    deleted_fn: impl Fn(&T) -> bool,
) -> (Vec<T>, usize, usize) {
    let mut map: BTreeMap<Uuid, (T, RecordOrigin)> = BTreeMap::new();

    for item in local {
        map.insert(id_fn(item), (item.clone(), RecordOrigin::Local));
    }

    let mut from_remote = 0usize;
    let mut from_local = 0usize;

    for rem in remote {
        let id = id_fn(rem);
        match map.get(&id) {
            None => {
                map.insert(id, (rem.clone(), RecordOrigin::Remote));
                from_remote += 1;
            }
            Some((loc, _)) => {
                let loc_ts = updated_fn(loc);
                let rem_ts = updated_fn(rem);
                let remote_wins = match rem_ts.cmp(&loc_ts) {
                    std::cmp::Ordering::Greater => true,
                    std::cmp::Ordering::Less => false,
                    std::cmp::Ordering::Equal => deleted_fn(rem) && !deleted_fn(loc),
                };

                if remote_wins {
                    map.insert(id, (rem.clone(), RecordOrigin::Remote));
                    from_remote += 1;
                } else if loc_ts > rem_ts || (deleted_fn(loc) && !deleted_fn(rem)) {
                    from_local += 1;
                }
            }
        }
    }

    let remote_ids: std::collections::BTreeSet<Uuid> = remote.iter().map(&id_fn).collect();
    for item in local {
        if !remote_ids.contains(&id_fn(item)) {
            from_local += 1;
        }
    }

    let merged = map.into_values().map(|(val, _)| val).collect();
    (merged, from_remote, from_local)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecordOrigin {
    Local,
    Remote,
}
