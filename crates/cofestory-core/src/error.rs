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

    #[error("First pour step interval_sec must be 0 (got {actual}).")]
    InvalidFirstPourInterval { actual: u32 },

    #[error("Water temperature must be between 0.0 and 100.0 °C (got {value}).")]
    InvalidWaterTemperature { value: f64 },

    #[error("Cupping score '{field}' must be between 1.0 and 5.0 (got {value}).")]
    InvalidScore { field: &'static str, value: f64 },

    #[error("Invalid roast level value: '{value}'.")]
    InvalidRoastLevel { value: String },
}
