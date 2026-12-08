use crate::{browser::MEDIA_LIMIT, store::ContentId};
use anyhow::{ensure, Context, Result};
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use http_body_util::{BodyExt, Full, Limited};
use hyper_util::{
    client::legacy::{
        connect::{proxy::SocksV5, HttpConnector},
        Client,
    },
    rt::TokioExecutor,
};
use rand::{rngs::OsRng, RngCore};
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::{net::TcpListener, sync::Semaphore};
use tower_http::cors::CorsLayer;

const SERVICE_ORIGIN: &str = "http://anonchamed.invalid";
const OCTET_STREAM: &str = "application/octet-stream";
const DEADLINE: Duration = Duration::from_secs(20);

#[derive(Clone)]
struct Gateway {
    client: Client<SocksV5<HttpConnector>, Full<Bytes>>,
    destination: String,
    origin: HeaderValue,
    host: HeaderValue,
    transfers: Arc<Semaphore>,
}

pub async fn serve(
    listen: SocketAddr,
    socks: SocketAddr,
    onion: &str,
    web_origin: &str,
) -> Result<()> {
    ensure!(
        listen.ip().is_loopback() && socks.ip().is_loopback() && socks.port() != 0,
        "gateway and SOCKS proxy must both use loopback addresses"
    );
    ensure!(
        valid_onion(onion),
        "expected a lowercase Tor v3 .onion address"
    );
    let url = url::Url::parse(web_origin).context("invalid web origin")?;
    ensure!(
        matches!(url.scheme(), "http" | "https")
            && url.origin().ascii_serialization() == web_origin,
        "web origin must be an exact HTTP origin"
    );
    let origin = HeaderValue::from_str(web_origin)?;
    let mut isolation = [0; 16];
    OsRng.try_fill_bytes(&mut isolation)?;
    let proxy = SocksV5::new(format!("http://{socks}").parse()?, HttpConnector::new())
        .with_auth(hex::encode(isolation), "anonchamed".to_owned());
    let client = Client::builder(TokioExecutor::new()).build(proxy);
    let listener = TcpListener::bind(listen).await?;
    let address = listener.local_addr()?;
    let gateway = Gateway {
        client,
        destination: format!("http://{onion}:80"),
        origin: origin.clone(),
        host: HeaderValue::from_str(&address.to_string())?,
        transfers: Arc::new(Semaphore::new(12)),
    };
    let app = Router::new()
        .route("/v1/route", get(|| async { "tor-onion-v1" }))
        .route("/v1/index", get(index))
        .route("/v1/objects/{id}", get(read))
        .route("/v1/objects", post(write))
        .layer(DefaultBodyLimit::max(MEDIA_LIMIT))
        .layer(
            CorsLayer::new()
                .allow_origin(origin)
                .allow_methods([Method::GET, Method::POST])
                .allow_headers([header::CONTENT_TYPE]),
        )
        .layer(middleware::from_fn_with_state(
            gateway.clone(),
            local_request,
        ))
        .with_state(gateway);
    eprintln!("ONION WEB http://{address}");
    axum::serve(listener, app).await?;
    Ok(())
}

fn valid_onion(onion: &str) -> bool {
    onion.strip_suffix(".onion").is_some_and(|name| {
        name.len() == 56
            && name
                .bytes()
                .all(|byte| matches!(byte, b'a'..=b'z' | b'2'..=b'7'))
    })
}

async fn local_request(State(gateway): State<Gateway>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    if headers.get(header::HOST) != Some(&gateway.host)
        || headers
            .get(header::ORIGIN)
            .is_some_and(|origin| origin != gateway.origin)
        || request.uri().query().is_some()
        || request.uri().scheme().is_some()
        || (!headers.contains_key(header::ORIGIN)
            && headers
                .get("sec-fetch-site")
                .is_some_and(|site| site == "cross-site"))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !matches!(
        *request.method(),
        Method::GET | Method::POST | Method::OPTIONS
    ) {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    next.run(request).await
}

async fn index(State(gateway): State<Gateway>) -> Response {
    let request = Request::get(format!("{}/v1/index", gateway.destination)).body(Full::default());
    forward(&gateway, request, "application/json", 90_000).await
}

async fn read(State(gateway): State<Gateway>, Path(id): Path<String>) -> Response {
    let Ok(id) = id.parse::<ContentId>() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let request =
        Request::get(format!("{}/v1/objects/{id}", gateway.destination)).body(Full::default());
    forward(&gateway, request, OCTET_STREAM, MEDIA_LIMIT).await
}

async fn write(State(gateway): State<Gateway>, headers: HeaderMap, bytes: Bytes) -> Response {
    if headers.get(header::ORIGIN) != Some(&gateway.origin) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        != Some(OCTET_STREAM)
    {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    let request = Request::post(format!("{}/v1/objects", gateway.destination))
        .header(header::ORIGIN, SERVICE_ORIGIN)
        .header(header::CONTENT_TYPE, OCTET_STREAM)
        .body(Full::new(bytes));
    forward(&gateway, request, "text/plain", 64).await
}

async fn forward(
    gateway: &Gateway,
    request: Result<Request<Full<Bytes>>, axum::http::Error>,
    kind: &str,
    limit: usize,
) -> Response {
    let Ok(request) = request else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let Ok(_permit) = gateway.transfers.try_acquire() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let result = async {
        let response = gateway.client.request(request).await.ok()?;
        let status = response.status();
        if status.is_redirection() {
            return None;
        }
        if !status.is_success() {
            return Some((status, Bytes::new()));
        }
        let bytes = Limited::new(response.into_body(), limit)
            .collect()
            .await
            .ok()?
            .to_bytes();
        Some((status, bytes))
    };
    match tokio::time::timeout(DEADLINE, result).await {
        Ok(Some((status, bytes))) => (
            status,
            [
                (header::CONTENT_TYPE, kind),
                (header::CACHE_CONTROL, "no-store"),
            ],
            bytes,
        )
            .into_response(),
        Ok(None) => StatusCode::BAD_GATEWAY.into_response(),
        Err(_) => StatusCode::GATEWAY_TIMEOUT.into_response(),
    }
}
