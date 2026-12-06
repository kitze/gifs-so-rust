use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gifs_so::{
    GifsClient, GifsError, SearchParams, TenorSearchParams, UsageResponse, DEFAULT_BASE_URL,
    DEFAULT_USER_AGENT,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Debug, Clone)]
struct RecordedRequest {
    method: String,
    target: String,
    headers: HashMap<String, String>,
}

#[derive(Debug, Clone)]
struct MockResponse {
    status: u16,
    reason: &'static str,
    headers: Vec<(String, String)>,
    body: String,
    delay: Option<Duration>,
}

impl MockResponse {
    fn json(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            reason: reason_phrase(status),
            headers: vec![("content-type".to_owned(), "application/json".to_owned())],
            body: body.into(),
            delay: None,
        }
    }

    fn text(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            reason: reason_phrase(status),
            headers: vec![("content-type".to_owned(), "text/plain".to_owned())],
            body: body.into(),
            delay: None,
        }
    }

    fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = Some(delay);
        self
    }
}

fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        _ => "Unknown",
    }
}

struct MockServer {
    base_url: String,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
    _handle: tokio::task::JoinHandle<()>,
}

impl MockServer {
    async fn start<F>(handler: F) -> Self
    where
        F: Fn(&RecordedRequest) -> MockResponse + Send + Sync + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback listener");
        let addr = listener.local_addr().expect("local addr");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&requests);
        let handler = Arc::new(handler);

        let handle = tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let recorded = Arc::clone(&recorded);
                let handler = Arc::clone(&handler);
                tokio::spawn(async move {
                    let mut buf = Vec::with_capacity(2048);
                    let mut chunk = [0u8; 1024];
                    loop {
                        match stream.read(&mut chunk).await {
                            Ok(0) => break,
                            Ok(n) => {
                                buf.extend_from_slice(&chunk[..n]);
                                if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                                    break;
                                }
                            }
                            Err(_) => return,
                        }
                    }

                    let raw = String::from_utf8_lossy(&buf);
                    let mut lines = raw.split("\r\n");
                    let Some(request_line) = lines.next() else {
                        return;
                    };
                    let mut parts = request_line.split_whitespace();
                    let method = parts.next().unwrap_or_default().to_owned();
                    let target = parts.next().unwrap_or_default().to_owned();

                    let mut headers = HashMap::new();
                    for line in lines {
                        if line.is_empty() {
                            break;
                        }
                        if let Some((k, v)) = line.split_once(':') {
                            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
                        }
                    }

                    let req = RecordedRequest {
                        method,
                        target,
                        headers,
                    };
                    let resp = handler(&req);
                    recorded.lock().expect("lock requests").push(req);

                    if let Some(delay) = resp.delay {
                        tokio::time::sleep(delay).await;
                    }

                    let mut wire = format!(
                        "HTTP/1.1 {} {}\r\nContent-Length: {}\r\nConnection: close\r\n",
                        resp.status,
                        resp.reason,
                        resp.body.len()
                    );
                    for (k, v) in &resp.headers {
                        wire.push_str(&format!("{k}: {v}\r\n"));
                    }
                    wire.push_str("\r\n");
                    wire.push_str(&resp.body);

                    let _ = stream.write_all(wire.as_bytes()).await;
                    let _ = stream.shutdown().await;
                });
            }
        });

        Self {
            base_url: format!("http://{addr}"),
            requests,
            _handle: handle,
        }
    }

    fn take_requests(&self) -> Vec<RecordedRequest> {
        self.requests.lock().expect("lock requests").clone()
    }
}

#[test]
fn debug_impl_redacts_api_key() {
    let secret = "gifs_live_super_secret_987654321";
    let builder = GifsClient::builder().api_key(secret);
    let builder_debug = format!("{builder:?}");
    assert!(builder_debug.contains("<redacted>"), "{builder_debug}");
    assert!(!builder_debug.contains(secret), "{builder_debug}");
    assert!(!builder_debug.contains("super_secret"), "{builder_debug}");

    let client = builder.build().expect("build client");
    let client_debug = format!("{client:?}");
    assert!(client_debug.contains("<redacted>"), "{client_debug}");
    assert!(!client_debug.contains(secret), "{client_debug}");
    assert!(!client_debug.contains("super_secret"), "{client_debug}");
    assert!(client.has_api_key());
    assert_eq!(client.base_url(), DEFAULT_BASE_URL);

    let anon = GifsClient::anonymous().expect("anonymous client");
    let anon_debug = format!("{anon:?}");
    assert!(!anon_debug.contains("<redacted>"), "{anon_debug}");
    assert!(anon_debug.contains("api_key: None"), "{anon_debug}");
    assert!(!anon.has_api_key());
}

#[test]
fn builder_validates_configuration() {
    assert!(matches!(
        GifsClient::new(""),
        Err(GifsError::InvalidConfig(_))
    ));
    assert!(matches!(
        GifsClient::new("   "),
        Err(GifsError::InvalidConfig(_))
    ));
    assert!(matches!(
        GifsClient::new("gifs_bad\r\nheader"),
        Err(GifsError::InvalidConfig(_))
    ));
    assert!(matches!(
        GifsClient::builder().base_url("").build(),
        Err(GifsError::InvalidConfig(_))
    ));
    assert!(matches!(
        GifsClient::builder().base_url("ftp://gifs.so").build(),
        Err(GifsError::InvalidConfig(_))
    ));
    assert!(matches!(
        GifsClient::builder().base_url("not a url").build(),
        Err(GifsError::InvalidConfig(_))
    ));
    assert!(matches!(
        GifsClient::builder()
            .base_url("https://gifs.so?unexpected=1")
            .build(),
        Err(GifsError::InvalidConfig(_))
    ));
    assert!(matches!(
        GifsClient::builder().timeout(Duration::ZERO).build(),
        Err(GifsError::InvalidConfig(_))
    ));
    assert!(matches!(
        GifsClient::builder().user_agent("   ").build(),
        Err(GifsError::InvalidConfig(_))
    ));

    let client = GifsClient::builder()
        .maybe_api_key(Option::<String>::None)
        .base_url("https://gifs.so///")
        .build()
        .expect("valid builder");
    assert_eq!(client.base_url(), "https://gifs.so");
    assert!(!client.has_api_key());
}

#[tokio::test]
async fn search_sends_params_and_parses_live_shape() {
    let server = MockServer::start(|_| {
        MockResponse::json(
            200,
            r#"{
                "items": [
                    {
                        "id": "16754054616247640902",
                        "title": "Cat Kitty GIF",
                        "description": "A gray kitten sits with an intensely grumpy stare.",
                        "tags": ["cat", "angry"],
                        "sourceUrl": "https://tenor.com/view/cat-kitty-16754054616247640902",
                        "width": 281,
                        "height": 498,
                        "gifUrl": "https://media.gifs.so/assets/031079e127788392e8efd1c00256ccc1e715e96b3b38d6d538054a330d0533df.gif",
                        "mp4Url": "https://media.gifs.so/assets/4b184fa9bf297f5c0bd2e2b906c5a7b15a8d50970631ca8cda4ef31cd6a7246a.mp4",
                        "thumbnailUrl": "https://media.gifs.so/assets/21010a9eba9605a7b9e971e655f44694d662bcd8ae9030c9d0a2afa13a86db48.png"
                    },
                    {
                        "id": "gif-null-fields",
                        "title": "Minimal GIF",
                        "description": null,
                        "tags": null,
                        "sourceUrl": null,
                        "width": 320,
                        "height": 240,
                        "gifUrl": "https://media.gifs.so/assets/031079e127788392e8efd1c00256ccc1e715e96b3b38d6d538054a330d0533df.gif",
                        "mp4Url": null,
                        "thumbnailUrl": "https://media.gifs.so/assets/21010a9eba9605a7b9e971e655f44694d662bcd8ae9030c9d0a2afa13a86db48.png"
                    }
                ],
                "sponsors": [
                    {
                        "id": "sp_1",
                        "name": "AppSumo",
                        "description": "Software deals",
                        "url": "https://appsumo.com/",
                        "imageUrl": "https://media.gifs.so/sponsors/kitze-io/appsumo.png",
                        "layout": "bold",
                        "plan": "standard",
                        "sponsored": true,
                        "intentMatched": false
                    }
                ],
                "nextOffset": 12,
                "rankingVersion": "catalog",
                "total": 10000
            }"#,
        )
    })
    .await;

    let client = GifsClient::builder()
        .api_key("gifs_test_key_123")
        .base_url(&server.base_url)
        .user_agent("my-app/1.2.3")
        .build()
        .expect("build client");

    let params = SearchParams::with_query("happy cat")
        .category("angry")
        .limit(12)
        .offset(24);
    let resp = client.search(&params).await.expect("search succeeds");

    assert_eq!(resp.total, 10_000);
    assert_eq!(resp.next_offset, Some(12));
    assert_eq!(resp.ranking_version, "catalog");
    assert_eq!(resp.items.len(), 2);
    assert_eq!(resp.items[0].id, "16754054616247640902");
    assert_eq!(resp.items[0].width, 281);
    assert_eq!(resp.items[0].height, 498);
    assert!(resp.items[0].mp4_url.is_some());
    assert_eq!(resp.items[1].description, "");
    assert!(resp.items[1].tags.is_empty());
    assert_eq!(resp.items[1].mp4_url, None);
    assert_eq!(resp.sponsors.len(), 1);
    assert_eq!(resp.sponsors[0].name, "AppSumo");
    assert!(resp.sponsors[0].sponsored);
    assert_eq!(resp.sponsors[0].click_url, None);

    let reqs = server.take_requests();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].method, "GET");
    assert_eq!(
        reqs[0].target,
        "/api/rest/gifs?query=happy+cat&category=angry&limit=12&offset=24"
    );
    assert_eq!(
        reqs[0].headers.get("x-api-key").map(String::as_str),
        Some("gifs_test_key_123")
    );
    assert_eq!(
        reqs[0].headers.get("user-agent").map(String::as_str),
        Some("my-app/1.2.3")
    );
    assert_eq!(
        reqs[0].headers.get("accept").map(String::as_str),
        Some("application/json")
    );
}

#[tokio::test]
async fn search_empty_params_and_zero_limit_validation() {
    let server = MockServer::start(|_| {
        MockResponse::json(
            200,
            r#"{"items":[],"sponsors":[],"nextOffset":null,"rankingVersion":"catalog","total":0}"#,
        )
    })
    .await;

    let client = GifsClient::builder()
        .base_url(&server.base_url)
        .build()
        .expect("build anonymous client");

    let zero_err = client
        .search(&SearchParams::new().limit(0))
        .await
        .expect_err("limit 0 should fail");
    assert!(matches!(zero_err, GifsError::InvalidInput(_)));
    assert!(server.take_requests().is_empty());

    let res = client
        .search(&SearchParams::default())
        .await
        .expect("empty search succeeds");
    assert!(res.items.is_empty());
    assert_eq!(res.next_offset, None);

    let reqs = server.take_requests();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].target, "/api/rest/gifs");
    assert!(!reqs[0].headers.contains_key("x-api-key"));
    assert_eq!(
        reqs[0].headers.get("user-agent").map(String::as_str),
        Some(DEFAULT_USER_AGENT)
    );
}

#[tokio::test]
async fn get_gif_and_invalid_id_rejection() {
    let server = MockServer::start(|_| {
        MockResponse::json(
            200,
            r#"{
                "id": "16754054616247640902",
                "title": "Cat Kitty GIF",
                "description": "Grumpy kitten",
                "tags": ["cat"],
                "sourceUrl": "https://tenor.com/view/cat-16754054616247640902",
                "width": 281,
                "height": 498,
                "gifUrl": "https://media.gifs.so/assets/031079e127788392e8efd1c00256ccc1e715e96b3b38d6d538054a330d0533df.gif",
                "mp4Url": null,
                "thumbnailUrl": "https://media.gifs.so/assets/21010a9eba9605a7b9e971e655f44694d662bcd8ae9030c9d0a2afa13a86db48.png"
            }"#,
        )
    })
    .await;

    let client = GifsClient::builder()
        .base_url(&server.base_url)
        .build()
        .expect("build client");

    for bad_id in ["", "   ", ".", "..", "a/b", "a\\b", "id?x=1", "id#frag"] {
        let err = client
            .get(bad_id)
            .await
            .expect_err(&format!("id {bad_id:?} should be rejected"));
        assert!(matches!(err, GifsError::InvalidInput(_)));
    }
    assert!(server.take_requests().is_empty());

    let gif = client
        .get("16754054616247640902")
        .await
        .expect("get gif succeeds");
    assert_eq!(gif.id, "16754054616247640902");
    assert_eq!(gif.title, "Cat Kitty GIF");

    let reqs = server.take_requests();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].target, "/api/rest/gifs/16754054616247640902");
}

#[tokio::test]
async fn categories_stats_health_and_subpath_base_url() {
    let server = MockServer::start(|req| match req.target.as_str() {
        "/proxy/api/rest/categories" => MockResponse::json(
            200,
            r#"[{
                "id": "angry",
                "name": "angry",
                "count": 1434,
                "cover": {
                    "id": "16754054616247640902",
                    "title": "Cat Kitty GIF",
                    "description": "Grumpy kitten",
                    "tags": ["cat"],
                    "sourceUrl": "https://tenor.com/view/cat-16754054616247640902",
                    "width": 281,
                    "height": 498,
                    "gifUrl": "https://media.gifs.so/assets/031079e127788392e8efd1c00256ccc1e715e96b3b38d6d538054a330d0533df.gif",
                    "mp4Url": "https://media.gifs.so/assets/4b184fa9bf297f5c0bd2e2b906c5a7b15a8d50970631ca8cda4ef31cd6a7246a.mp4",
                    "thumbnailUrl": "https://media.gifs.so/assets/21010a9eba9605a7b9e971e655f44694d662bcd8ae9030c9d0a2afa13a86db48.png"
                }
            }]"#,
        ),
        "/proxy/api/public/stats" => MockResponse::json(
            200,
            r#"{
                "totalGifs": 1962033,
                "totalCategories": 56,
                "rankingVersion": "catalog",
                "monthlyVisitors": 13605,
                "monthlyPageviews": 14471,
                "recentVisitors": 3,
                "recentPageviews": 3,
                "updatedAt": "2026-12-04T22:05:00Z"
            }"#,
        ),
        "/proxy/api/health" => {
            MockResponse::json(200, r#"{"ok":true,"service":"gifs.so-laravel-rust"}"#)
        }
        other => MockResponse::json(404, format!(r#"{{"message":"unexpected path {other}"}}"#)),
    })
    .await;

    let client = GifsClient::builder()
        .base_url(format!("{}/proxy/", server.base_url))
        .http_client(reqwest::Client::new())
        .build()
        .expect("build client");

    let cats = client.categories().await.expect("categories");
    assert_eq!(cats.len(), 1);
    assert_eq!(cats[0].id, "angry");
    assert_eq!(cats[0].count, 1434);
    assert_eq!(cats[0].cover.id, "16754054616247640902");

    let stats = client.stats().await.expect("stats");
    assert_eq!(stats.total_gifs, 1_962_033);
    assert_eq!(stats.total_categories, 56);
    assert_eq!(stats.recent_pageviews, Some(3));
    assert_eq!(stats.updated_at, "2026-12-04T22:05:00Z");

    let health = client.health().await.expect("health");
    assert!(health.ok);
    assert_eq!(health.service.as_deref(), Some("gifs.so-laravel-rust"));
}

#[tokio::test]
async fn usage_deserializes_live_and_camel_case_payloads() {
    let server = MockServer::start(|req| {
        if req.headers.get("x-api-key").map(String::as_str) != Some("gifs_pro_key") {
            return MockResponse::json(401, r#"{"message":"Unauthorized"}"#);
        }
        MockResponse::json(
            200,
            r#"{
                "plan": "pro",
                "planName": "Pro",
                "dayConsumed": 42,
                "dayLimit": 50000,
                "minuteLimit": 300,
                "day": "2026-12-06",
                "daily": [
                    {
                        "id": 1,
                        "user_id": 7,
                        "day": "2026-12-06",
                        "transport": "rest",
                        "operation": "gifs.search",
                        "requests": 42
                    }
                ],
                "buckets": [
                    {
                        "id": 10,
                        "owner_id": "7",
                        "api_key_id": 99,
                        "day": "2026-12-06",
                        "transport": "rest",
                        "operation": "gifs.search",
                        "requests": 42
                    }
                ]
            }"#,
        )
    })
    .await;

    let anon = GifsClient::builder()
        .base_url(&server.base_url)
        .build()
        .expect("anon client");
    let unauth = anon.usage().await.expect_err("anon usage should 401");
    assert!(unauth.is_unauthorized());
    assert_eq!(unauth.status(), Some(401));

    let authed = GifsClient::builder()
        .api_key("gifs_pro_key")
        .base_url(&server.base_url)
        .build()
        .expect("authed client");
    let usage = authed.usage().await.expect("usage succeeds");
    assert_eq!(usage.plan, "pro");
    assert_eq!(usage.plan_name, "Pro");
    assert_eq!(usage.day_consumed, 42);
    assert_eq!(usage.day_limit, 50_000);
    assert_eq!(usage.minute_limit, 300);
    assert_eq!(usage.daily.len(), 1);
    assert_eq!(usage.daily[0].user_id, 7);
    assert_eq!(usage.buckets.len(), 1);
    assert_eq!(usage.buckets[0].owner_id, "7");
    assert_eq!(usage.buckets[0].api_key_id, 99);

    // Also verify camelCase aliases on nested rows deserialize cleanly
    let camel_json = r#"{
        "plan": "free",
        "planName": "Free",
        "dayConsumed": 1,
        "dayLimit": 1000,
        "minuteLimit": 60,
        "day": "2026-12-06",
        "daily": [{"id": 2, "userId": 8, "day": "2026-12-06", "transport": "mcp", "operation": "search", "requests": 1}],
        "buckets": [{"id": 11, "ownerId": "8", "apiKeyId": 5, "day": "2026-12-06", "transport": "mcp", "operation": "search", "requests": 1}]
    }"#;
    let parsed: UsageResponse = serde_json::from_str(camel_json).expect("camelCase aliases work");
    assert_eq!(parsed.daily[0].user_id, 8);
    assert_eq!(parsed.buckets[0].owner_id, "8");
    assert_eq!(parsed.buckets[0].api_key_id, 5);
}

#[tokio::test]
async fn tenor_search_sends_all_query_params_and_returns_json_value() {
    let server = MockServer::start(|_| {
        MockResponse::json(
            200,
            r#"{
                "results": [
                    {
                        "id": "16754054616247640902",
                        "title": "Cat Kitty GIF",
                        "media_formats": {
                            "gif": {
                                "url": "https://media.gifs.so/assets/031079e127788392e8efd1c00256ccc1e715e96b3b38d6d538054a330d0533df.gif",
                                "dims": [281, 498]
                            }
                        }
                    }
                ],
                "next": "10"
            }"#,
        )
    })
    .await;

    let client = GifsClient::builder()
        .api_key("gifs_tenor_key")
        .base_url(&server.base_url)
        .build()
        .expect("build client");

    let zero_err = client
        .tenor_search(&TenorSearchParams::new().limit(0))
        .await
        .expect_err("limit 0 rejected");
    assert!(matches!(zero_err, GifsError::InvalidInput(_)));

    let params = TenorSearchParams::with_query("cat")
        .limit(10)
        .pos("20")
        .media_filter("gif,mp4")
        .content_filter("high")
        .random(true)
        .locale("en_US")
        .client_key("my_app");

    let payload = client
        .tenor_search(&params)
        .await
        .expect("tenor_search succeeds");
    assert_eq!(payload["next"], "10");
    assert_eq!(payload["results"][0]["id"], "16754054616247640902");

    let reqs = server.take_requests();
    assert_eq!(reqs.len(), 1);
    assert_eq!(
        reqs[0].target,
        "/v2/search?q=cat&limit=10&pos=20&media_filter=gif%2Cmp4&contentfilter=high&random=true&locale=en_US&client_key=my_app"
    );
    assert_eq!(
        reqs[0].headers.get("x-api-key").map(String::as_str),
        Some("gifs_tenor_key")
    );
}

#[tokio::test]
async fn api_error_variants_retry_after_and_deserialize_error() {
    let server = MockServer::start(|req| match req.target.as_str() {
        "/api/rest/gifs/missing" => MockResponse::json(404, r#"{"message":"Not Found"}"#),
        "/api/rest/gifs?query=rate" => MockResponse::json(
            429,
            r#"{"error":"Rate limit exceeded","upgradeUrl":"https://gifs.so/pricing"}"#,
        )
        .with_header("Retry-After", "42"),
        "/api/rest/gifs?query=coded" => MockResponse::json(
            400,
            r#"{"code":"INVALID_QUERY","message":"Query exceeds max length"}"#,
        ),
        "/api/rest/gifs?query=gateway" => MockResponse::text(502, "Bad Gateway from upstream"),
        "/api/health" => MockResponse::json(200, "not valid json"),
        _ => MockResponse::json(200, "{}"),
    })
    .await;

    let client = GifsClient::builder()
        .base_url(&server.base_url)
        .build()
        .expect("build client");

    // 404 Not Found
    let err404 = client.get("missing").await.expect_err("404 expected");
    assert!(err404.is_not_found());
    assert_eq!(err404.status(), Some(404));
    assert_eq!(err404.retry_after(), None);
    assert!(err404.to_string().contains("Not Found"));

    // 429 Rate limit + Retry-After
    let err429 = client
        .search(&SearchParams::with_query("rate"))
        .await
        .expect_err("429 expected");
    assert!(err429.is_rate_limited());
    assert_eq!(err429.status(), Some(429));
    assert_eq!(err429.retry_after(), Some(Duration::from_secs(42)));
    assert!(err429.to_string().contains("Rate limit exceeded"));

    // Structured error with code
    let err_coded = client
        .search(&SearchParams::with_query("coded"))
        .await
        .expect_err("400 expected");
    match &err_coded {
        GifsError::Api {
            status,
            code,
            message,
            retry_after,
        } => {
            assert_eq!(*status, 400);
            assert_eq!(code.as_deref(), Some("INVALID_QUERY"));
            assert_eq!(message, "Query exceeds max length");
            assert_eq!(*retry_after, None);
        }
        other => panic!("expected Api error, got {other:?}"),
    }
    assert!(err_coded.to_string().contains("INVALID_QUERY"));

    // Non-JSON plain text error
    let err502 = client
        .search(&SearchParams::with_query("gateway"))
        .await
        .expect_err("502 expected");
    assert_eq!(err502.status(), Some(502));
    assert!(err502.to_string().contains("Bad Gateway from upstream"));

    // Deserialize error on 200 OK
    let err_decode = client.health().await.expect_err("bad json expected");
    assert!(matches!(err_decode, GifsError::Deserialize(_)));
    assert_eq!(err_decode.status(), None);
}

#[tokio::test]
async fn request_timeout_returns_http_error() {
    let server = MockServer::start(|_| {
        MockResponse::json(200, r#"{"ok":true}"#).with_delay(Duration::from_millis(300))
    })
    .await;

    let client = GifsClient::builder()
        .base_url(&server.base_url)
        .timeout(Duration::from_millis(60))
        .build()
        .expect("build client");

    let err = client.health().await.expect_err("timeout expected");
    match err {
        GifsError::Http(inner) => assert!(inner.is_timeout(), "expected timeout, got {inner:?}"),
        other => panic!("expected GifsError::Http timeout, got {other:?}"),
    }
}
