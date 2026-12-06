//! Official async Rust SDK for the [`gifs.so`](https://gifs.so) reaction GIF REST API.
//!
//! # Quick Start
//!
//! ```no_run
//! use gifs_so::{GifsClient, SearchParams};
//!
//! # async fn run() -> Result<(), gifs_so::GifsError> {
//! let client = GifsClient::new("gifs_your_api_key")?;
//! let results = client
//!     .search(&SearchParams::with_query("celebrate").limit(12))
//!     .await?;
//!
//! for gif in results.items {
//!     println!("{}: {}", gif.title, gif.gif_url);
//! }
//! # Ok(())
//! # }
//! ```

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod client;
pub mod error;
pub mod types;
pub mod url;

pub use crate::client::{
    GifsClient, GifsClientBuilder, DEFAULT_BASE_URL, DEFAULT_TIMEOUT, DEFAULT_USER_AGENT,
};
pub use crate::error::GifsError;
pub use crate::types::{
    Category, GifItem, HealthResponse, PublicStats, SearchParams, SearchResponse, SponsorPlacement,
    TenorSearchParams, UsageBucket, UsageDaily, UsageResponse,
};
pub use crate::url::{is_gifs_so_preview_url, is_gifs_so_url, is_gifs_so_video_url};
