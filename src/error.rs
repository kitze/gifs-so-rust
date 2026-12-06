//! Error types returned by [`crate::GifsClient`].

use std::time::Duration;
use thiserror::Error;

/// Errors returned by the `gifs.so` Rust SDK.
#[derive(Debug, Error)]
pub enum GifsError {
    /// Client configuration is invalid (for example, malformed base URL, empty API key, or zero timeout).
    #[error("invalid client configuration: {0}")]
    InvalidConfig(String),

    /// Caller-supplied request input is invalid (for example, an empty GIF ID or invalid limit).
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// Transport-level HTTP error from `reqwest` (DNS, TLS, timeout, connection reset).
    #[error("http transport error: {0}")]
    Http(#[from] reqwest::Error),

    /// Non-2xx response returned by the `gifs.so` API.
    #[error("{}", format_api_error(*.status, code.as_deref(), message))]
    Api {
        /// HTTP status code returned by the API.
        status: u16,
        /// Optional machine-readable error code returned by the API.
        code: Option<String>,
        /// Human-readable error message extracted from the response body or HTTP status.
        message: String,
        /// Optional `Retry-After` duration (typically present on HTTP 429 rate-limit responses).
        retry_after: Option<Duration>,
    },

    /// JSON response body could not be deserialized into the expected type.
    #[error("failed to deserialize gifs.so response: {0}")]
    Deserialize(#[from] serde_json::Error),
}

impl GifsError {
    /// Returns the HTTP status code when this error is [`GifsError::Api`].
    #[must_use]
    pub fn status(&self) -> Option<u16> {
        match self {
            Self::Api { status, .. } => Some(*status),
            _ => None,
        }
    }

    /// Returns `true` when the API responded with HTTP 429 (Too Many Requests).
    #[must_use]
    pub fn is_rate_limited(&self) -> bool {
        self.status() == Some(429)
    }

    /// Returns `true` when the API responded with HTTP 404 (Not Found).
    #[must_use]
    pub fn is_not_found(&self) -> bool {
        self.status() == Some(404)
    }

    /// Returns `true` when the API responded with HTTP 401 (Unauthorized).
    #[must_use]
    pub fn is_unauthorized(&self) -> bool {
        self.status() == Some(401)
    }

    /// Returns the parsed `Retry-After` duration when this error is [`GifsError::Api`].
    #[must_use]
    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::Api { retry_after, .. } => *retry_after,
            _ => None,
        }
    }
}

fn format_api_error(status: u16, code: Option<&str>, message: &str) -> String {
    match code {
        Some(code) if !code.is_empty() => {
            format!("gifs.so API error (HTTP {status}, {code}): {message}")
        }
        _ => format!("gifs.so API error (HTTP {status}): {message}"),
    }
}
