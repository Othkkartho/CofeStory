use thiserror::Error;

/// Domain validation errors produced by `cofestory-core`.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum CoreError {
    #[error("Field '{field}' must not be empty.")]
    EmptyField { field: &'static str },

    #[error("Field '{field}' must be a positive finite number (got {value}).")]
    NonPositiveValue { field: &'static str, value: f64 },

    #[error("Recipe must contain at least one pour step.")]
    EmptyPours,

    #[error("Pour step order mismatch: expected {expected}, got {actual}.")]
    InvalidPourOrder { expected: u8, actual: u8 },

    #[error(
        "Total brew time ({total_sec}s) cannot be shorter than the last pour start time ({min_required_sec}s)."
    )]
    InvalidTotalTime {
        total_sec: u32,
        min_required_sec: u32,
    },

    #[error("Water temperature must be between 0.0 and 100.0 °C (got {value}).")]
    InvalidWaterTemperature { value: f64 },

    #[error("Invalid range for '{field}': minimum must be less than or equal to maximum.")]
    InvalidRange { field: &'static str },

    #[error("Cupping score '{field}' must be between 1.0 and 5.0 (got {value}).")]
    InvalidScore { field: &'static str, value: f64 },

    #[error("Overall cupping score must be between 0.0 and 100.0 (got {value}).")]
    InvalidOverallScore { value: f64 },

    #[error("TDS concentration must be between 0.0 and 100.0% (exclusive of 0, got {value}).")]
    InvalidTdsPercent { value: f64 },

    #[error("CoE score '{field}' must be between 0.0 and 8.0 (got {value}).")]
    InvalidCoeScore { field: &'static str, value: f64 },

    #[error("Invalid score system value: '{value}'.")]
    InvalidScoreSystem { value: String },

    #[error("Invalid roast level value: '{value}'.")]
    InvalidRoastLevel { value: String },

    #[error("Invalid equipment kind value: '{value}'.")]
    InvalidEquipmentKind { value: String },

    #[error("Invalid equipment shape value for '{field}': '{value}'.")]
    InvalidEquipmentShape { field: &'static str, value: String },

    #[error("Invalid bean type value: '{value}'.")]
    InvalidBeanType { value: String },

    #[error("Invalid brew style value: '{value}'.")]
    InvalidBrewStyle { value: String },

    #[error("Invalid recipe category value: '{value}'.")]
    InvalidRecipeCategory { value: String },

    #[error("Invalid additive timing value: '{value}'.")]
    InvalidAdditiveTiming { value: String },

    #[error("Invalid pour method value: '{value}'.")]
    InvalidPourMethod { value: String },

    #[error("Invalid water recommendation kind value: '{value}'.")]
    InvalidWaterRecommendationKind { value: String },

    #[error("Blend component percentages must sum to 100% (got {total:.1}%).")]
    InvalidBlendRatio { total: f64 },

    #[error("Invalid note sort value: '{value}'.")]
    InvalidNoteSort { value: String },

    #[error("Invalid sync trigger mode value: '{value}'.")]
    InvalidSyncTriggerMode { value: String },

    #[error("Invalid database import mode value: '{value}'.")]
    InvalidImportMode { value: String },

    #[error(
        "Unsupported backup snapshot schema version: {version} (supported: 1..={max_supported})."
    )]
    UnsupportedSnapshotSchema { version: u32, max_supported: u32 },

    #[error("Cupping note '{note_id}' references missing recipe '{recipe_id}'.")]
    OrphanCuppingNote {
        note_id: uuid::Uuid,
        recipe_id: uuid::Uuid,
    },

    #[error("Bean rating '{field}' must be between 0.5 and 5.0 in 0.5 steps (got {value}).")]
    InvalidBeanRating { field: &'static str, value: f64 },

    #[error("Invalid date format for '{field}' (expected YYYY-MM-DD, got '{value}').")]
    InvalidDateFormat { field: &'static str, value: String },

    #[error("Invalid AI provider value: '{value}'.")]
    InvalidAiProvider { value: String },

    #[error("Invalid AI URL value: '{value}'.")]
    InvalidAiUrl { value: String },

    #[error("Invalid local MCP port: {port} (must be between 1024 and 65535).")]
    InvalidLocalMcpPort { port: u16 },

    #[error("Invalid grinder click calibration: {reason}")]
    InvalidGrinderCalibration { reason: String },

    #[error("Invalid AI thinking level value: '{value}'.")]
    InvalidAiThinkingLevel { value: String },

    #[error("Invalid AI attachment: {reason}")]
    InvalidAiAttachment { reason: String },
}
