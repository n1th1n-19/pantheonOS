use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::routing::{get, post};
use hermes::{Config, app, parse_tokens};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// A fake Athena: `/v1/models` reports `loaded` as loaded and the rest unloaded; chat requests
/// are counted and answered with a body sent in two chunks.
async fn athena(loaded: &'static str) -> (String, Arc<AtomicU32>) {
    let calls = Arc::new(AtomicU32::new(0));
    let models = move || async move {
        let data: Vec<_> = ["qwen3.5-0.8b", "qwen3.5-2b", "lfm2.5-1.2b"]
            .iter()
            .map(|id| {
                let v = if *id == loaded { "loaded" } else { "unloaded" };
                serde_json::json!({"id": id, "status": {"value": v}})
            })
            .collect();
        axum::Json(serde_json::json!({"object": "list", "data": data}))
    };
    let chat = |State(calls): State<Arc<AtomicU32>>| async move {
        calls.fetch_add(1, Ordering::SeqCst);
        let chunks = futures_util::stream::iter(["data: one\n\n", "data: two\n\n"])
            .map(Ok::<_, std::io::Error>);
        Body::from_stream(chunks)
    };
    let r = Router::new()
        .route("/v1/models", get(models))
        .route("/v1/chat/completions", post(chat))
        .with_state(calls.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, r).await.unwrap() });
    (url, calls)
}

use futures_util::StreamExt;

static N: AtomicU32 = AtomicU32::new(0);

fn meminfo(mib: u64) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!(
        "hermes-meminfo-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::write(&p, format!("MemAvailable: {} kB\n", mib * 1024)).unwrap();
    p
}

async fn hermes(upstream: String, mem_mib: u64) -> String {
    let config = Config {
        tokens: vec!["sekret".into()],
        upstream,
        meminfo: meminfo(mem_mib),
        ctx: 4096,
    };
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app(config)).await.unwrap() });
    url
}

async fn chat(url: &str, token: Option<&str>, model: &str) -> (u16, String) {
    let mut req = reqwest::Client::new()
        .post(format!("{url}/v1/chat/completions"))
        .body(format!(r#"{{"model":"{model}","messages":[]}}"#));
    if let Some(t) = token {
        req = req.header("Authorization", format!("Bearer {t}"));
    }
    let res = req.send().await.unwrap();
    (res.status().as_u16(), res.text().await.unwrap())
}

#[tokio::test]
async fn no_token_or_a_wrong_one_gets_401_and_never_reaches_athena() {
    let (up, calls) = athena("").await;
    let h = hermes(up, 3000).await;
    let (status, body) = chat(&h, None, "qwen3.5-0.8b").await;
    assert_eq!(status, 401);
    assert!(body.contains("invalid_api_key"), "{body}");
    assert_eq!(chat(&h, Some("guess"), "qwen3.5-0.8b").await.0, 401);
    let res = reqwest::get(format!("{h}/v1/models")).await.unwrap();
    assert_eq!(res.status().as_u16(), 401);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_good_token_reaches_athena_and_the_answer_streams_back() {
    let (up, calls) = athena("").await;
    let h = hermes(up, 3000).await;
    let (status, body) = chat(&h, Some("sekret"), "qwen3.5-0.8b").await;
    assert_eq!(status, 200);
    assert_eq!(body, "data: one\n\ndata: two\n\n");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let models = reqwest::Client::new()
        .get(format!("{h}/v1/models"))
        .bearer_auth("sekret")
        .send()
        .await
        .unwrap();
    assert_eq!(models.status().as_u16(), 200);
    assert!(models.text().await.unwrap().contains("lfm2.5-1.2b"));
}

#[tokio::test]
async fn a_model_too_big_for_free_memory_is_refused_with_the_numbers() {
    let (up, calls) = athena("").await;
    let h = hermes(up, 500).await;
    let (status, body) = chat(&h, Some("sekret"), "qwen3.5-2b").await;
    assert_eq!(status, 503);
    assert!(body.contains("insufficient_memory"), "{body}");
    assert!(body.contains("500 MiB available"), "{body}");
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_loaded_model_is_not_checked_again() {
    let (up, calls) = athena("qwen3.5-2b").await;
    let h = hermes(up, 500).await;
    assert_eq!(chat(&h, Some("sekret"), "qwen3.5-2b").await.0, 200);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn memory_of_the_model_athena_will_unload_counts_as_free() {
    // qwen3.5-2b needs about 2 GB; lfm2.5-1.2b, loaded now, is unloaded to make room
    let (up, _) = athena("lfm2.5-1.2b").await;
    let h = hermes(up.clone(), 1500).await;
    assert_eq!(chat(&h, Some("sekret"), "qwen3.5-2b").await.0, 200);
    let (up, _) = athena("").await;
    let h = hermes(up, 1500).await;
    assert_eq!(chat(&h, Some("sekret"), "qwen3.5-2b").await.0, 503);
}

#[test]
fn tokens_file_skips_comments_and_blank_lines() {
    assert_eq!(
        parse_tokens("# for the laptop\nabc123\n\n  def456  \n"),
        vec!["abc123", "def456"]
    );
    assert!(parse_tokens("# none yet\n").is_empty());
}
