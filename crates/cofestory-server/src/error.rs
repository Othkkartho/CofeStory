use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use cofestory_storage::StorageError;
use serde::Serialize;

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
}

/// HTTP error wrapper converting domain/storage errors into structured JSON responses.
#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }
}

impl From<StorageError> for ApiError {
    fn from(err: StorageError) -> Self {
        let status = match &err {
            StorageError::Core(_) => StatusCode::BAD_REQUEST,
            StorageError::RecipeNotFound(_)
            | StorageError::NoteNotFound(_)
            | StorageError::EquipmentNotFound(_)
            | StorageError::BeanNotFound(_)
            | StorageError::RoasteryNotFound(_) => StatusCode::NOT_FOUND,
            StorageError::DuplicateRoastery(_) => StatusCode::CONFLICT,
            StorageError::QuotaExceeded { .. } | StorageError::QuotaPausedForToday { .. } => {
                StatusCode::TOO_MANY_REQUESTS
            }
            StorageError::QuotaOverrideNotAcknowledged
            | StorageError::OAuthNotConfigured
            | StorageError::OAuthNotConnected
            | StorageError::OAuthFailed(_) => StatusCode::BAD_REQUEST,
            StorageError::AiReadOnly(_) => StatusCode::FORBIDDEN,
            StorageError::Ai(_) => StatusCode::BAD_GATEWAY,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        Self {
            status,
            message: err.to_string(),
        }
    }
}

impl From<cofestory_core::CoreError> for ApiError {
    fn from(err: cofestory_core::CoreError) -> Self {
        Self::bad_request(err.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(ErrorBody {
                error: self.message,
            }),
        )
            .into_response()
    }
}
