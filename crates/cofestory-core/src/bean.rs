use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::cupping_note::RoastLevel;
use crate::error::CoreError;
use crate::recipe::{normalize_optional, validate_non_empty};

/// Saved coffee bean inventory entry with optional archiving, sensory, and origin metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bean {
    pub id: Uuid,
    pub name: String,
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
    /// Marks the bean as finished/archived; archived beans are hidden from Cupping Note pickers.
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
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub is_deleted: bool,
}

/// Payload for creating a [`Bean`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CreateBeanRequest {
    pub name: String,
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
}

/// Payload for updating a [`Bean`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateBeanRequest {
    pub name: String,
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
}

impl Bean {
    pub fn from_create_request(
        req: CreateBeanRequest,
        now: DateTime<Utc>,
    ) -> Result<Self, CoreError> {
        let bean = Self {
            id: Uuid::new_v4(),
            name: req.name.trim().to_string(),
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
        validate_rating("bean.acidity", self.acidity)?;
        validate_rating("bean.body", self.body)?;
        validate_rating("bean.fermentation", self.fermentation)?;
        Ok(())
    }

    /// Converts this bean into an [`UpdateBeanRequest`] with `is_archived` toggled.
    pub fn to_update_request(&self, is_archived: bool) -> UpdateBeanRequest {
        UpdateBeanRequest {
            name: self.name.clone(),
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
            || self.image_data_url.is_some()
            || self.purchase_url.is_some()
            || self.region.is_some()
            || self.farm.is_some()
            || self.washing_station.is_some()
            || self.producer.is_some()
            || self.altitude.is_some()
            || self.acidity.is_some()
            || self.body.is_some()
            || self.fermentation.is_some()
    }

    pub fn soft_delete(&mut self, now: DateTime<Utc>) {
        self.is_deleted = true;
        self.updated_at = now;
    }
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
