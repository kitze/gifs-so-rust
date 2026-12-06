//! Async HTTP client and builder for the `gifs.so` REST and Tenor v2 APIs.

use std::fmt;
use std::time::Duration;

use reqwest::header::{HeaderValue, ACCEPT, RETRY_AFTER, USER_AGENT};
use reqwest::StatusCode;
use serde::de::DeserializeOwned;
use url::Url;

use crate::error::GifsError;
use crate::types::{
    Category, GifItem, HealthResponse, PublicStats, SearchParams, SearchResponse,
    TenorSearchParams, UsageResponse,
};

/// Default base URL for the production `gifs.so` API.
pub const DEFAULT_BASE_URL: &str = "https://gifs.so";

/// Default per-request HTTP timeout (10 seconds).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

/// Default `User-Agent` header sent by [`GifsClient`].
pub const DEFAULT_USER_AGENT: &str = concat!("gifs-so-rust/", env!("CARGO_PKG_VERSION"));

const API_KEY_HEADER: &str = "x-api-key";
const MAX_ERROR_BODY_LEN: usize = 512;

/// Async client for the `gifs.so` reaction GIF REST API.
///
/// `GifsClient` is cheap to clone (backed by an internally pooled `reqwest::Client`) and safe to
/// share across tasks and web handlers. Its [`fmt::Debug`] implementation always redacts the
/// configured `api_key`.
#[derive(Clone)]
pub struct GifsClient {
    http: reqwest::Client,
    base_url: Url,
    api_key: Option<HeaderValue>,
    user_agent: HeaderValue,
    timeout: Duration,
}

impl fmt::Debug for GifsClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GifsClient")
            .field("base_url", &self.base_url.as_str())
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .field("user_agent", &self.user_agent.to_str().unwrap_or_default())
            .field("timeout", &self.timeout)
            .finish()
    }
}

/// Builder for configuring a [`GifsClient`].
///
/// Its [`fmt::Debug`] implementation redacts any configured `api_key`.
#[derive(Clone)]
pub struct GifsClientBuilder {
    api_key: Option<String>,
    base_url: String,
    timeout: Duration,
    user_agent: String,
    http_client: Option<reqwest::Client>,
}

impl fmt::Debug for GifsClientBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GifsClientBuilder")
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("user_agent", &self.user_agent)
            .field("custom_http_client", &self.http_client.is_some())
            .finish()
    }
}

impl Default for GifsClientBuilder {
    fn default() -> Self {
        Self {
            api_key: None,
            base_url: DEFAULT_BASE_URL.to_owned(),
            timeout: DEFAULT_TIMEOUT,
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            http_client: None,
        }
    }
}

impl GifsClientBuilder {
    /// Sets the `gifs.so` API key sent via the `x-api-key` header.
    #[must_use]
    pub fn api_key(mut self, api_key: impl Into<String>) -> Self {
        self.api_key = Some(api_key.into());
        self
    }

    /// Sets an optional `gifs.so` API key. Passing `None` leaves the client in anonymous mode.
    #[must_use]
    pub fn maybe_api_key(mut self, api_key: Option<impl Into<String>>) -> Self {
        self.api_key = api_key.map(Into::into);
        self
    }

    /// Overrides the API base URL (defaults to `https://gifs.so`).
    #[must_use]
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }

    /// Sets the request timeout (defaults to 10 seconds).
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Overrides the `User-Agent` header sent on requests.
    #[must_use]
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = user_agent.into();
        self
    }

    /// Supplies a pre-configured `reqwest::Client` to reuse connection pools or custom TLS/proxy settings.
    #[must_use]
    pub fn http_client(mut self, http_client: reqwest::Client) -> Self {
        self.http_client = Some(http_client);
        self
    }

    /// Validates configuration and builds the [`GifsClient`].
    ///
    /// # Errors
    ///
    /// Returns [`GifsError::InvalidConfig`] if `base_url` is not a valid `http://` or `https://`
    /// URL with a host, if `timeout` is zero, if `api_key` is set to an empty/invalid header
    /// value, or if `user_agent` is empty/invalid.
    pub fn build(self) -> Result<GifsClient, GifsError> {
        if self.timeout.is_zero() {
            return Err(GifsError::InvalidConfig(
                "timeout must be greater than zero".to_owned(),
            ));
        }

        let trimmed_base = self.base_url.trim().trim_end_matches('/');
        if trimmed_base.is_empty() {
            return Err(GifsError::InvalidConfig(
                "base_url cannot be empty".to_owned(),
            ));
        }
        let base_url = Url::parse(trimmed_base)
            .map_err(|err| GifsError::InvalidConfig(format!("invalid base_url: {err}")))?;
        if !matches!(base_url.scheme(), "http" | "https") || base_url.host_str().is_none() {
            return Err(GifsError::InvalidConfig(
                "base_url must use http or https scheme with a valid host".to_owned(),
            ));
        }
        if base_url.query().is_some() || base_url.fragment().is_some() {
            return Err(GifsError::InvalidConfig(
                "base_url must not contain a query string or fragment".to_owned(),
            ));
        }

        let api_key = match self.api_key {
            Some(raw) => {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    return Err(GifsError::InvalidConfig(
                        "api_key cannot be empty".to_owned(),
                    ));
                }
                let mut value = HeaderValue::from_str(trimmed).map_err(|_| {
                    GifsError::InvalidConfig(
                        "api_key contains invalid HTTP header bytes".to_owned(),
                    )
                })?;
                value.set_sensitive(true);
                Some(value)
            }
            None => None,
        };

        let trimmed_ua = self.user_agent.trim();
        if trimmed_ua.is_empty() {
            return Err(GifsError::InvalidConfig(
                "user_agent cannot be empty".to_owned(),
            ));
        }
        let user_agent = HeaderValue::from_str(trimmed_ua).map_err(|_| {
            GifsError::InvalidConfig("user_agent contains invalid HTTP header bytes".to_owned())
        })?;

        let http = match self.http_client {
            Some(client) => client,
            None => reqwest::Client::builder()
                .timeout(self.timeout)
                .build()
                .map_err(|err| {
                    GifsError::InvalidConfig(format!("failed to build HTTP client: {err}"))
                })?,
        };

        Ok(GifsClient {
            http,
            base_url,
            api_key,
            user_agent,
            timeout: self.timeout,
        })
    }
}

impl GifsClient {
    /// Creates an authenticated client using the provided `gifs.so` API key and default settings.
    ///
    /// # Errors
    ///
    /// Returns [`GifsError::InvalidConfig`] if `api_key` is empty or contains invalid header bytes.
    pub fn new(api_key: impl Into<String>) -> Result<Self, GifsError> {
        Self::builder().api_key(api_key).build()
    }

    /// Creates an unauthenticated (anonymous) client using default settings.
    ///
    /// Anonymous requests work on public catalog endpoints within IP-based rate limits.
    ///
    /// # Errors
    ///
    /// Returns [`GifsError::InvalidConfig`] if the underlying HTTP client fails to initialize.
    pub fn anonymous() -> Result<Self, GifsError> {
        Self::builder().build()
    }

    /// Returns a [`GifsClientBuilder`] for customizing base URL, timeout, user agent, or API key.
    #[must_use]
    pub fn builder() -> GifsClientBuilder {
        GifsClientBuilder::default()
    }

    /// Returns the configured base URL as a string slice (without a trailing slash).
    #[must_use]
    pub fn base_url(&self) -> &str {
        self.base_url.as_str().trim_end_matches('/')
    }

    /// Returns `true` when this client has an API key configured.
    #[must_use]
    pub fn has_api_key(&self) -> bool {
        self.api_key.is_some()
    }

    /// Searches the `gifs.so` catalog (`GET /api/rest/gifs`).
    ///
    /// # Errors
    ///
    /// Returns [`GifsError::InvalidInput`] if `params.limit` is `Some(0)`, or transport/API/decode errors.
    pub async fn search(&self, params: &SearchParams) -> Result<SearchResponse, GifsError> {
        if params.limit == Some(0) {
            return Err(GifsError::InvalidInput(
                "limit must be at least 1".to_owned(),
            ));
        }

        let mut url = self.endpoint_url(&["api", "rest", "gifs"])?;
        {
            let mut pairs = url.query_pairs_mut();
            if let Some(query) = params
                .query
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                pairs.append_pair("query", query);
            }
            if let Some(category) = params
                .category
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                pairs.append_pair("category", category);
            }
            if let Some(limit) = params.limit {
                pairs.append_pair("limit", &limit.to_string());
            }
            if let Some(offset) = params.offset {
                pairs.append_pair("offset", &offset.to_string());
            }
        }
        strip_empty_query(&mut url);

        self.get_json(url).await
    }

    /// Fetches a single GIF by ID (`GET /api/rest/gifs/{id}`).
    ///
    /// # Errors
    ///
    /// Returns [`GifsError::InvalidInput`] if `id` is empty or contains path separators,
    /// [`GifsError::Api`] with status 404 if the GIF does not exist, or transport/decode errors.
    pub async fn get(&self, id: &str) -> Result<GifItem, GifsError> {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return Err(GifsError::InvalidInput("gif id cannot be empty".to_owned()));
        }
        if trimmed == "." || trimmed == ".." || trimmed.contains(['/', '\\', '?', '#']) {
            return Err(GifsError::InvalidInput(
                "gif id must be a single path segment".to_owned(),
            ));
        }

        let url = self.endpoint_url(&["api", "rest", "gifs", trimmed])?;
        self.get_json(url).await
    }

    /// Lists curated reaction categories (`GET /api/rest/categories`).
    ///
    /// # Errors
    ///
    /// Returns transport, API, or JSON deserialization errors.
    pub async fn categories(&self) -> Result<Vec<Category>, GifsError> {
        let url = self.endpoint_url(&["api", "rest", "categories"])?;
        self.get_json(url).await
    }

    /// Returns plan limits and daily usage breakdown for the authenticated API key (`GET /api/rest/usage`).
    ///
    /// Requires an API key; anonymous clients receive HTTP 401 ([`GifsError::is_unauthorized`]).
    ///
    /// # Errors
    ///
    /// Returns [`GifsError::Api`] (HTTP 401 when unauthenticated) or transport/decode errors.
    pub async fn usage(&self) -> Result<UsageResponse, GifsError> {
        let url = self.endpoint_url(&["api", "rest", "usage"])?;
        self.get_json(url).await
    }

    /// Fetches public catalog counts and traffic statistics (`GET /api/public/stats`).
    ///
    /// # Errors
    ///
    /// Returns transport, API, or JSON deserialization errors.
    pub async fn stats(&self) -> Result<PublicStats, GifsError> {
        let url = self.endpoint_url(&["api", "public", "stats"])?;
        self.get_json(url).await
    }

    /// Checks API service health (`GET /api/health`).
    ///
    /// # Errors
    ///
    /// Returns transport, API, or JSON deserialization errors.
    pub async fn health(&self) -> Result<HealthResponse, GifsError> {
        let url = self.endpoint_url(&["api", "health"])?;
        self.get_json(url).await
    }

    /// Searches GIFs using the Tenor v2 drop-in compatibility endpoint (`GET /v2/search`).
    ///
    /// Returns the raw Tenor v2 JSON payload (`{ "results": [...], "next": "..." }`).
    ///
    /// # Errors
    ///
    /// Returns [`GifsError::InvalidInput`] if `params.limit` is `Some(0)`, or transport/API/decode errors.
    pub async fn tenor_search(
        &self,
        params: &TenorSearchParams,
    ) -> Result<serde_json::Value, GifsError> {
        if params.limit == Some(0) {
            return Err(GifsError::InvalidInput(
                "limit must be at least 1".to_owned(),
            ));
        }

        let mut url = self.endpoint_url(&["v2", "search"])?;
        {
            let mut pairs = url.query_pairs_mut();
            if let Some(q) = params.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                pairs.append_pair("q", q);
            }
            if let Some(limit) = params.limit {
                pairs.append_pair("limit", &limit.to_string());
            }
            if let Some(pos) = params
                .pos
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                pairs.append_pair("pos", pos);
            }
            if let Some(media_filter) = params
                .media_filter
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                pairs.append_pair("media_filter", media_filter);
            }
            if let Some(content_filter) = params
                .content_filter
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                pairs.append_pair("contentfilter", content_filter);
            }
            if let Some(random) = params.random {
                pairs.append_pair("random", if random { "true" } else { "false" });
            }
            if let Some(locale) = params
                .locale
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                pairs.append_pair("locale", locale);
            }
            if let Some(client_key) = params
                .client_key
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                pairs.append_pair("client_key", client_key);
            }
        }
        strip_empty_query(&mut url);

        self.get_json(url).await
    }

    fn endpoint_url(&self, segments: &[&str]) -> Result<Url, GifsError> {
        let mut url = self.base_url.clone();
        {
            let mut path = url.path_segments_mut().map_err(|()| {
                GifsError::InvalidConfig("base_url cannot be a cannot-be-a-base URL".to_owned())
            })?;
            path.pop_if_empty();
            for segment in segments {
                path.push(segment);
            }
        }
        Ok(url)
    }

    async fn get_json<T: DeserializeOwned>(&self, url: Url) -> Result<T, GifsError> {
        let mut req = self
            .http
            .get(url)
            .timeout(self.timeout)
            .header(ACCEPT, HeaderValue::from_static("application/json"))
            .header(USER_AGENT, self.user_agent.clone());

        if let Some(ref key) = self.api_key {
            req = req.header(API_KEY_HEADER, key.clone());
        }

        let response = req.send().await?;
        let status = response.status();
        let retry_after = parse_retry_after(response.headers().get(RETRY_AFTER));
        let body = response.bytes().await?;

        if !status.is_success() {
            return Err(parse_api_error(status, &body, retry_after));
        }

        serde_json::from_slice(&body).map_err(GifsError::Deserialize)
    }
}

fn strip_empty_query(url: &mut Url) {
    if url.query().is_some_and(str::is_empty) {
        url.set_query(None);
    }
}

fn parse_retry_after(header: Option<&HeaderValue>) -> Option<Duration> {
    let raw = header?.to_str().ok()?.trim();
    raw.parse::<u64>().ok().map(Duration::from_secs)
}

fn parse_api_error(status: StatusCode, body: &[u8], retry_after: Option<Duration>) -> GifsError {
    let mut code: Option<String> = None;
    let mut message: Option<String> = None;

    if let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) {
        if let Some(obj) = value.as_object() {
            code = obj
                .get("code")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);

            message = obj
                .get("message")
                .and_then(|v| v.as_str())
                .or_else(|| obj.get("error").and_then(|v| v.as_str()))
                .or_else(|| {
                    obj.get("error")
                        .and_then(|v| v.as_object())
                        .and_then(|err_obj| err_obj.get("message"))
                        .and_then(|v| v.as_str())
                })
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
        }
    }

    let message = message.unwrap_or_else(|| {
        let text = String::from_utf8_lossy(body);
        let trimmed = text.trim();
        if trimmed.is_empty() {
            status
                .canonical_reason()
                .unwrap_or("request failed")
                .to_owned()
        } else if trimmed.len() > MAX_ERROR_BODY_LEN {
            let truncated: String = trimmed.chars().take(MAX_ERROR_BODY_LEN).collect();
            format!("{truncated}...")
        } else {
            trimmed.to_owned()
        }
    });

    GifsError::Api {
        status: status.as_u16(),
        code,
        message,
        retry_after,
    }
}
