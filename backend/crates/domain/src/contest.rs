use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Live contest event fanned out over Redis (`hgoj:contest_events`) to SSE subscribers.
///
/// Private clarification events are filtered per subscriber by the API replica; the
/// event itself never carries the question/answer body.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ContestEvent {
    pub contest_id: i64,
    /// `clarification_created` | `clarification_updated` | `clarification_withdrawn`
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clarification_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asker_id: Option<i64>,
    #[serde(default)]
    pub is_private: bool,
    pub server_time: DateTime<Utc>,
}
