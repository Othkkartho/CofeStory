use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::CoreError;
use crate::recipe::validate_non_empty;

/// Saved coffee roastery record for fast reuse, search, rename, and soft delete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roastery {
    pub id: Uuid,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub is_deleted: bool,
}

/// Payload for creating a [`Roastery`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateRoasteryRequest {
    pub name: String,
}

/// Payload for renaming a [`Roastery`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateRoasteryRequest {
    pub name: String,
}

impl Roastery {
    pub fn from_create_request(
        req: CreateRoasteryRequest,
        now: DateTime<Utc>,
    ) -> Result<Self, CoreError> {
        let item = Self {
            id: Uuid::new_v4(),
            name: req.name.trim().to_string(),
            created_at: now,
            updated_at: now,
            is_deleted: false,
        };
        item.validate()?;
        Ok(item)
    }

    pub fn apply_update(
        &mut self,
        req: UpdateRoasteryRequest,
        now: DateTime<Utc>,
    ) -> Result<(), CoreError> {
        let mut candidate = self.clone();
        candidate.name = req.name.trim().to_string();
        candidate.updated_at = now;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        validate_non_empty("roastery.name", &self.name)?;
        Ok(())
    }

    pub fn soft_delete(&mut self, now: DateTime<Utc>) {
        self.is_deleted = true;
        self.updated_at = now;
    }
}
