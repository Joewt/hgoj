use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub type ErrorParams = BTreeMap<String, Value>;

/// Stable, UI-localizable error payload shared by the native core, the sidecar
/// protocol and the macOS client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub code: String,
    /// English fallback message. The native client maps `code` to a localized
    /// String Catalog entry (`error.<code>`) and only shows this when the code
    /// is unknown.
    pub message: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: ErrorParams,
    /// Raw, untranslated technical output (for example Docker/GitHub stderr).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppError {
    payload: ErrorPayload,
}

pub type DeployError = AppError;
pub type Result<T> = std::result::Result<T, AppError>;

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            payload: ErrorPayload {
                code: code.into(),
                message: message.into(),
                params: BTreeMap::new(),
                detail: None,
            },
        }
    }

    pub fn with_param(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.payload.params.insert(key.into(), value.into());
        self
    }

    pub fn with_params(mut self, params: impl IntoIterator<Item = (String, Value)>) -> Self {
        self.payload.params.extend(params);
        self
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        if !detail.trim().is_empty() {
            self.payload.detail = Some(detail);
        }
        self
    }

    pub fn code(&self) -> &str {
        &self.payload.code
    }

    pub fn message(&self) -> &str {
        &self.payload.message
    }

    pub fn params(&self) -> &ErrorParams {
        &self.payload.params
    }

    pub fn detail(&self) -> Option<&str> {
        self.payload.detail.as_deref()
    }

    pub fn payload(&self) -> &ErrorPayload {
        &self.payload
    }

    pub fn into_payload(self) -> ErrorPayload {
        self.payload
    }

    /// Backend API errors are mapped to `api.<backend_code>`.
    pub fn api_code(&self) -> Option<&str> {
        self.payload.code.strip_prefix("api.")
    }

    pub fn is_api_code(&self, code: &str) -> bool {
        self.api_code() == Some(code)
    }

    pub fn api(code: impl AsRef<str>, message: impl Into<String>) -> Self {
        let code = code.as_ref();
        Self {
            payload: ErrorPayload {
                code: if code.starts_with("api.") {
                    code.to_string()
                } else {
                    format!("api.{code}")
                },
                message: message.into(),
                params: BTreeMap::new(),
                detail: None,
            },
        }
    }

    /// Generic helper kept for compatibility with the forked core modules.
    pub fn other(message: impl Into<String>) -> Self {
        Self::new("internal.error", message)
    }

    /// Generic helper kept for compatibility with the forked core modules.
    pub fn config(message: impl Into<String>) -> Self {
        Self::new("config.error", message)
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.payload.message)?;
        if let Some(detail) = &self.payload.detail {
            if !detail.trim().is_empty() {
                write!(f, ": {}", detail.trim())?;
            }
        }
        Ok(())
    }
}

impl std::error::Error for AppError {}

impl From<ErrorPayload> for AppError {
    fn from(payload: ErrorPayload) -> Self {
        Self { payload }
    }
}

impl From<AppError> for ErrorPayload {
    fn from(error: AppError) -> Self {
        error.payload
    }
}

impl From<std::io::Error> for AppError {
    fn from(error: std::io::Error) -> Self {
        Self::new("io.error", format!("I/O error: {error}")).with_param("error", error.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(error: serde_json::Error) -> Self {
        Self::new("json.error", format!("JSON error: {error}"))
            .with_param("error", error.to_string())
    }
}

impl From<serde_yaml::Error> for AppError {
    fn from(error: serde_yaml::Error) -> Self {
        Self::new("yaml.error", format!("YAML error: {error}"))
            .with_param("error", error.to_string())
    }
}

impl From<reqwest::Error> for AppError {
    fn from(error: reqwest::Error) -> Self {
        Self::new("http.error", format!("HTTP error: {error}"))
            .with_param("error", error.to_string())
    }
}

pub fn command_failed(
    command: impl Into<String>,
    code: i32,
    stderr: impl Into<String>,
) -> DeployError {
    let command = command.into();
    let stderr = stderr.into();
    AppError::new(
        "docker.command_failed",
        format!("Command `{command}` failed with exit code {code}"),
    )
    .with_param("command", command)
    .with_param("exitCode", code)
    .with_detail(stderr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_payload_serializes_stable_shape() {
        let error = AppError::new("judge.name_required", "Please enter a judge name")
            .with_param("field", "name")
            .with_detail("raw stderr");
        let value = serde_json::to_value(error.payload()).expect("json");
        assert_eq!(value["code"], "judge.name_required");
        assert_eq!(value["message"], "Please enter a judge name");
        assert_eq!(value["params"]["field"], "name");
        assert_eq!(value["detail"], "raw stderr");
    }

    #[test]
    fn empty_params_and_detail_are_omitted() {
        let value =
            serde_json::to_value(AppError::new("io.error", "boom").payload()).expect("json");
        assert!(value.get("params").is_none());
        assert!(value.get("detail").is_none());
    }

    #[test]
    fn api_errors_are_prefixed_and_recoverable() {
        let error = AppError::api("captcha_invalid", "captcha required");
        assert_eq!(error.code(), "api.captcha_invalid");
        assert_eq!(error.api_code(), Some("captcha_invalid"));
        assert!(error.is_api_code("captcha_invalid"));
    }

    #[test]
    fn command_failed_keeps_raw_stderr_in_detail() {
        let error = command_failed("docker compose up", 17, "denied: denied");
        assert_eq!(error.code(), "docker.command_failed");
        assert_eq!(error.params()["exitCode"], 17);
        assert_eq!(error.detail(), Some("denied: denied"));
    }
}
