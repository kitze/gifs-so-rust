use gifs_so::{is_gifs_so_preview_url, is_gifs_so_url, is_gifs_so_video_url};

const HASH: &str = "031079e127788392e8efd1c00256ccc1e715e96b3b38d6d538054a330d0533df";

#[test]
fn accepts_valid_live_gifs_so_urls() {
    let gif = format!("https://media.gifs.so/assets/{HASH}.gif");
    let png = "https://media.gifs.so/assets/21010a9eba9605a7b9e971e655f44694d662bcd8ae9030c9d0a2afa13a86db48.png";
    let webp = format!("https://media.gifs.so/assets/{HASH}.webp");
    let jpg = format!("https://media.gifs.so/assets/{HASH}.jpg");
    let mp4 = "https://media.gifs.so/assets/4b184fa9bf297f5c0bd2e2b906c5a7b15a8d50970631ca8cda4ef31cd6a7246a.mp4";

    // is_gifs_so_url matches all 5 asset extensions
    assert!(is_gifs_so_url(&gif));
    assert!(is_gifs_so_url(png));
    assert!(is_gifs_so_url(&webp));
    assert!(is_gifs_so_url(&jpg));
    assert!(is_gifs_so_url(mp4));

    // is_gifs_so_preview_url matches only static image previews (png, webp, jpg)
    assert!(!is_gifs_so_preview_url(&gif));
    assert!(is_gifs_so_preview_url(png));
    assert!(is_gifs_so_preview_url(&webp));
    assert!(is_gifs_so_preview_url(&jpg));
    assert!(!is_gifs_so_preview_url(mp4));

    // is_gifs_so_video_url matches only mp4
    assert!(!is_gifs_so_video_url(&gif));
    assert!(!is_gifs_so_video_url(png));
    assert!(!is_gifs_so_video_url(&webp));
    assert!(!is_gifs_so_video_url(&jpg));
    assert!(is_gifs_so_video_url(mp4));
}

#[test]
fn rejects_malformed_and_untrusted_urls() {
    let short_hash = &HASH[..63];
    let long_hash = format!("{HASH}0");
    let upper_hash = HASH.to_ascii_uppercase();
    let bad_hex_hash = format!("g{}", &HASH[1..]);

    let invalid_cases = [
        "".to_owned(),
        format!("http://media.gifs.so/assets/{HASH}.gif"),
        format!("https://media.gifs.so/assets/{short_hash}.gif"),
        format!("https://media.gifs.so/assets/{long_hash}.gif"),
        format!("https://media.gifs.so/assets/{upper_hash}.gif"),
        format!("https://media.gifs.so/assets/{bad_hex_hash}.gif"),
        format!("https://media.gifs.so/assets/{HASH}.jpeg"),
        format!("https://media.gifs.so/assets/{HASH}.webm"),
        format!("https://media.gifs.so/assets/{HASH}.svg"),
        format!("https://media.gifs.so/assets/{HASH}."),
        format!("https://media.gifs.so/assets/{HASH}"),
        format!("https://media.gifs.so/assets/{HASH}.gif.png"),
        format!("https://media.gifs.so/assets/{HASH}.png.mp4"),
        format!("https://media.gifs.so/assets/{HASH}.gif?v=1"),
        format!("https://media.gifs.so/assets/{HASH}.mp4#t=0"),
        format!("https://media.gifs.so/assets/{HASH}.png/"),
        format!(" https://media.gifs.so/assets/{HASH}.gif"),
        format!("https://media.gifs.so/assets/{HASH}.gif "),
        format!("https://gifs.so/assets/{HASH}.gif"),
        format!("https://media.gifs.so.evil.com/assets/{HASH}.gif"),
        format!("https://evil.com/https://media.gifs.so/assets/{HASH}.gif"),
        format!("https://media.gifs.so/sponsors/{HASH}.png"),
        format!("https://media.gifs.so/assets/../assets/{HASH}.gif"),
    ];

    for url in &invalid_cases {
        assert!(
            !is_gifs_so_url(url),
            "expected is_gifs_so_url to reject: {url}"
        );
        assert!(
            !is_gifs_so_preview_url(url),
            "expected is_gifs_so_preview_url to reject: {url}"
        );
        assert!(
            !is_gifs_so_video_url(url),
            "expected is_gifs_so_video_url to reject: {url}"
        );
    }
}
