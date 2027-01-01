use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::cupping_note::RoastLevel;
use crate::error::CoreError;
use crate::recipe::{normalize_optional, validate_non_empty, validate_positive};

/// Origin structure of a coffee bean product (single origin vs blend).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BeanType {
    #[default]
    Single,
    Blend,
}

impl BeanType {
    pub const fn all() -> [Self; 2] {
        [Self::Single, Self::Blend]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Blend => "blend",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Single => "싱글 오리진",
            Self::Blend => "블렌드",
        }
    }
}

impl fmt::Display for BeanType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for BeanType {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "single" => Ok(Self::Single),
            "blend" => Ok(Self::Blend),
            other => Err(CoreError::InvalidBeanType {
                value: other.to_string(),
            }),
        }
    }
}

/// Component origin and share percentage for a blended coffee product.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlendComponent {
    pub origin_name: String,
    pub percentage: f64,
}

/// Saved coffee bean inventory entry with optional archiving, blend ratio, sensory, and origin metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bean {
    pub id: Uuid,
    /// Permanent sequential number (`#1`, `#2`, ...) assigned by storage on insert and never reused.
    #[serde(default)]
    pub archive_number: Option<u64>,
    pub name: String,
    #[serde(default)]
    pub bean_type: BeanType,
    #[serde(default)]
    pub blend_components: Vec<BlendComponent>,
    pub roastery: Option<String>,
    /// ISO calendar date string (`YYYY-MM-DD`).
    pub roast_date: Option<String>,
    pub roast_level: Option<RoastLevel>,
    #[serde(default)]
    pub flavor_notes: Option<String>,
    pub memo: Option<String>,
    /// Roaster-provided sensory indicator (`0.5..=5.0` in `0.5` steps).
    #[serde(default)]
    pub acidity: Option<f64>,
    /// Roaster-provided weight/body indicator (`0.5..=5.0` in `0.5` steps).
    #[serde(default)]
    pub body: Option<f64>,
    /// Roaster-provided fermentation indicator (`0.5..=5.0` in `0.5` steps).
    #[serde(default)]
    pub fermentation: Option<f64>,
    /// Roaster-recommended degassing completion date (`YYYY-MM-DD`).
    #[serde(default)]
    pub recommended_degassing_date: Option<String>,
    /// Marks the bean as finished/archived; archived beans are hidden from Coffee Note pickers.
    #[serde(default)]
    pub is_archived: bool,
    /// Optional image data URL (e.g. pasted from clipboard) or image URL.
    #[serde(default)]
    pub image_data_url: Option<String>,
    /// Optional product / roastery reference URL.
    #[serde(default)]
    pub purchase_url: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub farm: Option<String>,
    #[serde(default)]
    pub washing_station: Option<String>,
    #[serde(default)]
    pub producer: Option<String>,
    #[serde(default)]
    pub altitude: Option<String>,
    // v0.3.0 Crop Info extensions
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub variety: Option<String>,
    #[serde(default)]
    pub process: Option<String>,
    #[serde(default)]
    pub crop_lot_id: Option<String>,
    #[serde(default)]
    pub crop_year: Option<String>,
    /// ISO calendar date string (`YYYY-MM-DD`).
    #[serde(default)]
    pub harvest_date: Option<String>,
    // v0.3.0 Roast Info extensions
    #[serde(default)]
    pub roaster_type: Option<String>,
    #[serde(default)]
    pub roast_lot_id: Option<String>,
    #[serde(default)]
    pub roast_duration: Option<String>,
    // v0.3.0 Bean Qualities extensions
    #[serde(default)]
    pub roast_color: Option<String>,
    #[serde(default)]
    pub moisture: Option<String>,
    #[serde(default)]
    pub bulk_density: Option<String>,
    #[serde(default)]
    pub true_density: Option<String>,
    #[serde(default)]
    pub avg_bean_diameter: Option<String>,
    #[serde(default)]
    pub screen_size: Option<String>,
    #[serde(default)]
    pub size_grade: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub is_deleted: bool,
}

/// Payload for creating a [`Bean`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CreateBeanRequest {
    pub name: String,
    #[serde(default)]
    pub bean_type: BeanType,
    #[serde(default)]
    pub blend_components: Vec<BlendComponent>,
    pub roastery: Option<String>,
    pub roast_date: Option<String>,
    pub roast_level: Option<RoastLevel>,
    #[serde(default)]
    pub flavor_notes: Option<String>,
    pub memo: Option<String>,
    #[serde(default)]
    pub acidity: Option<f64>,
    #[serde(default)]
    pub body: Option<f64>,
    #[serde(default)]
    pub fermentation: Option<f64>,
    #[serde(default)]
    pub recommended_degassing_date: Option<String>,
    #[serde(default)]
    pub is_archived: bool,
    #[serde(default)]
    pub image_data_url: Option<String>,
    #[serde(default)]
    pub purchase_url: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub farm: Option<String>,
    #[serde(default)]
    pub washing_station: Option<String>,
    #[serde(default)]
    pub producer: Option<String>,
    #[serde(default)]
    pub altitude: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub variety: Option<String>,
    #[serde(default)]
    pub process: Option<String>,
    #[serde(default)]
    pub crop_lot_id: Option<String>,
    #[serde(default)]
    pub crop_year: Option<String>,
    #[serde(default)]
    pub harvest_date: Option<String>,
    #[serde(default)]
    pub roaster_type: Option<String>,
    #[serde(default)]
    pub roast_lot_id: Option<String>,
    #[serde(default)]
    pub roast_duration: Option<String>,
    #[serde(default)]
    pub roast_color: Option<String>,
    #[serde(default)]
    pub moisture: Option<String>,
    #[serde(default)]
    pub bulk_density: Option<String>,
    #[serde(default)]
    pub true_density: Option<String>,
    #[serde(default)]
    pub avg_bean_diameter: Option<String>,
    #[serde(default)]
    pub screen_size: Option<String>,
    #[serde(default)]
    pub size_grade: Option<String>,
}

/// Payload for updating a [`Bean`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateBeanRequest {
    pub name: String,
    #[serde(default)]
    pub bean_type: BeanType,
    #[serde(default)]
    pub blend_components: Vec<BlendComponent>,
    pub roastery: Option<String>,
    pub roast_date: Option<String>,
    pub roast_level: Option<RoastLevel>,
    #[serde(default)]
    pub flavor_notes: Option<String>,
    pub memo: Option<String>,
    #[serde(default)]
    pub acidity: Option<f64>,
    #[serde(default)]
    pub body: Option<f64>,
    #[serde(default)]
    pub fermentation: Option<f64>,
    #[serde(default)]
    pub recommended_degassing_date: Option<String>,
    #[serde(default)]
    pub is_archived: bool,
    #[serde(default)]
    pub image_data_url: Option<String>,
    #[serde(default)]
    pub purchase_url: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub farm: Option<String>,
    #[serde(default)]
    pub washing_station: Option<String>,
    #[serde(default)]
    pub producer: Option<String>,
    #[serde(default)]
    pub altitude: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub variety: Option<String>,
    #[serde(default)]
    pub process: Option<String>,
    #[serde(default)]
    pub crop_lot_id: Option<String>,
    #[serde(default)]
    pub crop_year: Option<String>,
    #[serde(default)]
    pub harvest_date: Option<String>,
    #[serde(default)]
    pub roaster_type: Option<String>,
    #[serde(default)]
    pub roast_lot_id: Option<String>,
    #[serde(default)]
    pub roast_duration: Option<String>,
    #[serde(default)]
    pub roast_color: Option<String>,
    #[serde(default)]
    pub moisture: Option<String>,
    #[serde(default)]
    pub bulk_density: Option<String>,
    #[serde(default)]
    pub true_density: Option<String>,
    #[serde(default)]
    pub avg_bean_diameter: Option<String>,
    #[serde(default)]
    pub screen_size: Option<String>,
    #[serde(default)]
    pub size_grade: Option<String>,
}

fn normalize_blend_components(
    bean_type: BeanType,
    components: Vec<BlendComponent>,
) -> Vec<BlendComponent> {
    if bean_type == BeanType::Single {
        return Vec::new();
    }
    components
        .into_iter()
        .map(|mut c| {
            c.origin_name = c.origin_name.trim().to_string();
            c
        })
        .collect()
}

impl Bean {
    pub fn from_create_request(
        req: CreateBeanRequest,
        now: DateTime<Utc>,
    ) -> Result<Self, CoreError> {
        let blend_components = normalize_blend_components(req.bean_type, req.blend_components);
        let bean = Self {
            id: Uuid::new_v4(),
            archive_number: None,
            name: req.name.trim().to_string(),
            bean_type: req.bean_type,
            blend_components,
            roastery: normalize_optional(req.roastery),
            roast_date: normalize_optional(req.roast_date),
            roast_level: req.roast_level,
            flavor_notes: normalize_optional(req.flavor_notes),
            memo: normalize_optional(req.memo),
            acidity: req.acidity,
            body: req.body,
            fermentation: req.fermentation,
            recommended_degassing_date: normalize_optional(req.recommended_degassing_date),
            is_archived: req.is_archived,
            image_data_url: normalize_optional(req.image_data_url),
            purchase_url: normalize_optional(req.purchase_url),
            region: normalize_optional(req.region),
            farm: normalize_optional(req.farm),
            washing_station: normalize_optional(req.washing_station),
            producer: normalize_optional(req.producer),
            altitude: normalize_optional(req.altitude),
            country: normalize_optional(req.country),
            variety: normalize_optional(req.variety),
            process: normalize_optional(req.process),
            crop_lot_id: normalize_optional(req.crop_lot_id),
            crop_year: normalize_optional(req.crop_year),
            harvest_date: normalize_optional(req.harvest_date),
            roaster_type: normalize_optional(req.roaster_type),
            roast_lot_id: normalize_optional(req.roast_lot_id),
            roast_duration: normalize_optional(req.roast_duration),
            roast_color: normalize_optional(req.roast_color),
            moisture: normalize_optional(req.moisture),
            bulk_density: normalize_optional(req.bulk_density),
            true_density: normalize_optional(req.true_density),
            avg_bean_diameter: normalize_optional(req.avg_bean_diameter),
            screen_size: normalize_optional(req.screen_size),
            size_grade: normalize_optional(req.size_grade),
            created_at: now,
            updated_at: now,
            is_deleted: false,
        };
        bean.validate()?;
        Ok(bean)
    }

    pub fn apply_update(
        &mut self,
        req: UpdateBeanRequest,
        now: DateTime<Utc>,
    ) -> Result<(), CoreError> {
        let mut candidate = self.clone();
        candidate.name = req.name.trim().to_string();
        candidate.bean_type = req.bean_type;
        candidate.blend_components =
            normalize_blend_components(req.bean_type, req.blend_components);
        candidate.roastery = normalize_optional(req.roastery);
        candidate.roast_date = normalize_optional(req.roast_date);
        candidate.roast_level = req.roast_level;
        candidate.flavor_notes = normalize_optional(req.flavor_notes);
        candidate.memo = normalize_optional(req.memo);
        candidate.acidity = req.acidity;
        candidate.body = req.body;
        candidate.fermentation = req.fermentation;
        candidate.recommended_degassing_date = normalize_optional(req.recommended_degassing_date);
        candidate.is_archived = req.is_archived;
        candidate.image_data_url = normalize_optional(req.image_data_url);
        candidate.purchase_url = normalize_optional(req.purchase_url);
        candidate.region = normalize_optional(req.region);
        candidate.farm = normalize_optional(req.farm);
        candidate.washing_station = normalize_optional(req.washing_station);
        candidate.producer = normalize_optional(req.producer);
        candidate.altitude = normalize_optional(req.altitude);
        candidate.country = normalize_optional(req.country);
        candidate.variety = normalize_optional(req.variety);
        candidate.process = normalize_optional(req.process);
        candidate.crop_lot_id = normalize_optional(req.crop_lot_id);
        candidate.crop_year = normalize_optional(req.crop_year);
        candidate.harvest_date = normalize_optional(req.harvest_date);
        candidate.roaster_type = normalize_optional(req.roaster_type);
        candidate.roast_lot_id = normalize_optional(req.roast_lot_id);
        candidate.roast_duration = normalize_optional(req.roast_duration);
        candidate.roast_color = normalize_optional(req.roast_color);
        candidate.moisture = normalize_optional(req.moisture);
        candidate.bulk_density = normalize_optional(req.bulk_density);
        candidate.true_density = normalize_optional(req.true_density);
        candidate.avg_bean_diameter = normalize_optional(req.avg_bean_diameter);
        candidate.screen_size = normalize_optional(req.screen_size);
        candidate.size_grade = normalize_optional(req.size_grade);
        candidate.updated_at = now;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        validate_non_empty("bean.name", &self.name)?;
        if let Some(ref date_str) = self.roast_date {
            validate_iso_date("bean.roast_date", date_str)?;
        }
        if let Some(ref date_str) = self.recommended_degassing_date {
            validate_iso_date("bean.recommended_degassing_date", date_str)?;
        }
        if let Some(ref date_str) = self.harvest_date {
            validate_iso_date("bean.harvest_date", date_str)?;
        }
        validate_rating("bean.acidity", self.acidity)?;
        validate_rating("bean.body", self.body)?;
        validate_rating("bean.fermentation", self.fermentation)?;

        if self.bean_type == BeanType::Blend && !self.blend_components.is_empty() {
            let mut sum = 0.0;
            for comp in &self.blend_components {
                validate_non_empty("bean.blend_components.origin_name", &comp.origin_name)?;
                validate_positive("bean.blend_components.percentage", comp.percentage)?;
                sum += comp.percentage;
            }
            if (sum - 100.0).abs() > 0.01 {
                return Err(CoreError::InvalidBlendRatio { total: sum });
            }
        }
        Ok(())
    }

    /// Converts this bean into an [`UpdateBeanRequest`] with `is_archived` toggled.
    pub fn to_update_request(&self, is_archived: bool) -> UpdateBeanRequest {
        UpdateBeanRequest {
            name: self.name.clone(),
            bean_type: self.bean_type,
            blend_components: self.blend_components.clone(),
            roastery: self.roastery.clone(),
            roast_date: self.roast_date.clone(),
            roast_level: self.roast_level,
            flavor_notes: self.flavor_notes.clone(),
            memo: self.memo.clone(),
            acidity: self.acidity,
            body: self.body,
            fermentation: self.fermentation,
            recommended_degassing_date: self.recommended_degassing_date.clone(),
            is_archived,
            image_data_url: self.image_data_url.clone(),
            purchase_url: self.purchase_url.clone(),
            region: self.region.clone(),
            farm: self.farm.clone(),
            washing_station: self.washing_station.clone(),
            producer: self.producer.clone(),
            altitude: self.altitude.clone(),
            country: self.country.clone(),
            variety: self.variety.clone(),
            process: self.process.clone(),
            crop_lot_id: self.crop_lot_id.clone(),
            crop_year: self.crop_year.clone(),
            harvest_date: self.harvest_date.clone(),
            roaster_type: self.roaster_type.clone(),
            roast_lot_id: self.roast_lot_id.clone(),
            roast_duration: self.roast_duration.clone(),
            roast_color: self.roast_color.clone(),
            moisture: self.moisture.clone(),
            bulk_density: self.bulk_density.clone(),
            true_density: self.true_density.clone(),
            avg_bean_diameter: self.avg_bean_diameter.clone(),
            screen_size: self.screen_size.clone(),
            size_grade: self.size_grade.clone(),
        }
    }

    /// Display label, prefixed with `#N - ` when numbering is shown and a number is assigned.
    pub fn display_name(&self, show_archive_number: bool) -> String {
        match self.archive_number {
            Some(num) if show_archive_number => format!("#{num} - {}", self.name),
            _ => self.name.clone(),
        }
    }

    /// Number of calendar days elapsed since `roast_date` relative to `today`.
    pub fn days_since_roast(&self, today: NaiveDate) -> Option<i64> {
        let raw = self.roast_date.as_deref()?;
        let date = NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").ok()?;
        Some((today - date).num_days())
    }

    /// Number of calendar days remaining until `recommended_degassing_date` (negative once passed).
    pub fn days_until_degassing(&self, today: NaiveDate) -> Option<i64> {
        let raw = self.recommended_degassing_date.as_deref()?;
        let date = NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").ok()?;
        Some((date - today).num_days())
    }

    /// Returns true if any extended detail (shown inside the detail modal) is populated.
    pub fn has_detail_info(&self) -> bool {
        self.memo.is_some()
            || !self.blend_components.is_empty()
            || self.image_data_url.is_some()
            || self.purchase_url.is_some()
            || self.region.is_some()
            || self.farm.is_some()
            || self.washing_station.is_some()
            || self.producer.is_some()
            || self.altitude.is_some()
            || self.country.is_some()
            || self.variety.is_some()
            || self.process.is_some()
            || self.crop_lot_id.is_some()
            || self.crop_year.is_some()
            || self.harvest_date.is_some()
            || self.roaster_type.is_some()
            || self.roast_lot_id.is_some()
            || self.roast_duration.is_some()
            || self.roast_color.is_some()
            || self.moisture.is_some()
            || self.bulk_density.is_some()
            || self.true_density.is_some()
            || self.avg_bean_diameter.is_some()
            || self.screen_size.is_some()
            || self.size_grade.is_some()
            || self.acidity.is_some()
            || self.body.is_some()
            || self.fermentation.is_some()
    }

    pub fn soft_delete(&mut self, now: DateTime<Utc>) {
        self.is_deleted = true;
        self.updated_at = now;
    }
}

/// Parses a bean archive number from `"1"`, `"#1"`, or a display label such as `"#1 - Ethiopia"`.
///
/// Without a leading `#` the whole input must be numeric, so names like `"1st Crack"` never match.
pub fn parse_archive_number_query(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    let Some(rest) = trimmed.strip_prefix('#') else {
        return parse_digits(trimmed);
    };
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    let (digits, tail) = rest.split_at(end);
    if tail.chars().next().is_some_and(char::is_alphanumeric) {
        return None;
    }
    parse_digits(digits)
}

fn parse_digits(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

pub(crate) fn validate_iso_date(field: &'static str, value: &str) -> Result<(), CoreError> {
    if NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").is_ok() {
        Ok(())
    } else {
        Err(CoreError::InvalidDateFormat {
            field,
            value: value.to_string(),
        })
    }
}

fn validate_rating(field: &'static str, value: Option<f64>) -> Result<(), CoreError> {
    if let Some(v) = value {
        let is_half_step = ((v * 2.0) - (v * 2.0).round()).abs() <= 1e-6;
        if !v.is_finite() || !(0.5..=5.0).contains(&v) || !is_half_step {
            return Err(CoreError::InvalidBeanRating { field, value: v });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bean(name: &str) -> Bean {
        Bean::from_create_request(
            CreateBeanRequest {
                name: name.to_string(),
                ..CreateBeanRequest::default()
            },
            Utc::now(),
        )
        .unwrap()
    }

    #[test]
    fn display_name_prefixes_only_when_enabled_and_numbered() {
        let mut b = bean("Ethiopia");
        assert_eq!(b.archive_number, None);
        assert_eq!(b.display_name(true), "Ethiopia");
        b.archive_number = Some(7);
        assert_eq!(b.display_name(true), "#7 - Ethiopia");
        assert_eq!(b.display_name(false), "Ethiopia");
    }

    #[test]
    fn apply_update_preserves_archive_number() {
        let mut b = bean("Ethiopia");
        b.archive_number = Some(3);
        let mut req = b.to_update_request(true);
        req.name = "Kenya".to_string();
        b.apply_update(req, Utc::now()).unwrap();
        assert_eq!(b.name, "Kenya");
        assert_eq!(b.archive_number, Some(3));
    }

    #[test]
    fn legacy_bean_json_without_archive_number_deserializes() {
        let mut val = serde_json::to_value(bean("Legacy")).unwrap();
        val.as_object_mut().unwrap().remove("archive_number");
        let parsed: Bean = serde_json::from_value(val).unwrap();
        assert_eq!(parsed.archive_number, None);
    }

    #[test]
    fn parse_archive_number_query_accepts_numbers_and_labels_only() {
        for (raw, expected) in [
            ("1", Some(1)),
            (" #12 ", Some(12)),
            ("#1 - Ethiopia", Some(1)),
            ("#1-Ethiopia", Some(1)),
            ("#", None),
            ("", None),
            ("+1", None),
            ("1 - Ethiopia", None),
            ("#1st Crack", None),
            ("Ethiopia #1", None),
            ("99999999999999999999999", None),
        ] {
            assert_eq!(parse_archive_number_query(raw), expected, "{raw}");
        }
    }
}
