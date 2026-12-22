use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::CoreError;
use crate::recipe::{
    Recipe, format_ratio, normalize_optional, validate_non_empty, validate_positive,
};

/// Roast level classification for coffee beans.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoastLevel {
    Light,
    MediumLight,
    Medium,
    MediumDark,
    Dark,
}

impl RoastLevel {
    /// Returns all roast levels from lightest to darkest.
    pub const fn all() -> [Self; 5] {
        [
            Self::Light,
            Self::MediumLight,
            Self::Medium,
            Self::MediumDark,
            Self::Dark,
        ]
    }

    /// Stable machine-readable snake_case identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::MediumLight => "medium_light",
            Self::Medium => "medium",
            Self::MediumDark => "medium_dark",
            Self::Dark => "dark",
        }
    }

    /// Korean display label.
    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Light => "약배전 (Light)",
            Self::MediumLight => "중약배전 (Medium Light)",
            Self::Medium => "중배전 (Medium)",
            Self::MediumDark => "중강배전 (Medium Dark)",
            Self::Dark => "강배전 (Dark)",
        }
    }
}

impl fmt::Display for RoastLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for RoastLevel {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => Ok(Self::Light),
            "medium_light" | "mediumlight" => Ok(Self::MediumLight),
            "medium" => Ok(Self::Medium),
            "medium_dark" | "mediumdark" => Ok(Self::MediumDark),
            "dark" => Ok(Self::Dark),
            other => Err(CoreError::InvalidRoastLevel {
                value: other.to_string(),
            }),
        }
    }
}

/// Seven-axis cupping evaluation scores (`1.0..=5.0`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CuppingScores {
    pub aroma: f64,
    pub acidity: f64,
    pub sweetness: f64,
    pub bitterness: f64,
    pub body: f64,
    pub balance: f64,
    pub overall: f64,
}

impl Default for CuppingScores {
    fn default() -> Self {
        Self {
            aroma: 3.0,
            acidity: 3.0,
            sweetness: 3.0,
            bitterness: 3.0,
            body: 3.0,
            balance: 3.0,
            overall: 3.0,
        }
    }
}

impl CuppingScores {
    /// Validates that every score axis is finite and within `1.0..=5.0`.
    pub fn validate(&self) -> Result<(), CoreError> {
        for (field, value) in [
            ("aroma", self.aroma),
            ("acidity", self.acidity),
            ("sweetness", self.sweetness),
            ("bitterness", self.bitterness),
            ("body", self.body),
            ("balance", self.balance),
            ("overall", self.overall),
        ] {
            if !value.is_finite() || !(1.0..=5.0).contains(&value) {
                return Err(CoreError::InvalidScore { field, value });
            }
        }
        Ok(())
    }

    /// Sum of all seven cupping axes (`7.0..=35.0`).
    pub fn total(&self) -> f64 {
        self.aroma
            + self.acidity
            + self.sweetness
            + self.bitterness
            + self.body
            + self.balance
            + self.overall
    }

    /// Arithmetic mean of all seven cupping axes (`1.0..=5.0`).
    pub fn average(&self) -> f64 {
        self.total() / 7.0
    }

    /// Ordered Korean labels and score values for radar chart rendering.
    pub fn as_labeled_axes(&self) -> [(&'static str, f64); 7] {
        [
            ("향", self.aroma),
            ("산미", self.acidity),
            ("단맛", self.sweetness),
            ("쓴맛", self.bitterness),
            ("바디", self.body),
            ("밸런스", self.balance),
            ("종합", self.overall),
        ]
    }
}

/// Derived comparison metrics between a [`CuppingNote`] and its base [`Recipe`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrewMetrics {
    pub ref_total_water_g: f64,
    pub ref_ratio: Option<f64>,
    pub actual_ratio: Option<f64>,
    pub coffee_diff_g: f64,
    pub water_diff_g: f64,
    pub score_average: f64,
    pub score_total: f64,
}

/// Cupping note recording variable brew parameters and tasting evaluation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CuppingNote {
    pub id: Uuid,
    pub recipe_id: Uuid,
    pub brewed_at: DateTime<Utc>,
    pub bean_name: String,
    pub roastery: Option<String>,
    pub roast_level: RoastLevel,
    pub grinder_setting: String,
    pub water_temp_c: f64,
    pub total_time_sec: Option<u32>,
    pub actual_coffee_g: f64,
    pub actual_water_g: f64,
    pub scores: CuppingScores,
    pub tasting_notes: Option<String>,
    pub next_adjustment: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub is_deleted: bool,
}

/// Payload for creating a new [`CuppingNote`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateCuppingNoteRequest {
    pub recipe_id: Uuid,
    pub brewed_at: Option<DateTime<Utc>>,
    pub bean_name: String,
    pub roastery: Option<String>,
    pub roast_level: RoastLevel,
    pub grinder_setting: String,
    pub water_temp_c: f64,
    pub total_time_sec: Option<u32>,
    pub actual_coffee_g: f64,
    pub actual_water_g: f64,
    pub scores: CuppingScores,
    pub tasting_notes: Option<String>,
    pub next_adjustment: Option<String>,
}

/// Payload for updating an existing [`CuppingNote`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateCuppingNoteRequest {
    pub recipe_id: Uuid,
    pub brewed_at: DateTime<Utc>,
    pub bean_name: String,
    pub roastery: Option<String>,
    pub roast_level: RoastLevel,
    pub grinder_setting: String,
    pub water_temp_c: f64,
    pub total_time_sec: Option<u32>,
    pub actual_coffee_g: f64,
    pub actual_water_g: f64,
    pub scores: CuppingScores,
    pub tasting_notes: Option<String>,
    pub next_adjustment: Option<String>,
}

/// Optional filters when querying cupping notes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteFilter {
    pub recipe_id: Option<Uuid>,
    pub roast_level: Option<RoastLevel>,
    pub q: Option<String>,
}

impl CuppingNote {
    /// Builds a validated new cupping note with generated UUID and UTC timestamps.
    pub fn from_create_request(
        req: CreateCuppingNoteRequest,
        now: DateTime<Utc>,
    ) -> Result<Self, CoreError> {
        let note = Self {
            id: Uuid::new_v4(),
            recipe_id: req.recipe_id,
            brewed_at: req.brewed_at.unwrap_or(now),
            bean_name: req.bean_name.trim().to_string(),
            roastery: normalize_optional(req.roastery),
            roast_level: req.roast_level,
            grinder_setting: req.grinder_setting.trim().to_string(),
            water_temp_c: req.water_temp_c,
            total_time_sec: req.total_time_sec,
            actual_coffee_g: req.actual_coffee_g,
            actual_water_g: req.actual_water_g,
            scores: req.scores,
            tasting_notes: normalize_optional(req.tasting_notes),
            next_adjustment: normalize_optional(req.next_adjustment),
            created_at: now,
            updated_at: now,
            is_deleted: false,
        };
        note.validate()?;
        Ok(note)
    }

    /// Applies an update payload and validates the resulting cupping note.
    pub fn apply_update(
        &mut self,
        req: UpdateCuppingNoteRequest,
        now: DateTime<Utc>,
    ) -> Result<(), CoreError> {
        let mut candidate = self.clone();
        candidate.recipe_id = req.recipe_id;
        candidate.brewed_at = req.brewed_at;
        candidate.bean_name = req.bean_name.trim().to_string();
        candidate.roastery = normalize_optional(req.roastery);
        candidate.roast_level = req.roast_level;
        candidate.grinder_setting = req.grinder_setting.trim().to_string();
        candidate.water_temp_c = req.water_temp_c;
        candidate.total_time_sec = req.total_time_sec;
        candidate.actual_coffee_g = req.actual_coffee_g;
        candidate.actual_water_g = req.actual_water_g;
        candidate.scores = req.scores;
        candidate.tasting_notes = normalize_optional(req.tasting_notes);
        candidate.next_adjustment = normalize_optional(req.next_adjustment);
        candidate.updated_at = now;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    /// Validates all domain invariants for this cupping note.
    pub fn validate(&self) -> Result<(), CoreError> {
        validate_non_empty("bean_name", &self.bean_name)?;
        validate_non_empty("grinder_setting", &self.grinder_setting)?;
        if !self.water_temp_c.is_finite() || !(0.0..=100.0).contains(&self.water_temp_c) {
            return Err(CoreError::InvalidWaterTemperature {
                value: self.water_temp_c,
            });
        }
        validate_positive("actual_coffee_g", self.actual_coffee_g)?;
        validate_positive("actual_water_g", self.actual_water_g)?;
        self.scores.validate()?;
        Ok(())
    }

    /// Difference between actual and reference coffee weight (`actual - ref`, g).
    pub fn coffee_diff_g(&self, recipe: &Recipe) -> f64 {
        self.actual_coffee_g - recipe.ref_coffee_g
    }

    /// Difference between actual and reference total water weight (`actual - ref`, g).
    pub fn water_diff_g(&self, recipe: &Recipe) -> f64 {
        self.actual_water_g - recipe.ref_total_water_g()
    }

    /// Actual water-to-coffee brew ratio (`actual_water_g / actual_coffee_g`).
    pub fn actual_ratio(&self) -> Option<f64> {
        if self.actual_coffee_g > 0.0 && self.actual_coffee_g.is_finite() {
            Some(self.actual_water_g / self.actual_coffee_g)
        } else {
            None
        }
    }

    /// Human-readable actual brew ratio, e.g. `"1 : 15.2"`.
    pub fn actual_ratio_formatted(&self) -> String {
        format_ratio(self.actual_ratio())
    }

    /// Computes all derived brew metrics relative to the given base recipe.
    pub fn metrics(&self, recipe: &Recipe) -> BrewMetrics {
        BrewMetrics {
            ref_total_water_g: recipe.ref_total_water_g(),
            ref_ratio: recipe.ref_ratio(),
            actual_ratio: self.actual_ratio(),
            coffee_diff_g: self.coffee_diff_g(recipe),
            water_diff_g: self.water_diff_g(recipe),
            score_average: self.scores.average(),
            score_total: self.scores.total(),
        }
    }

    /// Marks the cupping note as soft-deleted using the provided UTC timestamp.
    pub fn soft_delete(&mut self, now: DateTime<Utc>) {
        self.is_deleted = true;
        self.updated_at = now;
    }
}

/// Formats a signed weight delta with an explicit `+` sign when positive.
pub fn format_signed_diff_g(diff: f64) -> String {
    if diff.abs() < 1e-6 {
        "0.0g".to_string()
    } else if diff > 0.0 {
        format!("+{diff:.1}g")
    } else {
        format!("{diff:.1}g")
    }
}

/// Formats duration in seconds as `MM:SS`.
pub fn format_duration_mmss(total_sec: u32) -> String {
    let mins = total_sec / 60;
    let secs = total_sec % 60;
    format!("{mins:02}:{secs:02}")
}
