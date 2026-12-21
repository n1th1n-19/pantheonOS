//! Hermes, the PantheonOS API gateway. It sits in front of Athena (llama-server in router mode)
//! with the same OpenAI-style API, and adds two checks: every request needs a bearer token, and a
//! request that would load a catalog model too big for free memory is refused before Athena tries.

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use mimir::{Cache, Catalog, Model, check_fit, mem_available};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;

/// Largest request body Hermes reads (chat histories, not file uploads).
const MAX_BODY: usize = 16 << 20;

pub struct Config {
    /// Accepted bearer tokens.
    pub tokens: Vec<String>,
    /// Athena's address, such as `http://127.0.0.1:8080`.
    pub upstream: String,
    /// `/proc/meminfo` (another file in tests).
    pub meminfo: PathBuf,
    /// The context Athena loads models with (its `-c`), for the fit check.
    pub ctx: u32,
}

struct Hermes {
    config: Config,
    catalog: Catalog,
    client: reqwest::Client,
}

/// Tokens from a tokens file: one per line; blank lines and `#` comments are skipped.
pub fn parse_tokens(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect()
}

pub fn app(config: Config) -> Router {
    let state = Arc::new(Hermes {
        config,
        catalog: Catalog::builtin(),
        client: reqwest::Client::new(),
    });
    Router::new().fallback(handle).with_state(state)
}

fn error(status: StatusCode, code: &str, message: &str) -> Response {
    let body =
        json!({"error": {"message": message, "type": "invalid_request_error", "code": code}});
    (status, axum::Json(body)).into_response()
}

/// Compares in time that depends only on the length, so a token cannot be guessed byte by byte.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |acc, (x, y)| acc | (x ^ y))
            == 0
}

fn authorized(headers: &HeaderMap, tokens: &[String]) -> bool {
    let Some(given) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    else {
        return false;
    };
    tokens.iter().fold(false, |ok, t| ok | same(given, t))
}

fn need(model: &Model, ctx: u32) -> u64 {
    check_fit(model, ctx, Cache::Q8_0, 0).need
}

impl Hermes {
    /// Refuses a request for a catalog model that is not loaded and would not fit. Memory of the
    /// models Athena unloads first (it keeps one at a time) counts as free. When Athena's model
    /// list or the memory figure cannot be read, the request goes through and Athena decides.
    async fn too_big(&self, id: &str) -> Option<Response> {
        let model = self.catalog.get(id)?;
        let bytes = self
            .client
            .get(format!("{}/v1/models", self.config.upstream))
            .send()
            .await
            .ok()?
            .bytes()
            .await
            .ok()?;
        let list: Value = serde_json::from_slice(&bytes).ok()?;
        let loaded: Vec<&str> = list["data"]
            .as_array()?
            .iter()
            .filter(|m| m["status"]["value"] == "loaded")
            .filter_map(|m| m["id"].as_str())
            .collect();
        if loaded.contains(&id) {
            return None;
        }
        let freed: u64 = loaded
            .iter()
            .filter_map(|other| self.catalog.get(other))
            .map(|m| need(m, self.config.ctx))
            .sum();
        let meminfo = std::fs::read_to_string(&self.config.meminfo).ok()?;
        let available = mem_available(&meminfo)? + freed;
        let fit = check_fit(model, self.config.ctx, Cache::Q8_0, available);
        if fit.fits {
            return None;
        }
        let message = format!(
            "{id} needs {} MiB and only {} MiB available; try a smaller model",
            fit.need >> 20,
            fit.available >> 20
        );
        Some(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "insufficient_memory",
            &message,
        ))
    }

    async fn forward(
        &self,
        method: Method,
        path: &str,
        headers: HeaderMap,
        body: Vec<u8>,
    ) -> Response {
        let mut req = self
            .client
            .request(method, format!("{}{path}", self.config.upstream))
            .body(body);
        for (name, value) in &headers {
            // the token stays with Hermes; reqwest sets the host
            if name != header::AUTHORIZATION && name != header::HOST {
                req = req.header(name, value);
            }
        }
        let res = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                return error(
                    StatusCode::BAD_GATEWAY,
                    "athena_unreachable",
                    &format!("Athena did not answer: {e}"),
                );
            }
        };
        let mut out = Response::builder().status(res.status());
        if let Some(t) = res.headers().get(header::CONTENT_TYPE) {
            out = out.header(header::CONTENT_TYPE, t);
        }
        out.body(Body::from_stream(res.bytes_stream()))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
    }
}

async fn handle(State(h): State<Arc<Hermes>>, req: Request<Body>) -> Response {
    if !authorized(req.headers(), &h.config.tokens) {
        return error(
            StatusCode::UNAUTHORIZED,
            "invalid_api_key",
            "missing or wrong token (Authorization: Bearer TOKEN)",
        );
    }
    let (parts, body) = req.into_parts();
    let Ok(body) = axum::body::to_bytes(body, MAX_BODY).await else {
        return error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "request_too_large",
            "request body over 16 MiB",
        );
    };
    // any request naming a model may load it
    if parts.method == Method::POST
        && let Some(id) = serde_json::from_slice::<Value>(&body)
            .ok()
            .and_then(|v| v["model"].as_str().map(String::from))
        && let Some(refusal) = h.too_big(&id).await
    {
        return refusal;
    }
    let path = parts
        .uri
        .path_and_query()
        .map_or("/", |p| p.as_str())
        .to_string();
    h.forward(parts.method, &path, parts.headers, body.to_vec())
        .await
}
