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
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GrinderCalibrationPoint {
    /// Click position with at most 1 decimal place (e.g. `24.5`).
    pub click: f64,
    pub micron: u32,
}

/// Formats a click value rounded to 1 decimal place, omitting a trailing `.0`.
pub fn format_click(value: f64) -> String {
    // Adding 0.0 normalizes `-0.0` to `0.0`.
    let rounded = (value * 10.0).round() / 10.0 + 0.0;
    format!("{rounded}")
}

/// Returns `true` when `value` is finite and has at most 1 decimal place.
fn is_tenth_step(value: f64) -> bool {
    value.is_finite() && ((value * 10.0) - (value * 10.0).round()).abs() <= 1e-6
}

/// Result of converting a target micron size back into a grinder click setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrinderClickMatch {
    pub exact_click: f64,
    /// Click snapped to the nearest `0.1` step.
    pub nearest_click: f64,
    pub nearest_click_micron: u32,
    pub clamped: bool,
}

/// Optional click-to-micron calibration for a grinder (`max_clicks` + 3 anchor points).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GrinderClickCalibration {
    pub max_clicks: Option<f64>,
    pub calibration_points: Vec<GrinderCalibrationPoint>,
}

impl GrinderClickCalibration {
    /// Sorts calibration points ascending by click and returns `None` when completely empty.
    pub fn normalized(mut self) -> Option<Self> {
        self.calibration_points
            .sort_by(|a, b| a.click.total_cmp(&b.click));
        if self.max_clicks.is_none() && self.calibration_points.is_empty() {
            None
        } else {
            Some(self)
        }
    }

    /// Validates optional grinder calibration consistency.
    pub fn validate(&self) -> Result<(), CoreError> {
        if let Some(max_c) = self.max_clicks
            && !(is_tenth_step(max_c) && max_c >= 0.2)
        {
            return Err(CoreError::InvalidGrinderCalibration {
                reason: format!(
                    "max_clicks must be at least 0.2 with at most 1 decimal place (got {max_c})"
                ),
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
        if let Some(bad) = self
            .calibration_points
            .iter()
            .find(|p| !(is_tenth_step(p.click) && p.click >= 0.0))
        {
            return Err(CoreError::InvalidGrinderCalibration {
                reason: format!(
                    "calibration click must be 0 or greater with at most 1 decimal place (got {})",
                    bad.click
                ),
            });
        }
        let mut pts = self.calibration_points.clone();
        pts.sort_by(|a, b| a.click.total_cmp(&b.click));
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
        pts.sort_by(|a, b| a.click.total_cmp(&b.click));
        Some([pts[0], pts[1], pts[2]])
    }

    /// Returns the micron-per-click slopes for `[p0, p1]` and `[p1, p2]`.
    pub fn slopes_micron_per_click(&self) -> Option<(f64, f64)> {
        let [p0, p1, p2] = self.sorted_points()?;
        let s1 = f64::from(p1.micron - p0.micron) / (p1.click - p0.click);
        let s2 = f64::from(p2.micron - p1.micron) / (p2.click - p1.click);
        Some((s1, s2))
    }

    /// Estimates microns for a click value within `0..=max_clicks` via piecewise linear
    /// interpolation/extrapolation across the 3 calibration points.
    pub fn micron_for_click(&self, click: f64) -> Option<f64> {
        let max_c = self.max_clicks?;
        if !click.is_finite() || click < 0.0 || click > max_c {
            return None;
        }
        let [p0, p1, _p2] = self.sorted_points()?;
        let (s1, s2) = self.slopes_micron_per_click()?;
        let val = if click <= p1.click {
            f64::from(p0.micron) + (click - p0.click) * s1
        } else {
            f64::from(p1.micron) + (click - p1.click) * s2
        };
        Some(val.max(0.0))
    }

    /// Estimates rounded integer microns for a click value.
    pub fn micron_for_click_rounded(&self, click: f64) -> Option<u32> {
        self.micron_for_click(click).map(|v| v.round() as u32)
    }

    /// Inverse piecewise linear mapping from a target micron size to grinder clicks.
    pub fn click_for_micron(&self, micron: f64) -> Option<GrinderClickMatch> {
        let max_c = self.max_clicks?;
        if !micron.is_finite() || micron < 0.0 {
            return None;
        }
        let [p0, p1, _p2] = self.sorted_points()?;
        let (s1, s2) = self.slopes_micron_per_click()?;
        let raw = if micron <= f64::from(p1.micron) {
            p0.click + (micron - f64::from(p0.micron)) / s1
        } else {
            p1.click + (micron - f64::from(p1.micron)) / s2
        };
        let clamped = raw < 0.0 || raw > max_c;
        let exact_click = raw.clamp(0.0, max_c);
        let nearest_click = ((exact_click * 10.0).round() / 10.0).min(max_c);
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
            self.micron_for_click_rounded(0.0)?,
            self.micron_for_click_rounded(max_c)?,
        ))
    }
}

/// Saved brewing equipment item (grinder, dripper, or filter).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

#[cfg(test)]
mod tests {
    use super::*;

    fn cal(max: f64, pts: [(f64, u32); 3]) -> GrinderClickCalibration {
        GrinderClickCalibration {
            max_clicks: Some(max),
            calibration_points: pts
                .into_iter()
                .map(|(click, micron)| GrinderCalibrationPoint { click, micron })
                .collect(),
        }
    }

    #[test]
    fn decimal_clicks_interpolate_and_snap_to_tenths() {
        let c = cal(60.5, [(38.5, 1160), (10.5, 320), (24.5, 740)])
            .normalized()
            .unwrap();
        assert!(c.validate().is_ok());
        assert_eq!(c.calibration_points[0].click, 10.5);
        assert_eq!(c.slopes_micron_per_click(), Some((30.0, 30.0)));
        assert_eq!(c.micron_for_click_rounded(24.5), Some(740));
        assert_eq!(c.micron_for_click_rounded(24.6), Some(743));
        assert_eq!(c.micron_range(), Some((5, 1820)));

        let m = c.click_for_micron(745.0).unwrap();
        assert!((m.exact_click - (24.5 + 5.0 / 30.0)).abs() < 1e-9);
        assert_eq!(m.nearest_click, 24.7);
        assert_eq!(m.nearest_click_micron, 746);
        assert!(!m.clamped);

        let hi = c.click_for_micron(9999.0).unwrap();
        assert!(hi.clamped);
        assert_eq!(hi.nearest_click, 60.5);
    }

    #[test]
    fn legacy_integer_json_is_compatible() {
        let c: GrinderClickCalibration = serde_json::from_str(
            r#"{"max_clicks":60,"calibration_points":[{"click":10,"micron":300},{"click":25,"micron":750},{"click":40,"micron":1200}]}"#,
        )
        .unwrap();
        assert_eq!(c, cal(60.0, [(10.0, 300), (25.0, 750), (40.0, 1200)]));
        assert!(c.is_calculable());
    }

    #[test]
    fn format_click_omits_trailing_zero() {
        for (value, expected) in [
            (24.0, "24"),
            (24.5, "24.5"),
            (24.04, "24"),
            (24.96, "25"),
            (0.0, "0"),
            (-0.0, "0"),
            (-0.01, "0"),
        ] {
            assert_eq!(format_click(value), expected);
        }
    }

    #[test]
    fn invalid_click_values_are_rejected() {
        let pts = [(10.0, 300), (20.0, 600), (30.0, 900)];
        assert!(cal(30.0, pts).validate().is_ok());
        for max in [0.0, 0.1, -5.0, 60.25, 29.9, f64::NAN, f64::INFINITY] {
            assert!(cal(max, pts).validate().is_err(), "max_clicks {max}");
        }
        for click in [10.25, -0.5, 20.0, f64::NAN, f64::INFINITY] {
            let c = cal(60.0, [(click, 300), (20.0, 600), (30.0, 900)]);
            assert!(c.validate().is_err(), "click {click}");
        }
    }
}
