//! Strict, allocation-free validators for `https://media.gifs.so/assets/...` URLs.

const ASSET_PREFIX: &str = "https://media.gifs.so/assets/";
const HASH_LEN: usize = 64;

/// Extracts the file extension if `url` matches
/// `^https://media\.gifs\.so/assets/[a-f0-9]{64}\.<ext>$`.
#[inline]
fn extract_asset_extension(url: &str) -> Option<&str> {
    let rest = url.strip_prefix(ASSET_PREFIX)?;
    let (hash, ext) = rest.split_once('.')?;
    if hash.len() != HASH_LEN {
        return None;
    }
    if !hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    Some(ext)
}

/// Returns `true` if `url` is a valid `gifs.so` R2 asset URL (`.gif`, `.png`, `.webp`, `.jpg`, or `.mp4`).
///
/// Matches `^https://media\.gifs\.so/assets/[a-f0-9]{64}\.(gif|png|webp|jpg|mp4)$`.
///
/// # Examples
///
/// ```
/// use gifs_so::is_gifs_so_url;
///
/// let valid = "https://media.gifs.so/assets/031079e127788392e8efd1c00256ccc1e715e96b3b38d6d538054a330d0533df.gif";
/// assert!(is_gifs_so_url(valid));
/// assert!(!is_gifs_so_url("https://example.com/cat.gif"));
/// ```
#[must_use]
pub fn is_gifs_so_url(url: &str) -> bool {
    matches!(
        extract_asset_extension(url),
        Some("gif" | "png" | "webp" | "jpg" | "mp4")
    )
}

/// Returns `true` if `url` is a valid `gifs.so` static preview/thumbnail URL (`.png`, `.webp`, or `.jpg`).
///
/// Matches `^https://media\.gifs\.so/assets/[a-f0-9]{64}\.(png|webp|jpg)$`.
///
/// # Examples
///
/// ```
/// use gifs_so::is_gifs_so_preview_url;
///
/// let preview = "https://media.gifs.so/assets/21010a9eba9605a7b9e971e655f44694d662bcd8ae9030c9d0a2afa13a86db48.png";
/// assert!(is_gifs_so_preview_url(preview));
/// assert!(!is_gifs_so_preview_url("https://media.gifs.so/assets/031079e127788392e8efd1c00256ccc1e715e96b3b38d6d538054a330d0533df.gif"));
/// ```
#[must_use]
pub fn is_gifs_so_preview_url(url: &str) -> bool {
    matches!(extract_asset_extension(url), Some("png" | "webp" | "jpg"))
}

/// Returns `true` if `url` is a valid `gifs.so` MP4 video URL (`.mp4`).
///
/// Matches `^https://media\.gifs\.so/assets/[a-f0-9]{64}\.mp4$`.
///
/// # Examples
///
/// ```
/// use gifs_so::is_gifs_so_video_url;
///
/// let video = "https://media.gifs.so/assets/4b184fa9bf297f5c0bd2e2b906c5a7b15a8d50970631ca8cda4ef31cd6a7246a.mp4";
/// assert!(is_gifs_so_video_url(video));
/// assert!(!is_gifs_so_video_url("https://media.gifs.so/assets/031079e127788392e8efd1c00256ccc1e715e96b3b38d6d538054a330d0533df.gif"));
/// ```
#[must_use]
pub fn is_gifs_so_video_url(url: &str) -> bool {
    matches!(extract_asset_extension(url), Some("mp4"))
}
