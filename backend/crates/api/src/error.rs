use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use hgoj_domain::AppError;
use tracing::error;

#[derive(Debug)]
pub struct ApiError(pub AppError);

impl From<AppError> for ApiError {
    fn from(value: AppError) -> Self {
        Self(value)
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(value: sqlx::Error) -> Self {
        Self(AppError::from(value))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        if let AppError::Internal(ref msg) = self.0 {
            error!(error = %msg, "Internal server error");
        }
        let (status_u16, envelope) = self.0.status_and_envelope();
        let status = StatusCode::from_u16(status_u16).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        (status, Json(envelope)).into_response()
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use hgoj_domain::ErrorEnvelope;

    #[tokio::test]
    async fn api_error_converts_to_expected_http_status_and_json_envelope() {
        let cases = vec![
            (
                ApiError::from(AppError::bad_request("bad", "bad req")),
                StatusCode::BAD_REQUEST,
                "bad",
            ),
            (
                ApiError::from(AppError::unauthorized("auth")),
                StatusCode::UNAUTHORIZED,
                "unauthorized",
            ),
            (
                ApiError::from(AppError::forbidden("denied", "nope")),
                StatusCode::FORBIDDEN,
                "denied",
            ),
            (
                ApiError::from(sqlx::Error::RowNotFound),
                StatusCode::NOT_FOUND,
                "not_found",
            ),
            (
                ApiError::from(AppError::conflict("dup")),
                StatusCode::CONFLICT,
                "conflict",
            ),
            (
                ApiError::from(AppError::validation("invalid", None)),
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation_error",
            ),
            (
                ApiError::from(AppError::rate_limited("slow")),
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
            ),
            (
                ApiError::from(AppError::Internal("secret".into())),
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
            ),
        ];

        for (err, expected_status, expected_code) in cases {
            let resp = err.into_response();
            assert_eq!(resp.status(), expected_status);
            let body = to_bytes(resp.into_body(), 64 * 1024).await.unwrap();
            let env: ErrorEnvelope = serde_json::from_slice(&body).unwrap();
            assert_eq!(env.error.code, expected_code);
        }
    }
}
