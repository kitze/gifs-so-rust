# gifs-so

Official async Rust SDK for the [gifs.so](https://gifs.so) reaction GIF REST API and Tenor v2 compatibility endpoints.

- Built on `reqwest` with `rustls-tls` (no OpenSSL dependency)
- Strongly-typed responses matching the live `gifs.so` REST API
- Redacted `Debug` implementation on `GifsClient` and `GifsClientBuilder` so API keys never leak into logs
- Allocation-free `media.gifs.so` asset URL validators (no regex crate)
- Works with any Tokio-based framework, including Laravel for Rust and Axum

## Installation

Install directly from GitHub:

```toml
[dependencies]
gifs-so = { git = "https://github.com/kitze/gifs-so-rust", tag = "v0.1.0" }
```

Or from crates.io once published:

```toml
[dependencies]
gifs-so = "0.1"
```

## Quick Start

Create a free API key at [gifs.so/settings](https://gifs.so/settings) for higher rate limits and usage tracking, or use `GifsClient::anonymous()` for quick public lookups.

```rust
use gifs_so::{GifsClient, SearchParams};

#[tokio::main]
async fn main() -> Result<(), gifs_so::GifsError> {
    let api_key = std::env::var("GIFS_API_KEY")
        .expect("set GIFS_API_KEY");
    let client = GifsClient::new(api_key)?;

    let response = client
        .search(&SearchParams::with_query("celebrate").limit(12))
        .await?;

    for gif in response.items {
        println!("{} ({}x{}) -> {}", gif.title, gif.width, gif.height, gif.gif_url);
    }

    Ok(())
}
```

### Anonymous Mode and Custom Configuration

```rust
use std::time::Duration;
use gifs_so::GifsClient;

let anon = GifsClient::anonymous()?;

let custom = GifsClient::builder()
    .api_key("gifs_your_api_key")
    .base_url("https://gifs.so")
    .timeout(Duration::from_secs(5))
    .user_agent("my-service/1.0")
    .build()?;
```

## Laravel for Rust Usage

Register `GifsClient` as a singleton and inject it into route handlers to keep your `GIFS_API_KEY` on the server:

```rust
use gifs_so::{GifsClient, SearchParams};
use laravel::container::{singleton, Inject};
use laravel::prelude::*;

#[singleton]
async fn gifs_client() -> laravel::Result<GifsClient> {
    let client = match std::env::var("GIFS_API_KEY").ok() {
        Some(key) if !key.trim().is_empty() => GifsClient::new(key),
        _ => GifsClient::anonymous(),
    }
    .map_err(|err| laravel::Error::internal(err.to_string()))?;

    Ok(client)
}

#[laravel::query]
pub struct PickerQuery {
    pub q: Option<String>,
    pub category: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

pub async fn search_gifs(
    Query(query): Query<PickerQuery>,
    gifs: Inject<GifsClient>,
) -> laravel::Result<Json<gifs_so::SearchResponse>> {
    let params = SearchParams {
        query: query.q,
        category: query.category,
        limit: query.limit.or(Some(24)),
        offset: query.offset,
    };

    let result = gifs
        .search(&params)
        .await
        .map_err(|err| laravel::Error::internal(err.to_string()))?;

    Ok(Json(result))
}
```

## API Reference

### Client Constructors

| Method | Description |
| --- | --- |
| `GifsClient::new(api_key)` | Authenticated client sending `x-api-key` on every request |
| `GifsClient::anonymous()` | Unauthenticated client for public endpoints within IP rate limits |
| `GifsClient::builder()` | Customize `api_key`, `maybe_api_key`, `base_url`, `timeout`, `user_agent`, and `http_client` |

### Endpoint Methods

| Method | Endpoint | Return Type |
| --- | --- | --- |
| `client.search(&SearchParams)` | `GET /api/rest/gifs` | `Result<SearchResponse, GifsError>` |
| `client.get(id)` | `GET /api/rest/gifs/{id}` | `Result<GifItem, GifsError>` |
| `client.categories()` | `GET /api/rest/categories` | `Result<Vec<Category>, GifsError>` |
| `client.usage()` | `GET /api/rest/usage` | `Result<UsageResponse, GifsError>` |
| `client.stats()` | `GET /api/public/stats` | `Result<PublicStats, GifsError>` |
| `client.health()` | `GET /api/health` | `Result<HealthResponse, GifsError>` |
| `client.tenor_search(&TenorSearchParams)` | `GET /v2/search` | `Result<serde_json::Value, GifsError>` |

### Tenor v2 Compatibility

```rust
use gifs_so::{GifsClient, TenorSearchParams};

let client = GifsClient::anonymous()?;
let payload = client
    .tenor_search(
        &TenorSearchParams::with_query("cat")
            .limit(10)
            .media_filter("gif,mp4"),
    )
    .await?;
```

### URL Validators

Strict byte-level validators for `https://media.gifs.so/assets/<64-hex>.<ext>` URLs:

```rust
use gifs_so::{is_gifs_so_preview_url, is_gifs_so_url, is_gifs_so_video_url};

let gif = "https://media.gifs.so/assets/031079e127788392e8efd1c00256ccc1e715e96b3b38d6d538054a330d0533df.gif";
let png = "https://media.gifs.so/assets/21010a9eba9605a7b9e971e655f44694d662bcd8ae9030c9d0a2afa13a86db48.png";
let mp4 = "https://media.gifs.so/assets/4b184fa9bf297f5c0bd2e2b906c5a7b15a8d50970631ca8cda4ef31cd6a7246a.mp4";

assert!(is_gifs_so_url(gif));          // .gif, .png, .webp, .jpg, .mp4
assert!(is_gifs_so_preview_url(png));  // .png, .webp, .jpg
assert!(is_gifs_so_video_url(mp4));    // .mp4
```

### Error Handling

All operations return `Result<T, GifsError>`:

- `GifsError::InvalidConfig(String)` for bad builder inputs (empty API key, malformed URL, zero timeout)
- `GifsError::InvalidInput(String)` for bad request arguments (empty GIF ID, path separators, `limit == 0`)
- `GifsError::Http(reqwest::Error)` for network, TLS, or timeout failures
- `GifsError::Api { status, code, message, retry_after }` for non-2xx API responses (with helpers `status()`, `is_rate_limited()`, `is_not_found()`, `is_unauthorized()`, `retry_after()`)
- `GifsError::Deserialize(serde_json::Error)` when the response body cannot be decoded

```rust
use gifs_so::{GifsClient, GifsError, SearchParams};

let client = GifsClient::anonymous()?;
match client.search(&SearchParams::with_query("cat")).await {
    Ok(res) => println!("found {} gifs", res.items.len()),
    Err(err) if err.is_rate_limited() => {
        eprintln!("rate limited; retry after {:?}", err.retry_after());
    }
    Err(GifsError::Api { status, message, .. }) => {
        eprintln!("api error {status}: {message}");
    }
    Err(err) => eprintln!("request failed: {err}"),
}
```

## Links

- Website: [gifs.so](https://gifs.so)
- API and SDK Docs: [gifs.so/docs](https://gifs.so/docs)
- Interactive OpenAPI Reference: [gifs.so/api/docs](https://gifs.so/api/docs)
- API Keys: [gifs.so/settings](https://gifs.so/settings)

## License

MIT. See [LICENSE](LICENSE).
