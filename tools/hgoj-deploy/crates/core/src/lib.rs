//! HGOJ Deploy core: configuration, Docker orchestration and HGOJ admin API client.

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
pub mod versions;

pub use error::{DeployError, Result};
pub use models::*;
