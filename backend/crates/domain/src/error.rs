use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ErrorEnvelope {
    pub error: ErrorBody,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
    pub details: Option<serde_json::Value>,
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{message}")]
    BadRequest {
        code: &'static str,
        message: String,
        details: Option<serde_json::Value>,
    },
    #[error("{message}")]
    Unauthorized { code: &'static str, message: String },
    #[error("{message}")]
    Forbidden { code: &'static str, message: String },
    #[error("{message}")]
    NotFound { code: &'static str, message: String },
    #[error("{message}")]
    Conflict { code: &'static str, message: String },
    #[error("{message}")]
    UnprocessableEntity {
        code: &'static str,
        message: String,
        details: Option<serde_json::Value>,
    },
    #[error("{message}")]
    TooManyRequests { code: &'static str, message: String },
    #[error("{message}")]
    BadGateway { code: &'static str, message: String },
    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn bad_request(code: &'static str, message: impl Into<String>) -> Self {
        Self::BadRequest {
            code,
            message: message.into(),
            details: None,
        }
    }

    pub fn validation(message: impl Into<String>, details: Option<serde_json::Value>) -> Self {
        Self::UnprocessableEntity {
            code: "validation_error",
            message: message.into(),
            details,
        }
    }

    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::Unauthorized {
            code: "unauthorized",
            message: message.into(),
        }
    }

    pub fn forbidden(code: &'static str, message: impl Into<String>) -> Self {
        Self::Forbidden {
            code,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound {
            code: "not_found",
            message: message.into(),
        }
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::Conflict {
            code: "conflict",
            message: message.into(),
        }
    }

    pub fn rate_limited(message: impl Into<String>) -> Self {
        Self::TooManyRequests {
            code: "rate_limited",
            message: message.into(),
        }
    }

    pub fn status_and_envelope(&self) -> (u16, ErrorEnvelope) {
        match self {
            Self::BadRequest {
                code,
                message,
                details,
            } => (
                400,
                ErrorEnvelope {
                    error: ErrorBody {
                        code: (*code).to_string(),
                        message: message.clone(),
                        details: details.clone(),
                    },
                },
            ),
            Self::Unauthorized { code, message } => (
                401,
                ErrorEnvelope {
                    error: ErrorBody {
                        code: (*code).to_string(),
                        message: message.clone(),
                        details: None,
                    },
                },
            ),
            Self::Forbidden { code, message } => (
                403,
                ErrorEnvelope {
                    error: ErrorBody {
                        code: (*code).to_string(),
                        message: message.clone(),
                        details: None,
                    },
                },
            ),
            Self::NotFound { code, message } => (
                404,
                ErrorEnvelope {
                    error: ErrorBody {
                        code: (*code).to_string(),
                        message: message.clone(),
                        details: None,
                    },
                },
            ),
            Self::Conflict { code, message } => (
                409,
                ErrorEnvelope {
                    error: ErrorBody {
                        code: (*code).to_string(),
                        message: message.clone(),
                        details: None,
                    },
                },
            ),
            Self::UnprocessableEntity {
                code,
                message,
                details,
            } => (
                422,
                ErrorEnvelope {
                    error: ErrorBody {
                        code: (*code).to_string(),
                        message: message.clone(),
                        details: details.clone(),
                    },
                },
            ),
            Self::TooManyRequests { code, message } => (
                429,
                ErrorEnvelope {
                    error: ErrorBody {
                        code: (*code).to_string(),
                        message: message.clone(),
                        details: None,
                    },
                },
            ),
            Self::BadGateway { code, message } => (
                502,
                ErrorEnvelope {
                    error: ErrorBody {
                        code: (*code).to_string(),
                        message: message.clone(),
                        details: None,
                    },
                },
            ),
            Self::Internal(_) => (
                500,
                ErrorEnvelope {
                    error: ErrorBody {
                        code: "internal_error".to_string(),
                        message: "服务器内部错误".to_string(),
                        details: None,
                    },
                },
            ),
        }
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        match &err {
            sqlx::Error::RowNotFound => Self::not_found("资源不存在"),
            sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
                Self::conflict("资源已存在或违反唯一约束")
            }
            _ => Self::Internal(err.to_string()),
        }
    }
}
