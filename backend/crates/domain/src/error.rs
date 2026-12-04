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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_and_status_envelopes_map_every_variant() {
        let (status, env) = AppError::bad_request("bad_param", "参数错误").status_and_envelope();
        assert_eq!(status, 400);
        assert_eq!(env.error.code, "bad_param");
        assert_eq!(env.error.message, "参数错误");
        assert!(env.error.details.is_none());

        let details = serde_json::json!({"field": ["required"]});
        let (status, env) =
            AppError::validation("校验失败", Some(details.clone())).status_and_envelope();
        assert_eq!(status, 422);
        assert_eq!(env.error.code, "validation_error");
        assert_eq!(env.error.details, Some(details));

        let (status, env) = AppError::unauthorized("未登录").status_and_envelope();
        assert_eq!(status, 401);
        assert_eq!(env.error.code, "unauthorized");

        let (status, env) = AppError::forbidden("csrf_invalid", "禁止访问").status_and_envelope();
        assert_eq!(status, 403);
        assert_eq!(env.error.code, "csrf_invalid");

        let (status, env) = AppError::not_found("未找到").status_and_envelope();
        assert_eq!(status, 404);
        assert_eq!(env.error.code, "not_found");

        let (status, env) = AppError::conflict("已存在").status_and_envelope();
        assert_eq!(status, 409);
        assert_eq!(env.error.code, "conflict");

        let (status, env) = AppError::rate_limited("限流").status_and_envelope();
        assert_eq!(status, 429);
        assert_eq!(env.error.code, "rate_limited");

        let (status, env) = (AppError::BadGateway {
            code: "upstream_failed",
            message: "上游异常".into(),
        })
        .status_and_envelope();
        assert_eq!(status, 502);
        assert_eq!(env.error.code, "upstream_failed");

        let internal = AppError::Internal("secret db connection string".into());
        assert!(internal.to_string().contains("secret db connection string"));
        let (status, env) = internal.status_and_envelope();
        assert_eq!(status, 500);
        assert_eq!(env.error.code, "internal_error");
        assert!(!env.error.message.contains("secret"));
    }

    #[test]
    fn sqlx_error_conversions() {
        let not_found: AppError = sqlx::Error::RowNotFound.into();
        let (status, env) = not_found.status_and_envelope();
        assert_eq!(status, 404);
        assert_eq!(env.error.code, "not_found");

        let other: AppError = sqlx::Error::PoolTimedOut.into();
        let (status, env) = other.status_and_envelope();
        assert_eq!(status, 500);
        assert_eq!(env.error.code, "internal_error");
    }

    #[test]
    fn error_envelope_json_roundtrip() {
        let (_, env) = AppError::BadRequest {
            code: "invalid_input",
            message: "bad".into(),
            details: Some(serde_json::json!({"a": 1})),
        }
        .status_and_envelope();
        let raw = serde_json::to_string(&env).unwrap();
        let back: ErrorEnvelope = serde_json::from_str(&raw).unwrap();
        assert_eq!(back.error.code, "invalid_input");
        assert_eq!(back.error.details, Some(serde_json::json!({"a": 1})));
    }
}
