use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::CoreError;

/// Serving temperature style for a brewing recipe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrewStyle {
    #[default]
    Hot,
    Iced,
}

impl BrewStyle {
    pub const fn all() -> [Self; 2] {
        [Self::Hot, Self::Iced]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hot => "hot",
            Self::Iced => "iced",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Hot => "핫",
            Self::Iced => "아이스",
        }
    }
}

impl fmt::Display for BrewStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for BrewStyle {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "hot" => Ok(Self::Hot),
            "iced" | "ice" => Ok(Self::Iced),
            other => Err(CoreError::InvalidBrewStyle {
                value: other.to_string(),
            }),
        }
    }
}

/// Valve state for immersion / switch drippers (e.g., Hario Switch, Clever).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwitchState {
    Open,
    Closed,
}

impl SwitchState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Open => "열림",
            Self::Closed => "닫힘",
        }
    }
}

/// Optional grind setting range and particle size (micron) guidance for a recipe.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrindSpec {
    #[serde(default)]
    pub min_setting: Option<String>,
    #[serde(default)]
    pub max_setting: Option<String>,
    #[serde(default)]
    pub min_micron: Option<u32>,
    #[serde(default)]
    pub max_micron: Option<u32>,
}

impl GrindSpec {
    pub fn normalize(&mut self) {
        self.min_setting = normalize_optional(self.min_setting.take());
        self.max_setting = normalize_optional(self.max_setting.take());
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        if let (Some(min_m), Some(max_m)) = (self.min_micron, self.max_micron)
            && min_m > max_m
        {
            return Err(CoreError::InvalidRange {
                field: "grind.micron",
            });
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.min_setting.is_none()
            && self.max_setting.is_none()
            && self.min_micron.is_none()
            && self.max_micron.is_none()
    }

    /// Formats setting and micron ranges into a compact display label.
    pub fn summary(&self) -> Option<String> {
        let mut parts = Vec::new();
        match (self.min_setting.as_deref(), self.max_setting.as_deref()) {
            (Some(a), Some(b)) if a != b => parts.push(format!("{a}~{b}")),
            (Some(a), _) | (None, Some(a)) => parts.push(a.to_string()),
            (None, None) => {}
        }
        match (self.min_micron, self.max_micron) {
            (Some(a), Some(b)) if a != b => parts.push(format!("{a}~{b}µm")),
            (Some(a), _) | (None, Some(a)) => parts.push(format!("{a}µm")),
            (None, None) => {}
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" / "))
        }
    }
}

/// A single pour step within a fixed pour-over recipe.
///
/// For steps `1..N-1`, `interval_sec` records the wait seconds from this pour
/// until the next pour step starts. For the final step `N`, `interval_sec`
/// records the wait seconds after the final pour until brew completion (`0`
/// means unspecified).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PourStep {
    pub step_order: u8,
    pub water_g: f64,
    pub interval_sec: u32,
    #[serde(default)]
    pub agitate: bool,
    #[serde(default)]
    pub agitation_note: Option<String>,
    #[serde(default)]
    pub switch_state: Option<SwitchState>,
    #[serde(default)]
    pub switch_open_after_sec: Option<u32>,
    #[serde(default)]
    pub water_temp_c: Option<f64>,
}

/// Derived point in a cumulative pour schedule used by the brew timer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PourSchedulePoint {
    pub step_order: u8,
    pub start_sec: u32,
    pub interval_sec: u32,
    pub water_g: f64,
    pub cumulative_water_g: f64,
    #[serde(default)]
    pub agitate: bool,
    #[serde(default)]
    pub agitation_note: Option<String>,
    #[serde(default)]
    pub switch_state: Option<SwitchState>,
    #[serde(default)]
    pub switch_open_after_sec: Option<u32>,
    #[serde(default)]
    pub water_temp_c: Option<f64>,
}

/// Fixed pour-over brewing recipe.
///
/// `grinder` and `filter` are optional because users may swap them per cupping note.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub grinder: Option<String>,
    pub dripper: String,
    #[serde(default)]
    pub filter: Option<String>,
    #[serde(default)]
    pub brew_style: BrewStyle,
    #[serde(default)]
    pub ice_g: Option<f64>,
    #[serde(default)]
    pub is_switch_dripper: bool,
    #[serde(default)]
    pub grind: GrindSpec,
    #[serde(default)]
    pub water_temp_min_c: Option<f64>,
    #[serde(default)]
    pub water_temp_max_c: Option<f64>,
    pub ref_coffee_g: f64,
    #[serde(default)]
    pub ref_yield_g: Option<f64>,
    #[serde(default)]
    pub ref_yield_max_g: Option<f64>,
    #[serde(default)]
    pub total_time_min_sec: Option<u32>,
    #[serde(default)]
    pub total_time_max_sec: Option<u32>,
    pub pours: Vec<PourStep>,
    pub memo: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub is_deleted: bool,
}

/// Payload for creating a new [`Recipe`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateRecipeRequest {
    pub name: String,
    #[serde(default)]
    pub grinder: Option<String>,
    pub dripper: String,
    #[serde(default)]
    pub filter: Option<String>,
    #[serde(default)]
    pub brew_style: BrewStyle,
    #[serde(default)]
    pub ice_g: Option<f64>,
    #[serde(default)]
    pub is_switch_dripper: bool,
    #[serde(default)]
    pub grind: GrindSpec,
    #[serde(default)]
    pub water_temp_min_c: Option<f64>,
    #[serde(default)]
    pub water_temp_max_c: Option<f64>,
    pub ref_coffee_g: f64,
    #[serde(default)]
    pub ref_yield_g: Option<f64>,
    #[serde(default)]
    pub ref_yield_max_g: Option<f64>,
    #[serde(default)]
    pub total_time_min_sec: Option<u32>,
    #[serde(default)]
    pub total_time_max_sec: Option<u32>,
    pub pours: Vec<PourStep>,
    pub memo: Option<String>,
}

/// Payload for updating an existing [`Recipe`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateRecipeRequest {
    pub name: String,
    #[serde(default)]
    pub grinder: Option<String>,
    pub dripper: String,
    #[serde(default)]
    pub filter: Option<String>,
    #[serde(default)]
    pub brew_style: BrewStyle,
    #[serde(default)]
    pub ice_g: Option<f64>,
    #[serde(default)]
    pub is_switch_dripper: bool,
    #[serde(default)]
    pub grind: GrindSpec,
    #[serde(default)]
    pub water_temp_min_c: Option<f64>,
    #[serde(default)]
    pub water_temp_max_c: Option<f64>,
    pub ref_coffee_g: f64,
    #[serde(default)]
    pub ref_yield_g: Option<f64>,
    #[serde(default)]
    pub ref_yield_max_g: Option<f64>,
    #[serde(default)]
    pub total_time_min_sec: Option<u32>,
    #[serde(default)]
    pub total_time_max_sec: Option<u32>,
    pub pours: Vec<PourStep>,
    pub memo: Option<String>,
}

impl Recipe {
    /// Builds a validated new recipe with generated UUID and UTC timestamps.
    pub fn from_create_request(
        req: CreateRecipeRequest,
        now: DateTime<Utc>,
    ) -> Result<Self, CoreError> {
        let mut grind = req.grind;
        grind.normalize();
        let pours = req
            .pours
            .into_iter()
            .map(|mut step| {
                step.agitation_note = normalize_optional(step.agitation_note);
                if step.switch_state != Some(SwitchState::Closed) {
                    step.switch_open_after_sec = None;
                }
                step
            })
            .collect();

        let ice_g = if req.brew_style == BrewStyle::Iced {
            req.ice_g
        } else {
            None
        };

        let mut recipe = Self {
            id: Uuid::new_v4(),
            name: req.name.trim().to_string(),
            grinder: normalize_optional(req.grinder),
            dripper: req.dripper.trim().to_string(),
            filter: normalize_optional(req.filter),
            brew_style: req.brew_style,
            ice_g,
            is_switch_dripper: req.is_switch_dripper,
            grind,
            water_temp_min_c: req.water_temp_min_c,
            water_temp_max_c: req.water_temp_max_c,
            ref_coffee_g: req.ref_coffee_g,
            ref_yield_g: req.ref_yield_g,
            ref_yield_max_g: req.ref_yield_max_g,
            total_time_min_sec: req.total_time_min_sec,
            total_time_max_sec: req.total_time_max_sec,
            pours,
            memo: normalize_optional(req.memo),
            created_at: now,
            updated_at: now,
            is_deleted: false,
        };
        recipe.reconcile_timing_fields();
        recipe.validate()?;
        Ok(recipe)
    }

    /// Applies an update payload and validates the resulting recipe.
    pub fn apply_update(
        &mut self,
        req: UpdateRecipeRequest,
        now: DateTime<Utc>,
    ) -> Result<(), CoreError> {
        let mut candidate = self.clone();
        let mut grind = req.grind;
        grind.normalize();
        candidate.name = req.name.trim().to_string();
        candidate.grinder = normalize_optional(req.grinder);
        candidate.dripper = req.dripper.trim().to_string();
        candidate.filter = normalize_optional(req.filter);
        candidate.brew_style = req.brew_style;
        candidate.ice_g = if req.brew_style == BrewStyle::Iced {
            req.ice_g
        } else {
            None
        };
        candidate.is_switch_dripper = req.is_switch_dripper;
        candidate.grind = grind;
        candidate.water_temp_min_c = req.water_temp_min_c;
        candidate.water_temp_max_c = req.water_temp_max_c;
        candidate.ref_coffee_g = req.ref_coffee_g;
        candidate.ref_yield_g = req.ref_yield_g;
        candidate.ref_yield_max_g = req.ref_yield_max_g;
        candidate.total_time_min_sec = req.total_time_min_sec;
        candidate.total_time_max_sec = req.total_time_max_sec;
        candidate.pours = req
            .pours
            .into_iter()
            .map(|mut step| {
                step.agitation_note = normalize_optional(step.agitation_note);
                if step.switch_state != Some(SwitchState::Closed) {
                    step.switch_open_after_sec = None;
                }
                step
            })
            .collect();
        candidate.memo = normalize_optional(req.memo);
        candidate.updated_at = now;
        candidate.reconcile_timing_fields();
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    /// Reconciles pour intervals and total brew time bidirectionally:
    /// - If total time is omitted and the final step wait time is specified,
    ///   auto-fills `total_time_min_sec` with the sum of all step intervals.
    /// - If total time is specified and the final step wait time is `0` (empty),
    ///   auto-fills the final step wait time with `target_total - last_start`.
    fn reconcile_timing_fields(&mut self) {
        let Some((last, rest)) = self.pours.split_last_mut() else {
            return;
        };
        let pre_last_sum = rest
            .iter()
            .map(|s| s.interval_sec)
            .fold(0u32, u32::saturating_add);
        if self.total_time_min_sec.is_none()
            && self.total_time_max_sec.is_none()
            && last.interval_sec > 0
        {
            let total = pre_last_sum.saturating_add(last.interval_sec);
            if total > 0 {
                self.total_time_min_sec = Some(total);
            }
        } else if last.interval_sec == 0
            && let Some(target) = self.total_time_min_sec.or(self.total_time_max_sec)
            && target >= pre_last_sum
        {
            last.interval_sec = target - pre_last_sum;
        }
    }

    /// Validates all domain invariants for this recipe.
    pub fn validate(&self) -> Result<(), CoreError> {
        validate_non_empty("name", &self.name)?;
        validate_non_empty("dripper", &self.dripper)?;
        validate_positive("ref_coffee_g", self.ref_coffee_g)?;
        if let Some(ice) = self.ice_g {
            validate_positive("ice_g", ice)?;
        }
        if let Some(y) = self.ref_yield_g {
            validate_positive("ref_yield_g", y)?;
        }
        if let Some(y) = self.ref_yield_max_g {
            validate_positive("ref_yield_max_g", y)?;
        }
        if let (Some(min_y), Some(max_y)) = (self.ref_yield_g, self.ref_yield_max_g)
            && min_y > max_y
        {
            return Err(CoreError::InvalidRange {
                field: "ref_yield_g",
            });
        }
        if self.total_time_min_sec == Some(0) || self.total_time_max_sec == Some(0) {
            return Err(CoreError::NonPositiveValue {
                field: "total_time_sec",
                value: 0.0,
            });
        }
        if let (Some(min_s), Some(max_s)) = (self.total_time_min_sec, self.total_time_max_sec)
            && min_s > max_s
        {
            return Err(CoreError::InvalidRange {
                field: "total_time_sec",
            });
        }
        self.grind.validate()?;

        if let Some(t) = self.water_temp_min_c {
            validate_water_temp(t)?;
        }
        if let Some(t) = self.water_temp_max_c {
            validate_water_temp(t)?;
        }
        if let (Some(min_t), Some(max_t)) = (self.water_temp_min_c, self.water_temp_max_c)
            && min_t > max_t
        {
            return Err(CoreError::InvalidRange {
                field: "water_temp_c",
            });
        }

        if self.pours.is_empty() {
            return Err(CoreError::EmptyPours);
        }

        for (idx, step) in self.pours.iter().enumerate() {
            let expected_order =
                u8::try_from(idx + 1).map_err(|_| CoreError::InvalidPourOrder {
                    expected: u8::MAX,
                    actual: step.step_order,
                })?;
            if step.step_order != expected_order {
                return Err(CoreError::InvalidPourOrder {
                    expected: expected_order,
                    actual: step.step_order,
                });
            }
            validate_positive("pours.water_g", step.water_g)?;
            if let Some(t) = step.water_temp_c {
                validate_water_temp(t)?;
            }
        }

        if let Some(min_total) = self.total_time_min_sec.or(self.total_time_max_sec)
            && let Some((_, rest)) = self.pours.split_last()
            && !rest.is_empty()
        {
            let last_start = rest
                .iter()
                .map(|s| s.interval_sec)
                .fold(0u32, u32::saturating_add);
            if min_total < last_start {
                return Err(CoreError::InvalidTotalTime {
                    total_sec: min_total,
                    min_required_sec: last_start,
                });
            }
        }

        Ok(())
    }

    /// Total reference water weight across all pour steps (g).
    pub fn ref_total_water_g(&self) -> f64 {
        self.pours.iter().map(|step| step.water_g).sum()
    }

    /// Ice weight applied when the recipe is iced (0.0 for hot recipes or unset ice).
    pub fn effective_ice_g(&self) -> f64 {
        if self.brew_style == BrewStyle::Iced {
            self.ice_g.unwrap_or(0.0)
        } else {
            0.0
        }
    }

    /// Total reference liquid weight (`ref_total_water_g + effective_ice_g`).
    pub fn ref_total_liquid_g(&self) -> f64 {
        self.ref_total_water_g() + self.effective_ice_g()
    }

    /// Reference water(+ice)-to-coffee brew ratio (`ref_total_liquid_g / ref_coffee_g`).
    pub fn ref_ratio(&self) -> Option<f64> {
        if self.ref_coffee_g > 0.0 && self.ref_coffee_g.is_finite() {
            Some(self.ref_total_liquid_g() / self.ref_coffee_g)
        } else {
            None
        }
    }

    /// Human-readable reference brew ratio, e.g. `"1 : 15.0"`.
    pub fn ref_ratio_formatted(&self) -> String {
        format_ratio(self.ref_ratio())
    }

    /// Reference beverage yield-to-coffee ratio (`ref_yield_g / ref_coffee_g`).
    pub fn ref_yield_ratio(&self) -> Option<f64> {
        let y = self.ref_yield_g.or(self.ref_yield_max_g)?;
        if self.ref_coffee_g > 0.0 && self.ref_coffee_g.is_finite() && y > 0.0 {
            Some(y / self.ref_coffee_g)
        } else {
            None
        }
    }

    /// Human-readable reference yield range, e.g. `"200~220g"` or `"210g"`.
    pub fn ref_yield_range_formatted(&self) -> Option<String> {
        match (self.ref_yield_g, self.ref_yield_max_g) {
            (Some(a), Some(b)) if (a - b).abs() < 1e-6 => Some(format!("{}g", format_weight(a))),
            (Some(a), Some(b)) => Some(format!("{}~{}g", format_weight(a), format_weight(b))),
            (Some(a), None) | (None, Some(a)) => Some(format!("{}g", format_weight(a))),
            (None, None) => None,
        }
    }

    /// Human-readable reference yield ratio, e.g. `"1 : 12.5~13.8"` or `"1 : 13.1"`.
    pub fn ref_yield_ratio_formatted(&self) -> Option<String> {
        if self.ref_coffee_g <= 0.0 || !self.ref_coffee_g.is_finite() {
            return None;
        }
        match (self.ref_yield_g, self.ref_yield_max_g) {
            (Some(a), Some(b)) if (a - b).abs() >= 1e-6 => Some(format!(
                "1 : {:.1}~{:.1}",
                a / self.ref_coffee_g,
                b / self.ref_coffee_g
            )),
            (Some(y), _) | (None, Some(y)) if y > 0.0 => {
                Some(format_ratio(Some(y / self.ref_coffee_g)))
            }
            _ => None,
        }
    }

    /// Difference between actual yield and the target range (`0.0` when inside `[min, max]`).
    pub fn ref_yield_diff_g(&self, actual_yield_g: f64) -> Option<f64> {
        match (self.ref_yield_g, self.ref_yield_max_g) {
            (Some(lo), Some(hi)) => {
                if actual_yield_g < lo {
                    Some(actual_yield_g - lo)
                } else if actual_yield_g > hi {
                    Some(actual_yield_g - hi)
                } else {
                    Some(0.0)
                }
            }
            (Some(t), None) | (None, Some(t)) => Some(actual_yield_g - t),
            (None, None) => None,
        }
    }

    /// Human-readable water temperature range, e.g. `"90~93°C"` or `"92°C"`.
    pub fn temp_range_formatted(&self) -> Option<String> {
        match (self.water_temp_min_c, self.water_temp_max_c) {
            (Some(a), Some(b)) if (a - b).abs() < 1e-6 => Some(format!("{}°C", format_weight(a))),
            (Some(a), Some(b)) => Some(format!("{}~{}°C", format_weight(a), format_weight(b))),
            (Some(a), None) | (None, Some(a)) => Some(format!("{}°C", format_weight(a))),
            (None, None) => None,
        }
    }

    /// Human-readable total brew time, e.g. `"02:30"` or `"02:20~02:45"`.
    pub fn total_time_formatted(&self) -> Option<String> {
        use crate::cupping_note::format_duration_mmss;
        match (self.total_time_min_sec, self.total_time_max_sec) {
            (Some(a), Some(b)) if a == b => Some(format_duration_mmss(a)),
            (Some(a), Some(b)) => Some(format!(
                "{}~{}",
                format_duration_mmss(a),
                format_duration_mmss(b)
            )),
            (Some(a), None) | (None, Some(a)) => Some(format_duration_mmss(a)),
            (None, None) => None,
        }
    }

    /// Total duration computed from all pour intervals when the final step wait
    /// time is specified (`> 0`).
    pub fn intervals_total_sec(&self) -> Option<u32> {
        let last = self.pours.last()?;
        if last.interval_sec == 0 {
            return None;
        }
        let sum = self
            .pours
            .iter()
            .map(|step| step.interval_sec)
            .fold(0u32, u32::saturating_add);
        (sum > 0).then_some(sum)
    }

    /// Summary string for the recipe pour sequence.
    ///
    /// Example: `"4차 | 물: 45-60-60-75g | 간격: 45-45-45-45초"`.
    pub fn pour_summary(&self) -> String {
        let count = self.pours.len();
        let waters = self
            .pours
            .iter()
            .map(|step| format_weight(step.water_g))
            .collect::<Vec<_>>()
            .join("-");

        let mut interval_parts = Vec::new();
        if let Some((last, rest)) = self.pours.split_last() {
            for step in rest {
                interval_parts.push(step.interval_sec.to_string());
            }
            if last.interval_sec > 0 {
                interval_parts.push(last.interval_sec.to_string());
            }
        }
        let intervals = if interval_parts.is_empty() {
            "-".to_string()
        } else {
            format!("{}초", interval_parts.join("-"))
        };

        format!("{count}차 | 물: {waters}g | 간격: {intervals}")
    }

    /// Builds the cumulative pour timing and weight schedule for the brew timer.
    pub fn cumulative_water_schedule(&self) -> Vec<PourSchedulePoint> {
        let mut elapsed_sec = 0u32;
        let mut cumulative_water_g = 0.0;

        self.pours
            .iter()
            .map(|step| {
                let start_sec = elapsed_sec;
                elapsed_sec = elapsed_sec.saturating_add(step.interval_sec);
                cumulative_water_g += step.water_g;
                PourSchedulePoint {
                    step_order: step.step_order,
                    start_sec,
                    interval_sec: step.interval_sec,
                    water_g: step.water_g,
                    cumulative_water_g,
                    agitate: step.agitate,
                    agitation_note: step.agitation_note.clone(),
                    switch_state: step.switch_state,
                    switch_open_after_sec: step.switch_open_after_sec,
                    water_temp_c: step.water_temp_c,
                }
            })
            .collect()
    }

    /// Marks the recipe as soft-deleted using the provided UTC timestamp.
    pub fn soft_delete(&mut self, now: DateTime<Utc>) {
        self.is_deleted = true;
        self.updated_at = now;
    }
}

pub(crate) fn validate_non_empty(field: &'static str, value: &str) -> Result<(), CoreError> {
    if value.trim().is_empty() {
        Err(CoreError::EmptyField { field })
    } else {
        Ok(())
    }
}

pub(crate) fn validate_positive(field: &'static str, value: f64) -> Result<(), CoreError> {
    if !value.is_finite() || value <= 0.0 {
        Err(CoreError::NonPositiveValue { field, value })
    } else {
        Ok(())
    }
}

pub(crate) fn validate_water_temp(value: f64) -> Result<(), CoreError> {
    if !value.is_finite() || !(0.0..=100.0).contains(&value) {
        Err(CoreError::InvalidWaterTemperature { value })
    } else {
        Ok(())
    }
}

pub(crate) fn normalize_optional(value: Option<String>) -> Option<String> {
    value.and_then(|raw| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

pub(crate) fn format_weight(value: f64) -> String {
    if (value - value.round()).abs() < 1e-6 {
        format!("{:.0}", value.round())
    } else {
        format!("{value:.1}")
    }
}

pub(crate) fn format_ratio(ratio: Option<f64>) -> String {
    match ratio {
        Some(r) if r.is_finite() => format!("1 : {r:.1}"),
        _ => "-".to_string(),
    }
}
