use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("not found")]
    NotFound,
    #[error("invalid request: {0}")]
    BadRequest(String),
    #[error("internal error")]
    Internal(#[from] crate::anyhowless::Error),
}
impl From<sqlx::Error> for ApiError {
    fn from(v: sqlx::Error) -> Self {
        Self::Internal(v.into())
    }
}
impl From<std::io::Error> for ApiError {
    fn from(v: std::io::Error) -> Self {
        Self::Internal(v.into())
    }
}
impl From<serde_json::Error> for ApiError {
    fn from(v: serde_json::Error) -> Self {
        Self::Internal(v.into())
    }
}
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match self {
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(serde_json::json!({"error": self.to_string()}))).into_response()
    }
}
