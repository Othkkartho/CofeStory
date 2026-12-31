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

/// Reference point mapping a grinder click setting to an approximate micron size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrinderCalibrationPoint {
    pub click: u32,
    pub micron: u32,
}

/// Result of converting a target micron size back into a grinder click setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrinderClickMatch {
    pub exact_click: f64,
    pub nearest_click: u32,
    pub nearest_click_micron: u32,
    pub clamped: bool,
}

/// Optional click-to-micron calibration for a grinder (`max_clicks` + 3 anchor points).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GrinderClickCalibration {
    pub max_clicks: Option<u32>,
    pub calibration_points: Vec<GrinderCalibrationPoint>,
}

impl GrinderClickCalibration {
    /// Sorts calibration points ascending by click and returns `None` when completely empty.
    pub fn normalized(mut self) -> Option<Self> {
        self.calibration_points.sort_by_key(|p| p.click);
        if self.max_clicks.is_none() && self.calibration_points.is_empty() {
            None
        } else {
            Some(self)
        }
    }

    /// Validates optional grinder calibration consistency.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.max_clicks == Some(0) {
            return Err(CoreError::InvalidGrinderCalibration {
                reason: "max_clicks must be at least 1".to_string(),
            });
        }
        if self.calibration_points.is_empty() {
            return Ok(());
        }
        if self.calibration_points.len() != 3 {
            return Err(CoreError::InvalidGrinderCalibration {
                reason: "exactly 3 calibration points are required when calibrating".to_string(),
            });
        }
        let Some(max_c) = self.max_clicks else {
            return Err(CoreError::InvalidGrinderCalibration {
                reason: "max_clicks is required when calibration points are provided".to_string(),
            });
        };
        if max_c < 2 {
            return Err(CoreError::InvalidGrinderCalibration {
                reason: "max_clicks must be at least 2 for 3 distinct calibration points"
                    .to_string(),
            });
        }
        let mut pts = self.calibration_points.clone();
        pts.sort_by_key(|p| p.click);
        if !(pts[0].click < pts[1].click && pts[1].click < pts[2].click) {
            return Err(CoreError::InvalidGrinderCalibration {
                reason: "calibration click values must be strictly distinct".to_string(),
            });
        }
        if pts[2].click > max_c {
            return Err(CoreError::InvalidGrinderCalibration {
                reason: format!(
                    "calibration click {} exceeds max_clicks {max_c}",
                    pts[2].click
                ),
            });
        }
        if !(pts[0].micron < pts[1].micron && pts[1].micron < pts[2].micron) {
            return Err(CoreError::InvalidGrinderCalibration {
                reason: "calibration micron values must strictly increase with clicks".to_string(),
            });
        }
        Ok(())
    }

    /// Returns `true` when `max_clicks` and 3 valid anchor points are present.
    pub fn is_calculable(&self) -> bool {
        self.max_clicks.is_some() && self.calibration_points.len() == 3 && self.validate().is_ok()
    }

    fn sorted_points(&self) -> Option<[GrinderCalibrationPoint; 3]> {
        if !self.is_calculable() {
            return None;
        }
        let mut pts = self.calibration_points.clone();
        pts.sort_by_key(|p| p.click);
        Some([pts[0], pts[1], pts[2]])
    }

    /// Returns the micron-per-click slopes for `[p0, p1]` and `[p1, p2]`.
    pub fn slopes_micron_per_click(&self) -> Option<(f64, f64)> {
        let [p0, p1, p2] = self.sorted_points()?;
        let s1 = f64::from(p1.micron - p0.micron) / f64::from(p1.click - p0.click);
        let s2 = f64::from(p2.micron - p1.micron) / f64::from(p2.click - p1.click);
        Some((s1, s2))
    }

    /// Estimates microns for a click value within `0..=max_clicks` via piecewise linear
    /// interpolation/extrapolation across the 3 calibration points.
    pub fn micron_for_click(&self, click: f64) -> Option<f64> {
        let max_c = f64::from(self.max_clicks?);
        if !click.is_finite() || click < 0.0 || click > max_c {
            return None;
        }
        let [p0, p1, _p2] = self.sorted_points()?;
        let (s1, s2) = self.slopes_micron_per_click()?;
        let val = if click <= f64::from(p1.click) {
            f64::from(p0.micron) + (click - f64::from(p0.click)) * s1
        } else {
            f64::from(p1.micron) + (click - f64::from(p1.click)) * s2
        };
        Some(val.max(0.0))
    }

    /// Estimates rounded integer microns for an integer click value.
    pub fn micron_for_click_rounded(&self, click: u32) -> Option<u32> {
        self.micron_for_click(f64::from(click))
            .map(|v| v.round() as u32)
    }

    /// Inverse piecewise linear mapping from a target micron size to grinder clicks.
    pub fn click_for_micron(&self, micron: f64) -> Option<GrinderClickMatch> {
        let max_c = f64::from(self.max_clicks?);
        if !micron.is_finite() || micron < 0.0 {
            return None;
        }
        let [p0, p1, _p2] = self.sorted_points()?;
        let (s1, s2) = self.slopes_micron_per_click()?;
        let raw = if micron <= f64::from(p1.micron) {
            f64::from(p0.click) + (micron - f64::from(p0.micron)) / s1
        } else {
            f64::from(p1.click) + (micron - f64::from(p1.micron)) / s2
        };
        let clamped = raw < 0.0 || raw > max_c;
        let exact_click = raw.clamp(0.0, max_c);
        let nearest_click = exact_click.round() as u32;
        let nearest_click_micron = self.micron_for_click_rounded(nearest_click)?;
        Some(GrinderClickMatch {
            exact_click,
            nearest_click,
            nearest_click_micron,
            clamped,
        })
    }

    /// Estimated `(min_micron_at_0, max_micron_at_max_clicks)`.
    pub fn micron_range(&self) -> Option<(u32, u32)> {
        let max_c = self.max_clicks?;
        Some((
            self.micron_for_click_rounded(0)?,
            self.micron_for_click_rounded(max_c)?,
        ))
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
    #[serde(default)]
    pub grinder_calibration: Option<GrinderClickCalibration>,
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
    #[serde(default)]
    pub grinder_calibration: Option<GrinderClickCalibration>,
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
    #[serde(default)]
    pub grinder_calibration: Option<GrinderClickCalibration>,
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
            grinder_calibration: (req.kind == EquipmentKind::Grinder)
                .then_some(req.grinder_calibration)
                .flatten()
                .and_then(GrinderClickCalibration::normalized),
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
        candidate.grinder_calibration = (req.kind == EquipmentKind::Grinder)
            .then_some(req.grinder_calibration)
            .flatten()
            .and_then(GrinderClickCalibration::normalized);
        candidate.memo = normalize_optional(req.memo);
        candidate.updated_at = now;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        validate_non_empty("equipment.name", &self.name)?;
        if let Some(ref cal) = self.grinder_calibration {
            cal.validate()?;
        }
        Ok(())
    }

    pub fn soft_delete(&mut self, now: DateTime<Utc>) {
        self.is_deleted = true;
        self.updated_at = now;
    }
}
