//! Strongly-typed request parameters and response models for the `gifs.so` API.

use serde::{Deserialize, Deserializer, Serialize};

fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// Query parameters for `GET /api/rest/gifs`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchParams {
    /// Free-text search query (matches titles, descriptions, and tags).
    pub query: Option<String>,
    /// Curated category slug filter (for example, `"angry"` or `"happy"`).
    pub category: Option<String>,
    /// Maximum number of GIFs to return (`1..=100`, server default `24`).
    pub limit: Option<u32>,
    /// Pagination offset (`0..=20000`, server default `0`).
    pub offset: Option<u32>,
}

impl SearchParams {
    /// Creates an empty `SearchParams` (fetches trending/default catalog items).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates `SearchParams` initialized with a search query.
    #[must_use]
    pub fn with_query(query: impl Into<String>) -> Self {
        Self {
            query: Some(query.into()),
            ..Self::default()
        }
    }

    /// Sets the free-text search query.
    #[must_use]
    pub fn query(mut self, query: impl Into<String>) -> Self {
        self.query = Some(query.into());
        self
    }

    /// Sets the category filter slug.
    #[must_use]
    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.category = Some(category.into());
        self
    }

    /// Sets the maximum number of items to return.
    #[must_use]
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Sets the pagination offset.
    #[must_use]
    pub fn offset(mut self, offset: u32) -> Self {
        self.offset = Some(offset);
        self
    }
}

/// Query parameters for the Tenor v2 compatibility endpoint `GET /v2/search`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TenorSearchParams {
    /// Search query (`q`).
    pub q: Option<String>,
    /// Maximum number of results (`1..=50`, server default `20`).
    pub limit: Option<u32>,
    /// Pagination cursor token (`pos`), returned as `next` in previous responses.
    pub pos: Option<String>,
    /// Comma-separated list of desired media format keys (for example, `"gif,mp4,gifpreview"`).
    pub media_filter: Option<String>,
    /// Content safety filter (`contentfilter`).
    pub content_filter: Option<String>,
    /// When `true`, rotates the result set for randomized order (`random=true`).
    pub random: Option<bool>,
    /// Locale tag such as `"en_US"`.
    pub locale: Option<String>,
    /// Optional Tenor-style `client_key` identifier.
    pub client_key: Option<String>,
}

impl TenorSearchParams {
    /// Creates an empty `TenorSearchParams`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates `TenorSearchParams` initialized with a query string.
    #[must_use]
    pub fn with_query(q: impl Into<String>) -> Self {
        Self {
            q: Some(q.into()),
            ..Self::default()
        }
    }

    /// Sets the search query (`q`).
    #[must_use]
    pub fn q(mut self, q: impl Into<String>) -> Self {
        self.q = Some(q.into());
        self
    }

    /// Sets the maximum number of results (`limit`).
    #[must_use]
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Sets the pagination cursor (`pos`).
    #[must_use]
    pub fn pos(mut self, pos: impl Into<String>) -> Self {
        self.pos = Some(pos.into());
        self
    }

    /// Sets the comma-separated `media_filter` parameter.
    #[must_use]
    pub fn media_filter(mut self, media_filter: impl Into<String>) -> Self {
        self.media_filter = Some(media_filter.into());
        self
    }

    /// Sets the `contentfilter` parameter.
    #[must_use]
    pub fn content_filter(mut self, content_filter: impl Into<String>) -> Self {
        self.content_filter = Some(content_filter.into());
        self
    }

    /// Enables or disables randomized ordering (`random`).
    #[must_use]
    pub fn random(mut self, random: bool) -> Self {
        self.random = Some(random);
        self
    }

    /// Sets the `locale` parameter (for example, `"en_US"`).
    #[must_use]
    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.locale = Some(locale.into());
        self
    }

    /// Sets the `client_key` parameter.
    #[must_use]
    pub fn client_key(mut self, client_key: impl Into<String>) -> Self {
        self.client_key = Some(client_key.into());
        self
    }
}

/// A single reaction GIF item returned by `gifs.so`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GifItem {
    /// Unique GIF identifier.
    pub id: String,
    /// Human-readable title.
    pub title: String,
    /// Descriptive alt text for the GIF.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub description: String,
    /// Searchable reaction tags.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub tags: Vec<String>,
    /// Upstream source page URL.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub source_url: String,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Direct R2 URL for the animated `.gif` asset.
    pub gif_url: String,
    /// Optional direct R2 URL for the `.mp4` video rendition.
    #[serde(default)]
    pub mp4_url: Option<String>,
    /// Direct R2 URL for the static preview thumbnail image.
    pub thumbnail_url: String,
}

/// A sponsor card returned on free-tier REST search responses (empty for Pro/paid keys).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SponsorPlacement {
    /// Sponsor placement identifier.
    pub id: String,
    /// Sponsor display name.
    pub name: String,
    /// Short sponsor description.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub description: String,
    /// Destination URL for the sponsor.
    pub url: String,
    /// Optional click-tracking redirect URL.
    #[serde(default)]
    pub click_url: Option<String>,
    /// Optional logo or banner image URL.
    #[serde(default)]
    pub image_url: Option<String>,
    /// Card layout hint (`"bold"`, `"poster"`, or `"minimal"`).
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub layout: String,
    /// Sponsorship plan tier (`"standard"`, `"sidebar"`, or `"premium"`).
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub plan: String,
    /// Always `true` for sponsor placements.
    #[serde(default)]
    pub sponsored: bool,
    /// Optional target search queries for intent matching.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub target_queries: Vec<String>,
    /// Whether this placement matched the caller's search intent.
    #[serde(default)]
    pub intent_matched: bool,
}

/// Paginated response from `GET /api/rest/gifs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    /// Matching GIF items for the current page.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub items: Vec<GifItem>,
    /// Sponsor cards returned for anonymous/free requests (empty on paid plans).
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sponsors: Vec<SponsorPlacement>,
    /// Offset to pass for the next page, or `None` if no more pages exist.
    #[serde(default)]
    pub next_offset: Option<u64>,
    /// Server ranking algorithm version identifier.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ranking_version: String,
    /// Total matching items available (capped by server search depth).
    #[serde(default)]
    pub total: u64,
}

/// A curated reaction GIF category returned by `GET /api/rest/categories`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    /// Category slug identifier.
    pub id: String,
    /// Category display name.
    pub name: String,
    /// Number of GIFs in this category.
    pub count: u64,
    /// Representative cover GIF for the category.
    pub cover: GifItem,
}

/// A single daily usage breakdown row returned inside [`UsageResponse::daily`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageDaily {
    /// Row identifier.
    pub id: i64,
    /// Account user identifier.
    #[serde(alias = "userId")]
    pub user_id: i64,
    /// UTC date formatted as `YYYY-MM-DD`.
    pub day: String,
    /// API transport (`"rest"`, `"mcp"`, `"tenor_v2"`).
    pub transport: String,
    /// Operation name (for example, `"gifs.search"`).
    pub operation: String,
    /// Number of requests recorded in this bucket.
    pub requests: i64,
}

/// A per-API-key daily usage bucket returned inside [`UsageResponse::buckets`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageBucket {
    /// Bucket row identifier.
    pub id: i64,
    /// Owner identifier string.
    #[serde(alias = "ownerId")]
    pub owner_id: String,
    /// API key identifier (`0` for owner-level usage without a specific key ID).
    #[serde(default, alias = "apiKeyId")]
    pub api_key_id: i64,
    /// UTC date formatted as `YYYY-MM-DD`.
    pub day: String,
    /// API transport (`"rest"`, `"mcp"`, `"tenor_v2"`).
    pub transport: String,
    /// Operation name.
    pub operation: String,
    /// Number of requests recorded in this bucket.
    pub requests: i64,
}

/// Authenticated plan limits and usage breakdown returned by `GET /api/rest/usage`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageResponse {
    /// Effective API plan ID (for example, `"free"`, `"pro"`, `"studio"`, or `"scale"`).
    pub plan: String,
    /// Human-readable plan display name.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub plan_name: String,
    /// Requests consumed so far in the current UTC day.
    pub day_consumed: i64,
    /// Maximum allowed requests per UTC day for this plan.
    pub day_limit: i64,
    /// Maximum allowed requests per minute for this plan.
    pub minute_limit: i64,
    /// Current UTC date (`YYYY-MM-DD`).
    pub day: String,
    /// Recent daily usage rows grouped by transport and operation.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub daily: Vec<UsageDaily>,
    /// Per-API-key daily usage buckets.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub buckets: Vec<UsageBucket>,
}

/// Public catalog and traffic statistics returned by `GET /api/public/stats`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicStats {
    /// Total indexed GIFs in the catalog.
    pub total_gifs: u64,
    /// Total curated categories in the catalog.
    pub total_categories: u64,
    /// Active ranking version identifier.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub ranking_version: String,
    /// Monthly unique visitors snapshot.
    #[serde(default)]
    pub monthly_visitors: u64,
    /// Monthly pageviews snapshot.
    #[serde(default)]
    pub monthly_pageviews: u64,
    /// Recent active visitors snapshot.
    #[serde(default)]
    pub recent_visitors: u64,
    /// Optional recent pageviews snapshot.
    #[serde(default)]
    pub recent_pageviews: Option<u64>,
    /// Timestamp when the traffic snapshot was last refreshed.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub updated_at: String,
}

/// Service health payload returned by `GET /api/health`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    /// Whether the service is healthy.
    pub ok: bool,
    /// Service name identifier (for example, `"gifs.so-laravel-rust"`).
    #[serde(default)]
    pub service: Option<String>,
}
