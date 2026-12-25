use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::cupping_note::RoastLevel;
use crate::error::CoreError;
use crate::recipe::{normalize_optional, validate_non_empty};

/// Saved coffee bean inventory entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bean {
    pub id: Uuid,
    pub name: String,
    pub roastery: Option<String>,
    /// ISO calendar date string (`YYYY-MM-DD`).
    pub roast_date: Option<String>,
    pub roast_level: Option<RoastLevel>,
    pub memo: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub is_deleted: bool,
}

/// Payload for creating a [`Bean`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateBeanRequest {
    pub name: String,
    pub roastery: Option<String>,
    pub roast_date: Option<String>,
    pub roast_level: Option<RoastLevel>,
    pub memo: Option<String>,
}

/// Payload for updating a [`Bean`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateBeanRequest {
    pub name: String,
    pub roastery: Option<String>,
    pub roast_date: Option<String>,
    pub roast_level: Option<RoastLevel>,
    pub memo: Option<String>,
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
            memo: normalize_optional(req.memo),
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
        candidate.memo = normalize_optional(req.memo);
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
        Ok(())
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
