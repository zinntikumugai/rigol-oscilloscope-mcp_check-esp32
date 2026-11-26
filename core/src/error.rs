use serde::Serialize;

/// Error body returned by the HTTP API (400). `field`/`allowed` let an AI fix the request without guessing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ApiError {
    pub error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed: Option<String>,
}

impl ApiError {
    pub fn new(msg: impl Into<String>) -> Self {
        Self { error: msg.into(), field: None, allowed: None }
    }
    pub fn field(field: &str, msg: impl Into<String>, allowed: impl Into<String>) -> Self {
        Self { error: msg.into(), field: Some(field.into()), allowed: Some(allowed.into()) }
    }
}
