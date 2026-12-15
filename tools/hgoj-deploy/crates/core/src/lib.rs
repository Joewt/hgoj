//! HGOJ Deploy core: configuration, Docker orchestration, HGOJ admin API
//! client and the UI-agnostic service layer used by the GPUI desktop app.

pub mod admin;
pub mod backup;
pub mod compose;
pub mod config;
pub mod docker;
pub mod doctor;
pub mod error;
pub mod models;
pub mod network;
pub mod paths;
pub mod service;
pub mod versions;

pub use error::{AppError, DeployError, ErrorParams, ErrorPayload, Result};
pub use models::*;
