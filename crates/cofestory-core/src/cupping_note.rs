use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bean::validate_iso_date;
use crate::error::CoreError;
use crate::recipe::{
    Recipe, format_ratio, normalize_optional, validate_non_empty, validate_positive,
    validate_water_temp,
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

/// Sort order for listing coffee notes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteSortBy {
    #[default]
    ConsumedDateDesc,
    ConsumedDateAsc,
    CreatedAtDesc,
    CreatedAtAsc,
    OverallScoreDesc,
    OverallScoreAsc,
    BeanNameAsc,
}

impl NoteSortBy {
    pub const fn all() -> [Self; 7] {
        [
            Self::ConsumedDateDesc,
            Self::ConsumedDateAsc,
            Self::CreatedAtDesc,
            Self::CreatedAtAsc,
            Self::OverallScoreDesc,
            Self::OverallScoreAsc,
            Self::BeanNameAsc,
        ]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ConsumedDateDesc => "consumed_date_desc",
            Self::ConsumedDateAsc => "consumed_date_asc",
            Self::CreatedAtDesc => "created_at_desc",
            Self::CreatedAtAsc => "created_at_asc",
            Self::OverallScoreDesc => "overall_score_desc",
            Self::OverallScoreAsc => "overall_score_asc",
            Self::BeanNameAsc => "bean_name_asc",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::ConsumedDateDesc => "커피 섭취 일자 최신순",
            Self::ConsumedDateAsc => "커피 섭취 일자 오래된순",
            Self::CreatedAtDesc => "등록 일자 최신순",
            Self::CreatedAtAsc => "등록 일자 오래된순",
            Self::OverallScoreDesc => "종합 점수 높은순",
            Self::OverallScoreAsc => "종합 점수 낮은순",
            Self::BeanNameAsc => "제품 이름순",
        }
    }
}

impl fmt::Display for NoteSortBy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for NoteSortBy {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "consumed_date_desc" => Ok(Self::ConsumedDateDesc),
            "consumed_date_asc" => Ok(Self::ConsumedDateAsc),
            "created_at_desc" => Ok(Self::CreatedAtDesc),
            "created_at_asc" => Ok(Self::CreatedAtAsc),
            "overall_score_desc" => Ok(Self::OverallScoreDesc),
            "overall_score_asc" => Ok(Self::OverallScoreAsc),
            "bean_name_asc" => Ok(Self::BeanNameAsc),
            other => Err(CoreError::InvalidNoteSort {
                value: other.to_string(),
            }),
        }
    }
}

const fn default_taste_score() -> f64 {
    3.0
}

const fn default_coe_item_score() -> f64 {
    6.0
}

const fn default_overall_score() -> f64 {
    80.0
}

/// Evaluation scoring system used for a brewing note.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreSystem {
    #[default]
    Standard,
    Coe,
}

impl ScoreSystem {
    pub const fn all() -> [Self; 2] {
        [Self::Standard, Self::Coe]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Coe => "coe",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Standard => "기존 점수 체계",
            Self::Coe => "CoE 맛 평가 기준",
        }
    }
}

impl fmt::Display for ScoreSystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ScoreSystem {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "standard" => Ok(Self::Standard),
            "coe" => Ok(Self::Coe),
            other => Err(CoreError::InvalidScoreSystem {
                value: other.to_string(),
            }),
        }
    }
}

/// Cup of Excellence (CoE) 8-criterion sensory evaluation (`0.0..=8.0` each + 36 base points).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CoeScores {
    #[serde(default = "default_coe_item_score")]
    pub clean_cup: f64,
    #[serde(default = "default_coe_item_score")]
    pub sweetness: f64,
    #[serde(default = "default_coe_item_score")]
    pub acidity: f64,
    #[serde(default = "default_coe_item_score")]
    pub mouthfeel: f64,
    #[serde(default = "default_coe_item_score")]
    pub flavor: f64,
    #[serde(default = "default_coe_item_score")]
    pub aftertaste: f64,
    #[serde(default = "default_coe_item_score")]
    pub balance: f64,
    #[serde(default = "default_coe_item_score")]
    pub overall: f64,
}

impl Default for CoeScores {
    fn default() -> Self {
        Self {
            clean_cup: default_coe_item_score(),
            sweetness: default_coe_item_score(),
            acidity: default_coe_item_score(),
            mouthfeel: default_coe_item_score(),
            flavor: default_coe_item_score(),
            aftertaste: default_coe_item_score(),
            balance: default_coe_item_score(),
            overall: default_coe_item_score(),
        }
    }
}

impl CoeScores {
    /// Base points added to the sum of the 8 CoE attributes (8 × 8 + 36 = 100).
    pub const BASE_SCORE: f64 = 36.0;

    /// Ordered Korean labels and criteria descriptions matching CoE cupping guidance.
    pub const fn criteria_descriptions() -> [(&'static str, &'static str); 8] {
        [
            ("깨끗함", "잡미와 결점 없이 투명한 맛"),
            ("단맛", "잘 익은 과일에서 오는 단맛"),
            ("산미", "밝고 상큼한 정도와 질"),
            ("바디·질감", "입안에서 느끼는 무게와 촉감"),
            ("풍미", "맛과 향의 종합적인 인상"),
            ("후미", "삼킨 뒤 남는 풍미의 질과 길이"),
            ("밸런스", "각 요소의 어우러짐"),
            ("종합평가", "전반적인 커피의 평가"),
        ]
    }

    /// Validates all 8 criteria are finite and within `0.0..=8.0`.
    pub fn validate(&self) -> Result<(), CoreError> {
        for (field, value) in [
            ("clean_cup", self.clean_cup),
            ("sweetness", self.sweetness),
            ("acidity", self.acidity),
            ("mouthfeel", self.mouthfeel),
            ("flavor", self.flavor),
            ("aftertaste", self.aftertaste),
            ("balance", self.balance),
            ("overall", self.overall),
        ] {
            if !value.is_finite() || !(0.0..=8.0).contains(&value) {
                return Err(CoreError::InvalidCoeScore { field, value });
            }
        }
        Ok(())
    }

    /// Sum of the 8 CoE attribute scores (`0.0..=64.0`).
    pub fn sum(&self) -> f64 {
        self.clean_cup
            + self.sweetness
            + self.acidity
            + self.mouthfeel
            + self.flavor
            + self.aftertaste
            + self.balance
            + self.overall
    }

    /// Total CoE score (`36 + sum of 8 criteria`, `36.0..=100.0`).
    pub fn total_score(&self) -> f64 {
        ((Self::BASE_SCORE + self.sum()) * 100.0).round() / 100.0
    }

    /// Mean of the 8 CoE attribute scores (`0.0..=8.0`).
    pub fn average(&self) -> f64 {
        self.sum() / 8.0
    }

    /// Ordered Korean labels and score values for the 8-axis CoE radar chart.
    pub fn as_axes(&self) -> [(&'static str, f64); 8] {
        [
            ("깨끗함", self.clean_cup),
            ("단맛", self.sweetness),
            ("산미", self.acidity),
            ("바디·질감", self.mouthfeel),
            ("풍미", self.flavor),
            ("후미", self.aftertaste),
            ("밸런스", self.balance),
            ("종합평가", self.overall),
        ]
    }
}

/// Coffee evaluation scores supporting both Standard (5-axis `1.0..=5.0` + manual 100-pt score)
/// and CoE (8-axis `0.0..=8.0` + 36 base points).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CuppingScores {
    #[serde(default)]
    pub system: ScoreSystem,
    #[serde(default = "default_taste_score")]
    pub aroma: f64,
    #[serde(default = "default_taste_score")]
    pub acidity: f64,
    #[serde(default = "default_taste_score")]
    pub sweetness: f64,
    #[serde(default = "default_taste_score")]
    pub bitterness: f64,
    #[serde(default = "default_taste_score")]
    pub body: f64,
    #[serde(default = "default_overall_score")]
    pub overall_score: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coe: Option<CoeScores>,
}

impl Default for CuppingScores {
    fn default() -> Self {
        Self {
            system: ScoreSystem::Standard,
            aroma: default_taste_score(),
            acidity: default_taste_score(),
            sweetness: default_taste_score(),
            bitterness: default_taste_score(),
            body: default_taste_score(),
            overall_score: default_overall_score(),
            coe: None,
        }
    }
}

impl CuppingScores {
    /// Builds a CoE-based [`CuppingScores`] with auto-computed `overall_score = 36 + sum`.
    pub fn from_coe(coe: CoeScores) -> Self {
        Self {
            system: ScoreSystem::Coe,
            overall_score: coe.total_score(),
            coe: Some(coe),
            ..Self::default()
        }
    }

    /// Ensures internal consistency between `system`, `coe`, and `overall_score`.
    pub fn normalize(&mut self) {
        match self.system {
            ScoreSystem::Coe => {
                let coe = self.coe.get_or_insert_with(CoeScores::default);
                self.overall_score = coe.total_score();
            }
            ScoreSystem::Standard => {
                self.coe = None;
            }
        }
    }

    /// Validates active scoring system invariants.
    pub fn validate(&self) -> Result<(), CoreError> {
        match self.system {
            ScoreSystem::Standard => {
                for (field, value) in [
                    ("aroma", self.aroma),
                    ("acidity", self.acidity),
                    ("sweetness", self.sweetness),
                    ("bitterness", self.bitterness),
                    ("body", self.body),
                ] {
                    if !value.is_finite() || !(1.0..=5.0).contains(&value) {
                        return Err(CoreError::InvalidScore { field, value });
                    }
                }
                if !self.overall_score.is_finite() || !(0.0..=100.0).contains(&self.overall_score) {
                    return Err(CoreError::InvalidOverallScore {
                        value: self.overall_score,
                    });
                }
                Ok(())
            }
            ScoreSystem::Coe => {
                let coe = self.coe.ok_or(CoreError::InvalidCoeScore {
                    field: "coe",
                    value: 0.0,
                })?;
                coe.validate()?;
                let total = coe.total_score();
                if !total.is_finite() || !(36.0..=100.0).contains(&total) {
                    return Err(CoreError::InvalidOverallScore { value: total });
                }
                Ok(())
            }
        }
    }

    /// Mean of the active sensory axes (`1.0..=5.0` for Standard, `0.0..=8.0` for CoE).
    pub fn taste_average(&self) -> f64 {
        match self.system {
            ScoreSystem::Standard => {
                (self.aroma + self.acidity + self.sweetness + self.bitterness + self.body) / 5.0
            }
            ScoreSystem::Coe => self.coe.map(|c| c.average()).unwrap_or(0.0),
        }
    }

    /// Ordered Korean labels and score values for the 5-axis taste radar chart.
    pub fn as_taste_axes(&self) -> [(&'static str, f64); 5] {
        [
            ("아로마", self.aroma),
            ("산미", self.acidity),
            ("단맛", self.sweetness),
            ("쓴맛", self.bitterness),
            ("바디감", self.body),
        ]
    }
}

/// Derived comparison metrics between a [`CuppingNote`] and its base [`Recipe`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrewMetrics {
    pub ref_total_water_g: f64,
    pub ref_yield_g: Option<f64>,
    pub ref_ratio: Option<f64>,
    pub actual_ratio: Option<f64>,
    pub yield_ratio: Option<f64>,
    pub coffee_diff_g: f64,
    pub water_diff_g: f64,
    pub yield_diff_g: Option<f64>,
    pub tds_percent: Option<f64>,
    pub extraction_yield_percent: Option<f64>,
    pub taste_average: f64,
    pub overall_score: f64,
}

/// Coffee note recording variable brew parameters and tasting evaluation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CuppingNote {
    pub id: Uuid,
    pub recipe_id: Uuid,
    pub brewed_at: DateTime<Utc>,
    /// Calendar date when the coffee was consumed (`YYYY-MM-DD`). Defaults to registration date.
    #[serde(default)]
    pub consumed_date: Option<String>,
    #[serde(default)]
    pub bean_id: Option<Uuid>,
    pub bean_name: String,
    pub roastery: Option<String>,
    #[serde(default)]
    pub roast_date: Option<String>,
    pub roast_level: RoastLevel,
    #[serde(default)]
    pub actual_grinder: Option<String>,
    #[serde(default)]
    pub actual_filter: Option<String>,
    pub grinder_setting: String,
    #[serde(default)]
    pub actual_micron: Option<u32>,
    pub water_temp_c: f64,
    pub total_time_sec: Option<u32>,
    pub actual_coffee_g: f64,
    pub actual_water_g: f64,
    #[serde(default)]
    pub actual_yield_g: Option<f64>,
    #[serde(default)]
    pub tds_percent: Option<f64>,
    #[serde(default)]
    pub extraction_yield_percent: Option<f64>,
    pub scores: CuppingScores,
    pub tasting_notes: Option<String>,
    #[serde(default, alias = "next_adjustment")]
    pub cupping_memo: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub is_deleted: bool,
}

/// Payload for creating a new [`CuppingNote`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateCuppingNoteRequest {
    pub recipe_id: Uuid,
    pub brewed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub consumed_date: Option<String>,
    #[serde(default)]
    pub bean_id: Option<Uuid>,
    pub bean_name: String,
    pub roastery: Option<String>,
    #[serde(default)]
    pub roast_date: Option<String>,
    pub roast_level: RoastLevel,
    #[serde(default)]
    pub actual_grinder: Option<String>,
    #[serde(default)]
    pub actual_filter: Option<String>,
    pub grinder_setting: String,
    #[serde(default)]
    pub actual_micron: Option<u32>,
    pub water_temp_c: f64,
    pub total_time_sec: Option<u32>,
    pub actual_coffee_g: f64,
    pub actual_water_g: f64,
    #[serde(default)]
    pub actual_yield_g: Option<f64>,
    #[serde(default)]
    pub tds_percent: Option<f64>,
    pub scores: CuppingScores,
    pub tasting_notes: Option<String>,
    #[serde(default, alias = "next_adjustment")]
    pub cupping_memo: Option<String>,
}

/// Payload for updating an existing [`CuppingNote`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateCuppingNoteRequest {
    pub recipe_id: Uuid,
    pub brewed_at: DateTime<Utc>,
    #[serde(default)]
    pub consumed_date: Option<String>,
    #[serde(default)]
    pub bean_id: Option<Uuid>,
    pub bean_name: String,
    pub roastery: Option<String>,
    #[serde(default)]
    pub roast_date: Option<String>,
    pub roast_level: RoastLevel,
    #[serde(default)]
    pub actual_grinder: Option<String>,
    #[serde(default)]
    pub actual_filter: Option<String>,
    pub grinder_setting: String,
    #[serde(default)]
    pub actual_micron: Option<u32>,
    pub water_temp_c: f64,
    pub total_time_sec: Option<u32>,
    pub actual_coffee_g: f64,
    pub actual_water_g: f64,
    #[serde(default)]
    pub actual_yield_g: Option<f64>,
    #[serde(default)]
    pub tds_percent: Option<f64>,
    pub scores: CuppingScores,
    pub tasting_notes: Option<String>,
    #[serde(default, alias = "next_adjustment")]
    pub cupping_memo: Option<String>,
}

/// Optional filters and sort order when querying coffee notes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteFilter {
    #[serde(default)]
    pub recipe_id: Option<Uuid>,
    #[serde(default)]
    pub roast_level: Option<RoastLevel>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub bean_q: Option<String>,
    #[serde(default)]
    pub roastery_q: Option<String>,
    #[serde(default)]
    pub tasting_q: Option<String>,
    #[serde(default)]
    pub consumed_from: Option<String>,
    #[serde(default)]
    pub consumed_to: Option<String>,
    #[serde(default)]
    pub created_from: Option<String>,
    #[serde(default)]
    pub created_to: Option<String>,
    #[serde(default)]
    pub sort_by: NoteSortBy,
}

impl CuppingNote {
    /// Builds a validated new coffee note with generated UUID and UTC timestamps.
    pub fn from_create_request(
        req: CreateCuppingNoteRequest,
        now: DateTime<Utc>,
    ) -> Result<Self, CoreError> {
        let brewed_at = req.brewed_at.unwrap_or(now);
        let consumed_date = normalize_optional(req.consumed_date)
            .or_else(|| Some(brewed_at.format("%Y-%m-%d").to_string()));
        let mut scores = req.scores;
        scores.normalize();
        let extraction_yield_percent = req
            .actual_yield_g
            .zip(req.tds_percent)
            .and_then(|(y, tds)| calculate_extraction_yield(y, tds, req.actual_coffee_g));
        let note = Self {
            id: Uuid::new_v4(),
            recipe_id: req.recipe_id,
            brewed_at,
            consumed_date,
            bean_id: req.bean_id,
            bean_name: req.bean_name.trim().to_string(),
            roastery: normalize_optional(req.roastery),
            roast_date: normalize_optional(req.roast_date),
            roast_level: req.roast_level,
            actual_grinder: normalize_optional(req.actual_grinder),
            actual_filter: normalize_optional(req.actual_filter),
            grinder_setting: req.grinder_setting.trim().to_string(),
            actual_micron: req.actual_micron,
            water_temp_c: req.water_temp_c,
            total_time_sec: req.total_time_sec,
            actual_coffee_g: req.actual_coffee_g,
            actual_water_g: req.actual_water_g,
            actual_yield_g: req.actual_yield_g,
            tds_percent: req.tds_percent,
            extraction_yield_percent,
            scores,
            tasting_notes: normalize_optional(req.tasting_notes),
            cupping_memo: normalize_optional(req.cupping_memo),
            created_at: now,
            updated_at: now,
            is_deleted: false,
        };
        note.validate()?;
        Ok(note)
    }

    /// Applies an update payload and validates the resulting coffee note.
    pub fn apply_update(
        &mut self,
        req: UpdateCuppingNoteRequest,
        now: DateTime<Utc>,
    ) -> Result<(), CoreError> {
        let mut candidate = self.clone();
        candidate.recipe_id = req.recipe_id;
        candidate.brewed_at = req.brewed_at;
        candidate.consumed_date = normalize_optional(req.consumed_date)
            .or_else(|| Some(self.created_at.format("%Y-%m-%d").to_string()));
        candidate.bean_id = req.bean_id;
        candidate.bean_name = req.bean_name.trim().to_string();
        candidate.roastery = normalize_optional(req.roastery);
        candidate.roast_date = normalize_optional(req.roast_date);
        candidate.roast_level = req.roast_level;
        candidate.actual_grinder = normalize_optional(req.actual_grinder);
        candidate.actual_filter = normalize_optional(req.actual_filter);
        candidate.grinder_setting = req.grinder_setting.trim().to_string();
        candidate.actual_micron = req.actual_micron;
        candidate.water_temp_c = req.water_temp_c;
        candidate.total_time_sec = req.total_time_sec;
        candidate.actual_coffee_g = req.actual_coffee_g;
        candidate.actual_water_g = req.actual_water_g;
        candidate.actual_yield_g = req.actual_yield_g;
        candidate.tds_percent = req.tds_percent;
        candidate.extraction_yield_percent = req
            .actual_yield_g
            .zip(req.tds_percent)
            .and_then(|(y, tds)| calculate_extraction_yield(y, tds, req.actual_coffee_g));
        let mut scores = req.scores;
        scores.normalize();
        candidate.scores = scores;
        candidate.tasting_notes = normalize_optional(req.tasting_notes);
        candidate.cupping_memo = normalize_optional(req.cupping_memo);
        candidate.updated_at = now;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    /// Effective calendar date (`YYYY-MM-DD`) when this coffee was consumed.
    pub fn effective_consumed_date(&self) -> String {
        self.consumed_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| self.brewed_at.format("%Y-%m-%d").to_string())
    }

    /// Validates all domain invariants for this coffee note.
    pub fn validate(&self) -> Result<(), CoreError> {
        validate_non_empty("bean_name", &self.bean_name)?;
        validate_non_empty("grinder_setting", &self.grinder_setting)?;
        if let Some(ref date_str) = self.consumed_date {
            validate_iso_date("consumed_date", date_str)?;
        }
        if let Some(ref date_str) = self.roast_date {
            validate_iso_date("roast_date", date_str)?;
        }
        validate_water_temp(self.water_temp_c)?;
        validate_positive("actual_coffee_g", self.actual_coffee_g)?;
        validate_positive("actual_water_g", self.actual_water_g)?;
        if let Some(yield_g) = self.actual_yield_g {
            validate_positive("actual_yield_g", yield_g)?;
        }
        if let Some(tds) = self.tds_percent
            && (!tds.is_finite() || tds <= 0.0 || tds > 100.0)
        {
            return Err(CoreError::InvalidTdsPercent { value: tds });
        }
        if let Some(ey) = self.extraction_yield_percent {
            validate_positive("extraction_yield_percent", ey)?;
        }
        self.scores.validate()?;
        Ok(())
    }

    /// Returns stored extraction yield, falling back to live computation if TDS & yield exist.
    pub fn effective_extraction_yield(&self) -> Option<f64> {
        self.extraction_yield_percent.or_else(|| {
            self.actual_yield_g
                .zip(self.tds_percent)
                .and_then(|(y, tds)| calculate_extraction_yield(y, tds, self.actual_coffee_g))
        })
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

    /// Beverage yield-to-coffee ratio (`actual_yield_g / actual_coffee_g`).
    pub fn yield_ratio(&self) -> Option<f64> {
        let yield_g = self.actual_yield_g?;
        if self.actual_coffee_g > 0.0 && self.actual_coffee_g.is_finite() && yield_g > 0.0 {
            Some(yield_g / self.actual_coffee_g)
        } else {
            None
        }
    }

    /// Human-readable beverage yield ratio, e.g. `"1 : 13.4"`.
    pub fn yield_ratio_formatted(&self) -> Option<String> {
        self.yield_ratio().map(|r| format_ratio(Some(r)))
    }

    /// Difference between actual and reference beverage yield (`0.0` when inside `[min, max]`).
    pub fn yield_diff_g(&self, recipe: &Recipe) -> Option<f64> {
        recipe.ref_yield_diff_g(self.actual_yield_g?)
    }

    /// Computes all derived brew metrics relative to the given base recipe.
    pub fn metrics(&self, recipe: &Recipe) -> BrewMetrics {
        BrewMetrics {
            ref_total_water_g: recipe.ref_total_water_g(),
            ref_yield_g: recipe.ref_yield_g.or(recipe.ref_yield_max_g),
            ref_ratio: recipe.ref_ratio(),
            actual_ratio: self.actual_ratio(),
            yield_ratio: self.yield_ratio(),
            coffee_diff_g: self.coffee_diff_g(recipe),
            water_diff_g: self.water_diff_g(recipe),
            yield_diff_g: self.yield_diff_g(recipe),
            tds_percent: self.tds_percent,
            extraction_yield_percent: self.effective_extraction_yield(),
            taste_average: self.scores.taste_average(),
            overall_score: self.scores.overall_score,
        }
    }

    /// Marks the coffee note as soft-deleted using the provided UTC timestamp.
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

/// Calculates extraction yield (%) using `actual_yield_g * tds_percent / actual_coffee_g`,
/// rounded to 2 decimal places.
pub fn calculate_extraction_yield(
    actual_yield_g: f64,
    tds_percent: f64,
    actual_coffee_g: f64,
) -> Option<f64> {
    if !actual_yield_g.is_finite()
        || !tds_percent.is_finite()
        || !actual_coffee_g.is_finite()
        || actual_yield_g <= 0.0
        || tds_percent <= 0.0
        || tds_percent > 100.0
        || actual_coffee_g <= 0.0
    {
        return None;
    }
    let raw = actual_yield_g * tds_percent / actual_coffee_g;
    if !raw.is_finite() || raw <= 0.0 {
        return None;
    }
    Some((raw * 100.0).round() / 100.0)
}

/// Formats extraction yield (%) up to 2 decimal places, dropping a trailing zero
/// on the 2nd decimal place (e.g. `20.35%`, `20.3%`, `20.0%`).
pub fn format_extraction_yield(ey: f64) -> String {
    let formatted = format!("{ey:.2}");
    if let Some(stripped) = formatted.strip_suffix('0') {
        format!("{stripped}%")
    } else {
        format!("{formatted}%")
    }
}
