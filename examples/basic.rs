use gifs_so::{
    is_gifs_so_preview_url, is_gifs_so_url, is_gifs_so_video_url, GifsClient, SearchParams,
    TenorSearchParams,
};

#[tokio::main]
async fn main() -> Result<(), gifs_so::GifsError> {
    let client = match std::env::var("GIFS_API_KEY") {
        Ok(key) if !key.trim().is_empty() => GifsClient::new(key)?,
        _ => GifsClient::anonymous()?,
    };

    let health = client.health().await?;
    println!("health: ok={} service={:?}", health.ok, health.service);

    let stats = client.stats().await?;
    println!(
        "stats: {} gifs across {} categories",
        stats.total_gifs, stats.total_categories
    );

    let categories = client.categories().await?;
    println!("categories: {} returned", categories.len());

    let results = client
        .search(&SearchParams::with_query("cat").limit(3))
        .await?;
    println!(
        "search: {} items (total {}, next_offset={:?})",
        results.items.len(),
        results.total,
        results.next_offset
    );

    if let Some(first) = results.items.first() {
        let fetched = client.get(&first.id).await?;
        println!(
            "get({}): {} (gif={} preview={} video={})",
            fetched.id,
            fetched.title,
            is_gifs_so_url(&fetched.gif_url),
            is_gifs_so_preview_url(&fetched.thumbnail_url),
            fetched.mp4_url.as_deref().is_some_and(is_gifs_so_video_url)
        );
    }

    let tenor = client
        .tenor_search(&TenorSearchParams::with_query("cat").limit(2))
        .await?;
    let tenor_count = tenor["results"].as_array().map_or(0, Vec::len);
    println!("tenor_search: {tenor_count} results");

    Ok(())
}
