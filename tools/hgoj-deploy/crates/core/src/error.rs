#[derive(Debug, thiserror::Error)]
pub enum DeployError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("YAML error: {0}")]
    Yaml(#[from] serde_yaml::Error),
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("command `{command}` failed with exit code {code}: {stderr}")]
    Command {
        command: String,
        code: i32,
        stderr: String,
    },
    #[error("not configured: {0}")]
    Config(String),
    #[error("HGOJ API error {code}: {message}")]
    Api { code: String, message: String },
    #[error("not found: {0}")]
    NotFound(String),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, DeployError>;

impl DeployError {
    pub fn other(message: impl Into<String>) -> Self {
        Self::Other(message.into())
    }
    pub fn config(message: impl Into<String>) -> Self {
        Self::Config(message.into())
    }
}

pub fn command_failed(
    command: impl Into<String>,
    code: i32,
    stderr: impl Into<String>,
) -> DeployError {
    DeployError::Command {
        command: command.into(),
        code,
        stderr: stderr.into(),
    }
}
