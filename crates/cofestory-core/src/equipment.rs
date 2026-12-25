use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::CoreError;
use crate::recipe::{normalize_optional, validate_non_empty};

/// Category of brewing equipment owned by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EquipmentKind {
    Grinder,
    Dripper,
    Filter,
}

impl EquipmentKind {
    pub const fn all() -> [Self; 3] {
        [Self::Grinder, Self::Dripper, Self::Filter]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Grinder => "grinder",
            Self::Dripper => "dripper",
            Self::Filter => "filter",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Grinder => "그라인더",
            Self::Dripper => "드리퍼",
            Self::Filter => "필터",
        }
    }
}

impl fmt::Display for EquipmentKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for EquipmentKind {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "grinder" => Ok(Self::Grinder),
            "dripper" => Ok(Self::Dripper),
            "filter" => Ok(Self::Filter),
            other => Err(CoreError::InvalidEquipmentKind {
                value: other.to_string(),
            }),
        }
    }
}

/// Optional geometry type of a pour-over dripper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DripperShape {
    Cone,
    FlatBottom,
    Hybrid,
}

impl DripperShape {
    pub const fn all() -> [Self; 3] {
        [Self::Cone, Self::FlatBottom, Self::Hybrid]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cone => "cone",
            Self::FlatBottom => "flat_bottom",
            Self::Hybrid => "hybrid",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Cone => "콘 (Cone)",
            Self::FlatBottom => "플랫바텀 (Flat Bottom)",
            Self::Hybrid => "하이브리드 (Hybrid)",
        }
    }

    pub const fn short_label_ko(self) -> &'static str {
        match self {
            Self::Cone => "콘",
            Self::FlatBottom => "플랫바텀",
            Self::Hybrid => "하이브리드",
        }
    }

    /// Returns true if a filter with `filter_shape` fits this dripper geometry.
    pub const fn accepts_filter(self, filter_shape: Option<FilterShape>) -> bool {
        matches!(
            (self, filter_shape),
            (Self::Cone, Some(FilterShape::Cone))
                | (Self::FlatBottom, Some(FilterShape::FlatBottom))
                | (
                    Self::Hybrid,
                    Some(FilterShape::Cone | FilterShape::FlatBottom)
                )
        )
    }
}

impl fmt::Display for DripperShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for DripperShape {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "cone" => Ok(Self::Cone),
            "flat_bottom" | "flatbottom" | "flat" => Ok(Self::FlatBottom),
            "hybrid" => Ok(Self::Hybrid),
            other => Err(CoreError::InvalidEquipmentShape {
                field: "equipment.dripper_shape",
                value: other.to_string(),
            }),
        }
    }
}

/// Optional geometry type of a paper filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterShape {
    Cone,
    FlatBottom,
}

impl FilterShape {
    pub const fn all() -> [Self; 2] {
        [Self::Cone, Self::FlatBottom]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cone => "cone",
            Self::FlatBottom => "flat_bottom",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Cone => "콘 필터",
            Self::FlatBottom => "플랫바텀 필터",
        }
    }
}

impl fmt::Display for FilterShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for FilterShape {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "cone" => Ok(Self::Cone),
            "flat_bottom" | "flatbottom" | "flat" => Ok(Self::FlatBottom),
            other => Err(CoreError::InvalidEquipmentShape {
                field: "equipment.filter_shape",
                value: other.to_string(),
            }),
        }
    }
}

/// Saved brewing equipment item (grinder, dripper, or filter).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquipmentItem {
    pub id: Uuid,
    pub kind: EquipmentKind,
    pub name: String,
    #[serde(default)]
    pub is_switch: bool,
    #[serde(default)]
    pub dripper_shape: Option<DripperShape>,
    #[serde(default)]
    pub filter_shape: Option<FilterShape>,
    pub memo: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub is_deleted: bool,
}

/// Payload for creating an [`EquipmentItem`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateEquipmentRequest {
    pub kind: EquipmentKind,
    pub name: String,
    #[serde(default)]
    pub is_switch: bool,
    #[serde(default)]
    pub dripper_shape: Option<DripperShape>,
    #[serde(default)]
    pub filter_shape: Option<FilterShape>,
    pub memo: Option<String>,
}

/// Payload for updating an [`EquipmentItem`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateEquipmentRequest {
    pub kind: EquipmentKind,
    pub name: String,
    #[serde(default)]
    pub is_switch: bool,
    #[serde(default)]
    pub dripper_shape: Option<DripperShape>,
    #[serde(default)]
    pub filter_shape: Option<FilterShape>,
    pub memo: Option<String>,
}

impl EquipmentItem {
    pub fn from_create_request(
        req: CreateEquipmentRequest,
        now: DateTime<Utc>,
    ) -> Result<Self, CoreError> {
        let item = Self {
            id: Uuid::new_v4(),
            kind: req.kind,
            name: req.name.trim().to_string(),
            is_switch: req.kind == EquipmentKind::Dripper && req.is_switch,
            dripper_shape: (req.kind == EquipmentKind::Dripper)
                .then_some(req.dripper_shape)
                .flatten(),
            filter_shape: (req.kind == EquipmentKind::Filter)
                .then_some(req.filter_shape)
                .flatten(),
            memo: normalize_optional(req.memo),
            created_at: now,
            updated_at: now,
            is_deleted: false,
        };
        item.validate()?;
        Ok(item)
    }

    pub fn apply_update(
        &mut self,
        req: UpdateEquipmentRequest,
        now: DateTime<Utc>,
    ) -> Result<(), CoreError> {
        let mut candidate = self.clone();
        candidate.kind = req.kind;
        candidate.name = req.name.trim().to_string();
        candidate.is_switch = req.kind == EquipmentKind::Dripper && req.is_switch;
        candidate.dripper_shape = (req.kind == EquipmentKind::Dripper)
            .then_some(req.dripper_shape)
            .flatten();
        candidate.filter_shape = (req.kind == EquipmentKind::Filter)
            .then_some(req.filter_shape)
            .flatten();
        candidate.memo = normalize_optional(req.memo);
        candidate.updated_at = now;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        validate_non_empty("equipment.name", &self.name)?;
        Ok(())
    }

    pub fn soft_delete(&mut self, now: DateTime<Utc>) {
        self.is_deleted = true;
        self.updated_at = now;
    }
}
