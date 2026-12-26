use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bean::Bean;
use crate::cupping_note::CuppingNote;
use crate::equipment::EquipmentItem;
use crate::recipe::Recipe;
use crate::roastery::Roastery;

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

/// Supported cloud/remote synchronization backends backed by Apache OpenDAL.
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
        root: String,
        access_token: String,
    },
    OneDrive {
        root: String,
        access_token: String,
    },
    Dropbox {
        root: String,
        access_token: String,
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
