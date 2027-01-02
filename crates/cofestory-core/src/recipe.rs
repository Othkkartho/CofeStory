use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::cupping_note::format_duration_mmss;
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

/// Beverage category of a recipe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecipeCategory {
    #[default]
    Filter,
    Variation,
}

impl RecipeCategory {
    pub const fn all() -> [Self; 2] {
        [Self::Filter, Self::Variation]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Filter => "filter",
            Self::Variation => "variation",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Filter => "브루잉",
            Self::Variation => "바리에이션",
        }
    }
}

impl fmt::Display for RecipeCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for RecipeCategory {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "filter" | "브루잉" => Ok(Self::Filter),
            "variation" | "바리에이션" => Ok(Self::Variation),
            other => Err(CoreError::InvalidRecipeCategory {
                value: other.to_string(),
            }),
        }
    }
}

/// When an additive goes into the beverage, relative to brewing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdditiveTiming {
    BeforeBrew,
    #[default]
    AfterBrew,
}

impl AdditiveTiming {
    pub const fn all() -> [Self; 2] {
        [Self::BeforeBrew, Self::AfterBrew]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BeforeBrew => "before_brew",
            Self::AfterBrew => "after_brew",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::BeforeBrew => "추출 전",
            Self::AfterBrew => "추출 후",
        }
    }
}

impl fmt::Display for AdditiveTiming {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AdditiveTiming {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "before_brew" | "추출 전" => Ok(Self::BeforeBrew),
            "after_brew" | "추출 후" => Ok(Self::AfterBrew),
            other => Err(CoreError::InvalidAdditiveTiming {
                value: other.to_string(),
            }),
        }
    }
}

fn default_additive_unit() -> String {
    "g".to_string()
}

/// Extra ingredient (milk, syrup, tonic, ...) used by a variation beverage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeAdditive {
    pub name: String,
    pub amount: f64,
    #[serde(default = "default_additive_unit")]
    pub unit: String,
    #[serde(default)]
    pub temp_c: Option<f64>,
    #[serde(default)]
    pub timing: AdditiveTiming,
    #[serde(default)]
    pub note: Option<String>,
}

impl RecipeAdditive {
    /// Trims text fields and falls back to grams when the unit is blank.
    pub fn normalize(&mut self) {
        self.name = self.name.trim().to_string();
        self.unit = self.unit.trim().to_string();
        if self.unit.is_empty() {
            self.unit = default_additive_unit();
        }
        self.note = normalize_optional(self.note.take());
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        validate_non_empty("additives.name", &self.name)?;
        validate_positive("additives.amount", self.amount)?;
        if let Some(t) = self.temp_c {
            validate_water_temp(t)?;
        }
        Ok(())
    }

    /// Compact display label, e.g. `"우유 120ml (60°C · 스팀)"`.
    pub fn formatted(&self) -> String {
        let base = format!("{} {}{}", self.name, self.amount, self.unit);
        let details: Vec<String> = self
            .temp_c
            .map(|t| format!("{}°C", format_weight(t)))
            .into_iter()
            .chain(self.note.clone())
            .collect();
        if details.is_empty() {
            base
        } else {
            format!("{base} ({})", details.join(" · "))
        }
    }
}

/// Normalizes additives and promotes the category to `Variation` when any are present.
fn normalize_additives(
    category: RecipeCategory,
    mut additives: Vec<RecipeAdditive>,
) -> (RecipeCategory, Vec<RecipeAdditive>) {
    additives.iter_mut().for_each(RecipeAdditive::normalize);
    let category = if additives.is_empty() {
        category
    } else {
        RecipeCategory::Variation
    };
    (category, additives)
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

/// Pouring pattern style for a single pour step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PourMethod {
    Center,
    Circle,
}

impl PourMethod {
    pub const fn all() -> [Self; 2] {
        [Self::Center, Self::Circle]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::Circle => "circle",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Center => "센터푸어",
            Self::Circle => "서클푸어",
        }
    }
}

impl fmt::Display for PourMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for PourMethod {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "center" | "center_pour" | "센터푸어" => Ok(Self::Center),
            "circle" | "circle_pour" | "서클푸어" => Ok(Self::Circle),
            other => Err(CoreError::InvalidPourMethod {
                value: other.to_string(),
            }),
        }
    }
}

/// Kind of recommended brewing water specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaterRecommendationKind {
    Ppm,
    Blend,
}

impl WaterRecommendationKind {
    pub const fn all() -> [Self; 2] {
        [Self::Ppm, Self::Blend]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ppm => "ppm",
            Self::Blend => "blend",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Ppm => "PPM (경도)",
            Self::Blend => "생수 블렌드",
        }
    }
}

impl fmt::Display for WaterRecommendationKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for WaterRecommendationKind {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "ppm" => Ok(Self::Ppm),
            "blend" | "water_blend" | "bottled_blend" => Ok(Self::Blend),
            other => Err(CoreError::InvalidWaterRecommendationKind {
                value: other.to_string(),
            }),
        }
    }
}

/// Optional recommended brewing water (either target PPM or free-form bottled water blend).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaterRecommendation {
    pub kind: WaterRecommendationKind,
    pub value: String,
}

impl WaterRecommendation {
    pub fn normalize(mut self) -> Option<Self> {
        self.value = self.value.trim().to_string();
        if self.value.is_empty() {
            None
        } else {
            Some(self)
        }
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        validate_non_empty("water_recommendation.value", &self.value)
    }

    pub fn formatted(&self) -> String {
        let trimmed = self.value.trim();
        match self.kind {
            WaterRecommendationKind::Ppm => {
                if trimmed.to_ascii_lowercase().contains("ppm") {
                    trimmed.to_string()
                } else {
                    format!("{trimmed} ppm")
                }
            }
            WaterRecommendationKind::Blend => trimmed.to_string(),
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
    #[serde(default)]
    pub flow_rate_g_per_sec: Option<f64>,
    #[serde(default)]
    pub pour_method: Option<PourMethod>,
}

impl PourStep {
    /// Duration (seconds) spent actively pouring this step based on `flow_rate_g_per_sec`.
    pub fn pour_duration_sec(&self) -> Option<u32> {
        let rate = self.flow_rate_g_per_sec?;
        if !rate.is_finite() || rate <= 0.0 || !self.water_g.is_finite() || self.water_g <= 0.0 {
            return None;
        }
        let secs = (self.water_g / rate).round();
        if !secs.is_finite() || secs <= 0.0 {
            return Some(1);
        }
        Some((secs as u32).max(1))
    }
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
    #[serde(default)]
    pub flow_rate_g_per_sec: Option<f64>,
    #[serde(default)]
    pub pour_method: Option<PourMethod>,
    #[serde(default)]
    pub pour_duration_sec: Option<u32>,
    #[serde(default)]
    pub wait_duration_sec: Option<u32>,
}

/// Active drip phase rendered by the brew timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrewPhase {
    /// Actively pouring water (when step flow rate is defined).
    Pour,
    /// Waiting / drawdown after pouring (when step flow rate is defined).
    Wait,
    /// Combined step when flow rate is not specified.
    Step,
}

impl BrewPhase {
    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::Pour => "푸어",
            Self::Wait => "대기",
            Self::Step => "추출",
        }
    }
}

/// A single contiguous drip segment on row 1 of the synchronized brew timer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrewPhaseSegment {
    pub step_order: u8,
    pub phase: BrewPhase,
    pub start_sec: u32,
    pub end_sec: u32,
    pub water_g: f64,
    pub cumulative_water_g: f64,
    pub pour_method: Option<PourMethod>,
    pub flow_rate_g_per_sec: Option<f64>,
    pub water_temp_c: Option<f64>,
    pub agitate: bool,
    pub agitation_note: Option<String>,
}

impl BrewPhaseSegment {
    pub const fn duration_sec(&self) -> u32 {
        self.end_sec.saturating_sub(self.start_sec)
    }
}

/// A single contiguous switch valve state span on row 2 of the brew timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchInterval {
    pub state: SwitchState,
    pub start_sec: u32,
    pub end_sec: u32,
}

impl SwitchInterval {
    pub const fn duration_sec(&self) -> u32 {
        self.end_sec.saturating_sub(self.start_sec)
    }
}

/// A switch state change timestamp used for timer countdown alerts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchTransitionEvent {
    pub at_sec: u32,
    pub to_state: SwitchState,
}

/// Countdown alert triggered within `lead_sec` seconds before a switch transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchPreAlert {
    pub target_state: SwitchState,
    pub at_sec: u32,
    pub seconds_remaining: u32,
}

/// Complete synchronized 2-track timer plan derived from a [`Recipe`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrewTimerPlan {
    pub total_duration_sec: u32,
    pub has_flow_rates: bool,
    pub is_switch_dripper: bool,
    pub segments: Vec<BrewPhaseSegment>,
    pub switch_intervals: Vec<SwitchInterval>,
    pub switch_events: Vec<SwitchTransitionEvent>,
}

/// Event category of a [`TimerAxisTick`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerTickKind {
    Start,
    PourEnd,
    StepStart,
    SwitchTransition,
    End,
}

impl TimerTickKind {
    /// Rank used when several events share one timestamp (lower wins).
    const fn merge_rank(self) -> u8 {
        match self {
            Self::Start | Self::End => 0,
            Self::StepStart => 1,
            Self::SwitchTransition => 2,
            Self::PourEnd => 3,
        }
    }
}

/// A labeled timestamp on the brew timer axis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimerAxisTick {
    pub sec: u32,
    /// Horizontal position in percent of the total duration (`0.0..=100.0`).
    pub pct: f64,
    pub kind: TimerTickKind,
    pub time_label: String,
    pub short_label: String,
    pub detail_label: String,
    /// Zero-based label row that keeps neighboring labels from overlapping.
    pub lane: u8,
}

/// Brew timer axis ticks with label lanes assigned.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimerAxisLayout {
    pub ticks: Vec<TimerAxisTick>,
    pub lane_count: u8,
    /// Minimum axis width needed to keep labels legible, or `0` if any width works.
    pub recommended_min_width_px: u32,
}

/// Maximum number of label lanes on the brew timer axis.
const AXIS_LANES: usize = 3;
/// Approximate rendered width of one axis label.
const AXIS_LABEL_WIDTH_PX: f64 = 54.0;
/// Axis widths up to this size fit every supported screen without scrolling.
const AXIS_BASE_WIDTH_PX: u32 = 320;
const AXIS_MAX_WIDTH_PX: u32 = 1200;

impl BrewTimerPlan {
    /// Builds axis ticks and assigns label lanes so that labels in the same lane stay at least
    /// `min_gap_pct` apart whenever the available lanes allow it.
    pub fn build_axis_layout(&self, min_gap_pct: f64) -> TimerAxisLayout {
        let mut ticks = self.collect_axis_ticks();
        let lane_count = self.assign_axis_lanes(&mut ticks, min_gap_pct);
        TimerAxisLayout {
            recommended_min_width_px: recommended_axis_width_px(&ticks),
            ticks,
            lane_count,
        }
    }

    /// Collects axis events in ascending time order, merging those that share a timestamp.
    fn collect_axis_ticks(&self) -> Vec<TimerAxisTick> {
        let total = self.total_duration_sec.max(1);
        let inside = |sec: u32| 0 < sec && sec < total;
        let tick = |sec: u32, kind, short_label: String, detail: String| {
            let time_label = format_duration_mmss(sec);
            TimerAxisTick {
                sec,
                pct: f64::from(sec) / f64::from(total) * 100.0,
                kind,
                detail_label: format!("{detail} {time_label}"),
                time_label,
                short_label,
                lane: 0,
            }
        };

        let mut raw = vec![tick(
            0,
            TimerTickKind::Start,
            "시작".to_string(),
            "시작".to_string(),
        )];
        for seg in &self.segments {
            let step = seg.step_order;
            if seg.phase == BrewPhase::Pour && inside(seg.end_sec) {
                raw.push(tick(
                    seg.end_sec,
                    TimerTickKind::PourEnd,
                    format!("{step}차 완료"),
                    format!("{step}차 푸어 완료"),
                ));
            }
            if step >= 2 && seg.phase != BrewPhase::Wait && inside(seg.start_sec) {
                let mut label = format!("{step}차 시작");
                let detail = label.clone();
                if self.is_switch_dripper
                    && let Some(ev) = self
                        .switch_events
                        .iter()
                        .find(|ev| ev.at_sec == seg.start_sec)
                {
                    label = format!("{step}차·{}", ev.to_state.label_ko());
                }
                raw.push(tick(seg.start_sec, TimerTickKind::StepStart, label, detail));
            }
        }
        if self.is_switch_dripper {
            for ev in self.switch_events.iter().filter(|ev| inside(ev.at_sec)) {
                let state = ev.to_state.label_ko();
                raw.push(tick(
                    ev.at_sec,
                    TimerTickKind::SwitchTransition,
                    format!("밸브 {state}"),
                    format!("스위치 {state}"),
                ));
            }
        }
        raw.push(tick(
            total,
            TimerTickKind::End,
            "목표".to_string(),
            "목표 완료".to_string(),
        ));

        raw.sort_by_key(|t| (t.sec, t.kind.merge_rank()));
        let mut ticks: Vec<TimerAxisTick> = Vec::with_capacity(raw.len());
        for next in raw {
            match ticks.last_mut() {
                Some(last) if last.sec == next.sec => {
                    last.detail_label.push_str(" · ");
                    last.detail_label.push_str(&next.detail_label);
                }
                _ => ticks.push(next),
            }
        }
        ticks
    }

    /// Assigns a lane to every tick (sorted by `pct`) and returns the number of lanes used.
    fn assign_axis_lanes(&self, ticks: &mut [TimerAxisTick], min_gap_pct: f64) -> u8 {
        let staggered = self.has_flow_rates || !self.switch_events.is_empty();
        let mut last_pct: [Option<f64>; AXIS_LANES] = [None; AXIS_LANES];

        for tick in ticks.iter_mut() {
            let preferred = match tick.kind {
                TimerTickKind::PourEnd | TimerTickKind::SwitchTransition if staggered => 1,
                _ => 0,
            };
            // An empty lane has an infinite gap, so it always fits.
            let gap = |lane: usize| last_pct[lane].map_or(f64::INFINITY, |last| tick.pct - last);
            let candidates = || (preferred..AXIS_LANES).chain(0..preferred);
            let lane = candidates()
                .find(|&lane| gap(lane) >= min_gap_pct)
                .or_else(|| candidates().max_by(|&a, &b| gap(a).total_cmp(&gap(b))))
                .unwrap_or(preferred);
            last_pct[lane] = Some(tick.pct);
            tick.lane = lane as u8;
        }

        // Renumber the lanes in use so that they are contiguous.
        let mut compact = [0u8; AXIS_LANES];
        let mut lane_count = 0u8;
        for (slot, last) in compact.iter_mut().zip(&last_pct) {
            if last.is_some() {
                *slot = lane_count;
                lane_count += 1;
            }
        }
        for tick in ticks.iter_mut() {
            tick.lane = compact[usize::from(tick.lane)];
        }
        lane_count
    }

    pub fn current_segment(&self, elapsed_sec: u32) -> Option<&BrewPhaseSegment> {
        if self.segments.is_empty() {
            return None;
        }
        self.segments
            .iter()
            .find(|s| elapsed_sec >= s.start_sec && elapsed_sec < s.end_sec)
            .or_else(|| self.segments.last())
    }

    pub fn next_segment(&self, elapsed_sec: u32) -> Option<&BrewPhaseSegment> {
        let idx = self
            .segments
            .iter()
            .position(|s| elapsed_sec >= s.start_sec && elapsed_sec < s.end_sec)?;
        self.segments.get(idx + 1)
    }

    pub fn current_switch_state(&self, elapsed_sec: u32) -> Option<SwitchState> {
        if !self.is_switch_dripper || self.switch_intervals.is_empty() {
            return None;
        }
        self.switch_intervals
            .iter()
            .find(|i| elapsed_sec >= i.start_sec && elapsed_sec < i.end_sec)
            .or_else(|| self.switch_intervals.last())
            .map(|i| i.state)
    }

    pub fn upcoming_switch_alert(&self, elapsed_sec: u32, lead_sec: u32) -> Option<SwitchPreAlert> {
        if !self.is_switch_dripper {
            return None;
        }
        self.switch_events
            .iter()
            .find(|ev| ev.at_sec > elapsed_sec && ev.at_sec - elapsed_sec <= lead_sec)
            .map(|ev| SwitchPreAlert {
                target_state: ev.to_state,
                at_sec: ev.at_sec,
                seconds_remaining: ev.at_sec - elapsed_sec,
            })
    }
}

/// Axis width at which the closest pair of same-lane labels no longer overlaps.
fn recommended_axis_width_px(ticks: &[TimerAxisTick]) -> u32 {
    let min_gap_pct = (0..AXIS_LANES)
        .flat_map(|lane| {
            let pcts: Vec<f64> = ticks
                .iter()
                .filter(|t| usize::from(t.lane) == lane)
                .map(|t| t.pct)
                .collect();
            pcts.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>()
        })
        .filter(|gap| *gap > 0.0)
        .min_by(f64::total_cmp);

    let Some(gap) = min_gap_pct else {
        return 0;
    };
    let width = (AXIS_LABEL_WIDTH_PX / (gap / 100.0)).ceil() as u32;
    if width <= AXIS_BASE_WIDTH_PX {
        0
    } else {
        width.min(AXIS_MAX_WIDTH_PX)
    }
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
    pub recipe_category: RecipeCategory,
    #[serde(default)]
    pub additives: Vec<RecipeAdditive>,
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
    /// Short single-line summary shown on recipe list cards (distinct from unlimited `memo`).
    #[serde(default)]
    pub description: Option<String>,
    /// Optional water recommendation (PPM or bottled water blend string).
    #[serde(default)]
    pub water_recommendation: Option<WaterRecommendation>,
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
    pub recipe_category: RecipeCategory,
    #[serde(default)]
    pub additives: Vec<RecipeAdditive>,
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
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub water_recommendation: Option<WaterRecommendation>,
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
    pub recipe_category: RecipeCategory,
    #[serde(default)]
    pub additives: Vec<RecipeAdditive>,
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
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub water_recommendation: Option<WaterRecommendation>,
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

        let (recipe_category, additives) = normalize_additives(req.recipe_category, req.additives);

        let mut recipe = Self {
            id: Uuid::new_v4(),
            name: req.name.trim().to_string(),
            grinder: normalize_optional(req.grinder),
            dripper: req.dripper.trim().to_string(),
            filter: normalize_optional(req.filter),
            brew_style: req.brew_style,
            recipe_category,
            additives,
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
            description: normalize_single_line(req.description),
            water_recommendation: req.water_recommendation.and_then(|w| w.normalize()),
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
        (candidate.recipe_category, candidate.additives) =
            normalize_additives(req.recipe_category, req.additives);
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
        candidate.description = normalize_single_line(req.description);
        candidate.water_recommendation = req.water_recommendation.and_then(|w| w.normalize());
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
            if let Some(rate) = step.flow_rate_g_per_sec {
                validate_positive("pours.flow_rate_g_per_sec", rate)?;
            }
        }
        if let Some(ref wr) = self.water_recommendation {
            wr.validate()?;
        }
        for additive in &self.additives {
            additive.validate()?;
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

    /// Returns true for variation beverages (explicit category or any additive).
    pub fn is_variation(&self) -> bool {
        self.recipe_category == RecipeCategory::Variation || !self.additives.is_empty()
    }

    /// Additives prepared before brewing starts.
    pub fn before_brew_additives(&self) -> Vec<&RecipeAdditive> {
        self.additives_with_timing(AdditiveTiming::BeforeBrew)
    }

    /// Additives combined after brewing finishes.
    pub fn after_brew_additives(&self) -> Vec<&RecipeAdditive> {
        self.additives_with_timing(AdditiveTiming::AfterBrew)
    }

    fn additives_with_timing(&self, timing: AdditiveTiming) -> Vec<&RecipeAdditive> {
        self.additives
            .iter()
            .filter(|a| a.timing == timing)
            .collect()
    }

    /// Comma-separated additive labels, or `None` when the recipe has no additives.
    pub fn additives_summary(&self) -> Option<String> {
        if self.additives.is_empty() {
            return None;
        }
        let labels: Vec<String> = self
            .additives
            .iter()
            .map(RecipeAdditive::formatted)
            .collect();
        Some(labels.join(", "))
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
                let pour_duration_sec = step.pour_duration_sec();
                let wait_duration_sec = match (pour_duration_sec, step.interval_sec) {
                    (Some(pour_s), interval) if interval > 0 => {
                        Some(interval.saturating_sub(pour_s))
                    }
                    _ => None,
                };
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
                    flow_rate_g_per_sec: step.flow_rate_g_per_sec,
                    pour_method: step.pour_method,
                    pour_duration_sec,
                    wait_duration_sec,
                }
            })
            .collect()
    }

    /// Builds a synchronized 2-track timer plan (Row 1: drip Pour/Wait, Row 2: switch Open/Closed).
    pub fn build_timer_plan(&self) -> BrewTimerPlan {
        let schedule = self.cumulative_water_schedule();
        let has_flow_rates = schedule.iter().any(|p| p.pour_duration_sec.is_some());
        let mut segments = Vec::new();
        let mut raw_switches: Vec<SwitchInterval> = Vec::new();
        let total_len = schedule.len();
        let mut max_end = 0u32;

        for (idx, pt) in schedule.iter().enumerate() {
            let is_last = idx + 1 == total_len;
            let slot_end = if pt.interval_sec > 0 {
                pt.start_sec.saturating_add(pt.interval_sec)
            } else if is_last {
                let target = self.total_time_min_sec.or(self.total_time_max_sec);
                let min_pour = pt.pour_duration_sec.unwrap_or(0);
                match target {
                    Some(t) if t > pt.start_sec => t,
                    _ if min_pour > 0 => pt.start_sec.saturating_add(min_pour),
                    _ => pt.start_sec.saturating_add(45),
                }
            } else {
                pt.start_sec
            };
            let end_sec = slot_end.max(pt.start_sec);
            max_end = max_end.max(end_sec);

            if let Some(pour_dur) = pt.pour_duration_sec {
                let raw_pour_end = pt.start_sec.saturating_add(pour_dur);
                let pour_end = if end_sec > pt.start_sec {
                    raw_pour_end.min(end_sec)
                } else {
                    raw_pour_end
                };
                max_end = max_end.max(pour_end);
                segments.push(BrewPhaseSegment {
                    step_order: pt.step_order,
                    phase: BrewPhase::Pour,
                    start_sec: pt.start_sec,
                    end_sec: pour_end,
                    water_g: pt.water_g,
                    cumulative_water_g: pt.cumulative_water_g,
                    pour_method: pt.pour_method,
                    flow_rate_g_per_sec: pt.flow_rate_g_per_sec,
                    water_temp_c: pt.water_temp_c,
                    agitate: pt.agitate,
                    agitation_note: pt.agitation_note.clone(),
                });
                if end_sec > pour_end {
                    segments.push(BrewPhaseSegment {
                        step_order: pt.step_order,
                        phase: BrewPhase::Wait,
                        start_sec: pour_end,
                        end_sec,
                        water_g: pt.water_g,
                        cumulative_water_g: pt.cumulative_water_g,
                        pour_method: None,
                        flow_rate_g_per_sec: None,
                        water_temp_c: pt.water_temp_c,
                        agitate: pt.agitate,
                        agitation_note: pt.agitation_note.clone(),
                    });
                }
            } else {
                segments.push(BrewPhaseSegment {
                    step_order: pt.step_order,
                    phase: BrewPhase::Step,
                    start_sec: pt.start_sec,
                    end_sec,
                    water_g: pt.water_g,
                    cumulative_water_g: pt.cumulative_water_g,
                    pour_method: pt.pour_method,
                    flow_rate_g_per_sec: pt.flow_rate_g_per_sec,
                    water_temp_c: pt.water_temp_c,
                    agitate: pt.agitate,
                    agitation_note: pt.agitation_note.clone(),
                });
            }

            if self.is_switch_dripper && end_sec > pt.start_sec {
                match (pt.switch_state, pt.switch_open_after_sec) {
                    (Some(SwitchState::Closed), Some(open_after)) => {
                        let open_at = pt.start_sec.saturating_add(open_after).min(end_sec);
                        if open_at > pt.start_sec {
                            raw_switches.push(SwitchInterval {
                                state: SwitchState::Closed,
                                start_sec: pt.start_sec,
                                end_sec: open_at,
                            });
                        }
                        if end_sec > open_at {
                            raw_switches.push(SwitchInterval {
                                state: SwitchState::Open,
                                start_sec: open_at,
                                end_sec,
                            });
                        }
                    }
                    (Some(SwitchState::Closed), None) => {
                        raw_switches.push(SwitchInterval {
                            state: SwitchState::Closed,
                            start_sec: pt.start_sec,
                            end_sec,
                        });
                    }
                    _ => {
                        raw_switches.push(SwitchInterval {
                            state: SwitchState::Open,
                            start_sec: pt.start_sec,
                            end_sec,
                        });
                    }
                }
            }
        }

        let mut switch_intervals: Vec<SwitchInterval> = Vec::new();
        for span in raw_switches {
            if let Some(last) = switch_intervals.last_mut()
                && last.state == span.state
                && last.end_sec == span.start_sec
            {
                last.end_sec = span.end_sec;
            } else {
                switch_intervals.push(span);
            }
        }

        let mut switch_events = Vec::new();
        for pair in switch_intervals.windows(2) {
            if pair[0].state != pair[1].state {
                switch_events.push(SwitchTransitionEvent {
                    at_sec: pair[1].start_sec,
                    to_state: pair[1].state,
                });
            }
        }

        BrewTimerPlan {
            total_duration_sec: max_end,
            has_flow_rates,
            is_switch_dripper: self.is_switch_dripper,
            segments,
            switch_intervals,
            switch_events,
        }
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

pub(crate) fn normalize_single_line(value: Option<String>) -> Option<String> {
    value.and_then(|raw| {
        let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if collapsed.is_empty() {
            None
        } else {
            Some(collapsed)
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
