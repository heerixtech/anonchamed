use crate::store::{ContentId, Store};
use anyhow::{ensure, Context, Result};
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    net::SocketAddr,
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::{mpsc, oneshot},
    task::JoinHandle,
};
use tower_http::cors::CorsLayer;

const EVENT_LIMIT: usize = 12_288;
pub(crate) const MEDIA_LIMIT: usize = 300_000;

pub struct BrowserConfig {
    pub listen: SocketAddr,
    pub origin: String,
    pub denied_words: Vec<String>,
}

pub struct Gateway {
    pub requests: mpsc::Receiver<Request>,
    task: JoinHandle<()>,
}

impl Drop for Gateway {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Clone)]
struct GatewayState {
    requests: mpsc::Sender<Request>,
    origin: HeaderValue,
}

pub enum Request {
    Index(oneshot::Sender<Response>),
    Read(ContentId, oneshot::Sender<Response>),
    Write(Bytes, oneshot::Sender<Response>),
}

pub async fn listen(config: &BrowserConfig) -> Result<Gateway> {
    ensure!(
        config.listen.ip().is_loopback(),
        "browser listener must bind to a loopback address"
    );
    let origin = HeaderValue::from_str(&config.origin).context("invalid web origin")?;
    ensure!(
        (config.origin.starts_with("http://") || config.origin.starts_with("https://"))
            && !config.origin.ends_with('/'),
        "web origin must be an HTTP origin with no trailing slash"
    );
    ensure!(
        config.denied_words.len() <= 32
            && config
                .denied_words
                .iter()
                .all(|word| !word.trim().is_empty() && word.len() <= 80),
        "provide at most 32 nonempty deny words of up to 80 bytes"
    );
    let listener = TcpListener::bind(config.listen).await?;
    eprintln!("WEB http://{}", listener.local_addr()?);
    let (sender, requests) = mpsc::channel(16);
    let app = Router::new()
        .route("/v1/index", get(index))
        .route("/v1/objects/{id}", get(read))
        .route("/v1/objects", post(write))
        .layer(DefaultBodyLimit::max(MEDIA_LIMIT))
        .layer(
            CorsLayer::new()
                .allow_origin(origin.clone())
                .allow_methods([Method::GET, Method::POST])
                .allow_headers([header::CONTENT_TYPE]),
        )
        .with_state(GatewayState {
            requests: sender,
            origin,
        });
    let task = tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, app).await {
            eprintln!("browser listener failed: {error}");
        }
    });
    Ok(Gateway { requests, task })
}

async fn dispatch(
    state: GatewayState,
    make: impl FnOnce(oneshot::Sender<Response>) -> Request,
) -> Response {
    let (sender, response) = oneshot::channel();
    if state.requests.try_send(make(sender)).is_err() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    match tokio::time::timeout(Duration::from_secs(5), response).await {
        Ok(Ok(response)) => response,
        _ => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

async fn index(State(state): State<GatewayState>) -> Response {
    dispatch(state, Request::Index).await
}

async fn read(State(state): State<GatewayState>, Path(id): Path<String>) -> Response {
    let Ok(id) = id.parse() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    dispatch(state, |response| Request::Read(id, response)).await
}

async fn write(State(state): State<GatewayState>, headers: HeaderMap, bytes: Bytes) -> Response {
    if headers.get(header::ORIGIN) != Some(&state.origin) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        != Some("application/octet-stream")
    {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    dispatch(state, |response| Request::Write(bytes, response)).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<'a> {
    body: std::borrow::Cow<'a, str>,
    signature: &'a str,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    v: u8,
    kind: String,
    thread: String,
    author: String,
    at: u64,
    nonce: Option<String>,
    title: Option<String>,
    text: Option<String>,
    #[serde(rename = "topic")]
    _topic: Option<String>,
    #[serde(rename = "target")]
    _target: Option<String>,
    #[serde(rename = "media")]
    _media: Option<Media>,
    #[serde(rename = "on")]
    _on: Option<bool>,
    #[serde(rename = "reason")]
    _reason: Option<String>,
    #[serde(rename = "version")]
    _version: Option<u64>,
    #[serde(rename = "blocked")]
    _blocked: Option<Vec<String>>,
    #[serde(rename = "terms")]
    _terms: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Media {
    #[serde(rename = "id")]
    _id: String,
    #[serde(rename = "bytes")]
    _bytes: usize,
    #[serde(rename = "expires")]
    _expires: u64,
    #[serde(rename = "sensitive")]
    _sensitive: bool,
}

#[derive(Clone, Serialize)]
struct Entry {
    id: String,
    thread: String,
    kind: String,
    at: u64,
}

enum Object {
    Media,
    Event(Entry),
}

pub struct Index {
    words: Vec<String>,
    objects: HashMap<ContentId, Object>,
    denied: HashSet<ContentId>,
}

impl Index {
    pub fn load(config: &BrowserConfig, store: &Store) -> Self {
        let mut index = Self {
            words: config
                .denied_words
                .iter()
                .map(|word| word.trim().to_lowercase())
                .collect(),
            objects: HashMap::new(),
            denied: HashSet::new(),
        };
        for id in store.ids() {
            if let Ok(Some(bytes)) = store.get(id) {
                index.observe(id, &bytes);
            }
        }
        index
    }

    pub fn observe(&mut self, id: ContentId, bytes: &[u8]) {
        if self.rejected_by_policy(bytes) {
            self.denied.insert(id);
        } else if let Some(object) = self.classify(id, bytes) {
            self.objects.insert(id, object);
        }
    }

    pub fn denied(&self, id: ContentId) -> bool {
        self.denied.contains(&id)
    }

    pub fn rejected_by_policy(&self, bytes: &[u8]) -> bool {
        !self.words.is_empty() && event_body(bytes).is_some_and(|body| self.denies(&body))
    }

    pub fn handle(&mut self, store: &mut Store, request: Request) -> Option<ContentId> {
        match request {
            Request::Index(response) => {
                let mut entries: Vec<_> = self
                    .objects
                    .values()
                    .filter_map(|object| match object {
                        Object::Event(entry) => Some(entry.clone()),
                        Object::Media => None,
                    })
                    .collect();
                entries.sort_unstable_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
                let _ = response.send(Json(entries).into_response());
            }
            Request::Read(id, response) => {
                let reply = match self.objects.contains_key(&id).then(|| store.get(id)) {
                    Some(Ok(Some(bytes))) => (
                        [
                            (header::CONTENT_TYPE, "application/octet-stream"),
                            (header::CACHE_CONTROL, "no-store"),
                        ],
                        bytes,
                    )
                        .into_response(),
                    _ => StatusCode::NOT_FOUND.into_response(),
                };
                let _ = response.send(reply);
            }
            Request::Write(bytes, response) => {
                let id = ContentId::of(&bytes);
                let Some(object) = self.classify(id, &bytes) else {
                    let _ = response.send(StatusCode::UNPROCESSABLE_ENTITY.into_response());
                    return None;
                };
                let fresh = !store.contains(id);
                if let Err(error) = store.put(id, &bytes) {
                    let code = if error.kind() == std::io::ErrorKind::StorageFull {
                        StatusCode::INSUFFICIENT_STORAGE
                    } else {
                        StatusCode::UNPROCESSABLE_ENTITY
                    };
                    let _ = response.send(code.into_response());
                    return None;
                }
                self.objects.insert(id, object);
                let _ = response.send((StatusCode::CREATED, id.to_string()).into_response());
                return fresh.then_some(id);
            }
        }
        None
    }

    fn denies(&self, body: &Body) -> bool {
        [body.title.as_deref(), body.text.as_deref()]
            .into_iter()
            .flatten()
            .any(|text| {
                let text = text.to_lowercase();
                self.words.iter().any(|word| text.contains(word))
            })
    }

    fn classify(&self, id: ContentId, bytes: &[u8]) -> Option<Object> {
        if bytes.len() >= 30
            && bytes.len() <= MEDIA_LIMIT
            && bytes.starts_with(b"RIFF")
            && bytes.get(8..12) == Some(b"WEBP")
            && u32::from_le_bytes(bytes[4..8].try_into().ok()?) as usize + 8 == bytes.len()
        {
            return Some(Object::Media);
        }
        let body = event_body(bytes)?;
        (!self.denies(&body)).then(|| {
            Object::Event(Entry {
                id: id.to_string(),
                thread: body.thread,
                kind: body.kind,
                at: body.at,
            })
        })
    }
}

fn event_body(bytes: &[u8]) -> Option<Body> {
    if bytes.len() > EVENT_LIMIT {
        return None;
    }
    let envelope: Envelope<'_> = serde_json::from_slice(bytes).ok()?;
    let body: Body = serde_json::from_str(&envelope.body).ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis();
    if body.v != 1
        || body.at as u128 > now + 300_000
        || !matches!(
            body.kind.as_str(),
            "post" | "comment" | "reaction" | "edit" | "tombstone" | "renew" | "report" | "rules"
        )
    {
        return None;
    }
    let author: ContentId = body.author.parse().ok()?;
    let thread: ContentId = body.thread.parse().ok()?;
    if body.author != author.to_string() || body.thread != thread.to_string() {
        return None;
    }
    let mut signature = [0; 64];
    hex::decode_to_slice(envelope.signature, &mut signature).ok()?;
    VerifyingKey::from_bytes(&author.0)
        .ok()?
        .verify_strict(envelope.body.as_bytes(), &Signature::from_bytes(&signature))
        .ok()?;
    if body.kind == "post" {
        let nonce = body.nonce.as_deref()?;
        let decoded: ContentId = nonce.parse().ok()?;
        if nonce != decoded.to_string()
            || ContentId::of(format!("anonchamed-thread-v1:{}:{nonce}", body.author).as_bytes())
                != thread
        {
            return None;
        }
    }
    Some(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn indexes_only_signed_roots_and_respects_operator_terms() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let author = hex::encode(key.verifying_key().to_bytes());
        let nonce = hex::encode([9; 32]);
        let thread = ContentId::of(format!("anonchamed-thread-v1:{author}:{nonce}").as_bytes());
        let body = serde_json::json!({
            "v": 1, "kind": "post", "thread": thread.to_string(), "author": author,
            "nonce": nonce, "at": 100, "title": "A signed event", "text": "Fixture word"
        })
        .to_string();
        let signature = hex::encode(key.sign(body.as_bytes()).to_bytes());
        let raw = serde_json::json!({"body": body, "signature": signature}).to_string();
        let id = ContentId::of(raw.as_bytes());
        assert!(event_body(raw.as_bytes()).is_some());
        assert!(event_body(raw.replace("Fixture word", "Forged word").as_bytes()).is_none());
        let mut index = Index {
            words: vec!["fixture word".to_owned()],
            objects: HashMap::new(),
            denied: HashSet::new(),
        };
        index.observe(id, raw.as_bytes());
        assert!(index.denied(id));
        assert!(index.objects.is_empty());
        let mut index = Index {
            words: Vec::new(),
            objects: HashMap::new(),
            denied: HashSet::new(),
        };
        index.observe(id, raw.as_bytes());
        assert!(matches!(index.objects.get(&id), Some(Object::Event(_))));
    }
}
