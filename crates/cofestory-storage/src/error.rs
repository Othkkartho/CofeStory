use thiserror::Error;
use uuid::Uuid;

/// Storage and cloud-sync errors returned by `cofestory-storage`.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("Domain validation error: {0}")]
    Core(#[from] cofestory_core::CoreError),

    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Migration error: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Filesystem error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Cloud storage error: {0}")]
    Cloud(#[source] Box<opendal::Error>),

    #[error("Recipe not found: {0}")]
    RecipeNotFound(Uuid),

    #[error("Cupping note not found: {0}")]
    NoteNotFound(Uuid),

    #[error("Equipment item not found: {0}")]
    EquipmentNotFound(Uuid),

    #[error("Bean not found: {0}")]
    BeanNotFound(Uuid),

    #[error("Roastery not found: {0}")]
    RoasteryNotFound(Uuid),

    #[error("Roastery already exists: {0}")]
    DuplicateRoastery(String),

    #[error("API quota exceeded (HTTP {status}): {message}")]
    QuotaExceeded { status: u16, message: String },

    #[error("Cloud sync is paused for {date} due to quota error (HTTP {status}): {message}")]
    QuotaPausedForToday {
        date: String,
        status: u16,
        message: String,
    },

    #[error("Explicit acknowledgment of potential API cost is required to re-enable sync today.")]
    QuotaOverrideNotAcknowledged,

    #[error("Google Drive OAuth Client ID and Client Secret are not configured.")]
    OAuthNotConfigured,

    #[error("Google Drive is not connected yet. Please connect in Settings.")]
    OAuthNotConnected,

    #[error("Google Drive OAuth failed: {0}")]
    OAuthFailed(String),

    #[error("Secret storage error: {0}")]
    SecretStore(String),

    #[error("HTTP request error: {0}")]
    Http(String),

    #[error("AI error: {0}")]
    Ai(String),

    #[error("AI read-only mode is enabled: {0}")]
    AiReadOnly(String),

    #[error("Corrupted stored data for field '{field}': {message}")]
    DataCorruption {
        field: &'static str,
        message: String,
    },
}

impl From<opendal::Error> for StorageError {
    fn from(err: opendal::Error) -> Self {
        Self::Cloud(Box::new(err))
    }
}
