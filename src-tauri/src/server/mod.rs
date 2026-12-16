//! The local REST API, bound to 127.0.0.1.
//!
//! Two guards stand in front of every route, and the second is the one that protects the printer.
//! CORS decides only whether a page may *read* an answer; a page can still *send* a "simple"
//! request (a `text/plain` POST) with no preflight at all. So [`origin_guard`] refuses any request
//! whose `Origin` is not allowed before it reaches a handler, and the print route accepts only
//! `application/json`, which a browser never sends cross-origin without a preflight.

pub mod routes;

use crate::jobs::JobQueue;
use crate::settings::{Settings, SettingsStore, CONSOLE_ORIGINS};
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Router;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};

/// The largest request body accepted: a tall 80 mm receipt as a PNG is far below it.
pub const MAX_BODY: usize = 5 * 1024 * 1024;

pub struct AppState {
    pub settings: RwLock<Settings>,
    pub store: SettingsStore,
    pub jobs: Arc<JobQueue>,
    /// A settings file that could not be read at start, shown in the console.
    pub problem: RwLock<Option<String>>,
    /// A settings file upgraded from an older format; shown once, then acknowledged.
    pub migration: RwLock<Option<crate::settings::MigrationNote>>,
    /// The running listener, so a port change can replace it without quitting the app.
    pub api: Mutex<Option<Api>>,
    /// The unlocked deadline of the console password, in memory only.
    pub auth: Arc<crate::auth::AuthState>,
    /// The last state heard from each printer, refreshed by the poller and the status screen.
    pub statuses: crate::status::StatusCache,
    pub started: std::time::Instant,
    pub version: &'static str,
    /// This launch's console token, asked of every console-only route ([`from_console`]).
    pub console_token: crate::console_token::ConsoleToken,
    /// Where the token was written for local programs, once this launch held the port; removed
    /// when the app quits ([`crate::state::remove_console_token`]).
    pub console_token_file: Mutex<Option<std::path::PathBuf>>,
}

/// A bound API listener and the switch that stops it.
pub struct Api {
    handle: JoinHandle<()>,
    shutdown: watch::Sender<bool>,
}

impl Api {
    /// Asks the listener to stop, waiting up to two seconds before taking the task down.
    pub async fn stop(self) {
        let _ = self.shutdown.send(true);
        let mut handle = self.handle;
        tokio::select! {
            _ = &mut handle => {}
            _ = tokio::time::sleep(Duration::from_secs(2)) => handle.abort(),
        }
    }
}

/// Binds the configured port and serves in the background; the returned [`Api`] keeps it alive.
pub async fn start(state: &Shared) -> Result<Api, String> {
    let port = state.settings.read().expect("settings lock").port;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|e| format!("the API could not listen on 127.0.0.1:{port}: {e}"))?;
    crate::state::publish_console_token(state);
    let (shutdown, mut watch) = watch::channel(false);
    let router = router(state.clone());
    let handle = tokio::spawn(async move {
        let served = axum::serve(listener, router)
            .with_graceful_shutdown(async move {
                while !*watch.borrow() {
                    if watch.changed().await.is_err() {
                        break;
                    }
                }
            })
            .await;
        if let Err(e) = served {
            tracing::error!("the API stopped: {e}");
        }
    });
    Ok(Api { handle, shutdown })
}

/// Replaces the listener with one on the current port setting; the console's port switch.
pub async fn restart(state: &Shared) -> Result<String, String> {
    let previous = state.api.lock().expect("api lock").take();
    if let Some(api) = previous {
        api.stop().await;
    }
    let api = start(state).await?;
    *state.api.lock().expect("api lock") = Some(api);
    let port = state.settings.read().expect("settings lock").port;
    Ok(format!("http://127.0.0.1:{port}"))
}

pub type Shared = Arc<AppState>;

/// Whether `origin` may print: on the configured list, or one of the console's own.
pub fn origin_allowed(origin: &str, settings: &Settings) -> bool {
    let origin = origin.trim_end_matches('/');
    CONSOLE_ORIGINS.contains(&origin)
        || settings
            .allowed_origins
            .iter()
            .any(|allowed| allowed.trim_end_matches('/').eq_ignore_ascii_case(origin))
}

/// Whether `origin` is the console's own. A request with no `Origin` at all comes from a local
/// program, not a web page; it passes this rule, and [`from_console`] then asks it for the token.
pub fn console_origin(origin: Option<&str>) -> bool {
    origin.is_none_or(|o| CONSOLE_ORIGINS.contains(&o.trim_end_matches('/')))
}

/// Whether a request may use a console-only route: the console's own origin (or none, a local
/// program) **and** this launch's console token. Either alone is refused — a missing Origin is
/// something any local program can arrange, and a page that learned the token is still a page.
pub fn from_console(state: &AppState, headers: &axum::http::HeaderMap) -> bool {
    let origin = headers.get(header::ORIGIN).and_then(|o| o.to_str().ok());
    let token = headers
        .get(crate::console_token::HEADER)
        .and_then(|t| t.to_str().ok());
    console_origin(origin) && token.is_some_and(|t| state.console_token.matches(t))
}

/// Whether `host` (the request's `Host` header) names this bridge: the loopback address or
/// `localhost` at the configured port. Anything else is a page that had its own name rebound to
/// 127.0.0.1 (DNS rebinding), whose same-origin reads would carry no `Origin` at all.
pub fn host_allowed(host: &str, port: u16) -> bool {
    host.eq_ignore_ascii_case(&format!("127.0.0.1:{port}"))
        || host.eq_ignore_ascii_case(&format!("localhost:{port}"))
}

/// Refuses a request for another host name, or from a web origin that may not print, before any
/// handler runs.
pub async fn origin_guard(State(state): State<Shared>, request: Request, next: Next) -> Response {
    if let Some(host) = request.headers().get(header::HOST) {
        let port = state.settings.read().expect("settings lock").port;
        if !host.to_str().is_ok_and(|h| host_allowed(h, port)) {
            tracing::warn!(host = ?host, path = %request.uri().path(), "refused a request for another host name");
            return refusal(
                StatusCode::FORBIDDEN,
                "HOST_NOT_ALLOWED",
                format!(
                    "this bridge answers only http://127.0.0.1:{port} and http://localhost:{port}"
                ),
            );
        }
    }
    // The docs are a page a person opens; the API is what is guarded.
    if request.uri().path().starts_with("/api/v1/") {
        if let Some(origin) = request.headers().get(header::ORIGIN) {
            let origin = origin.to_str().unwrap_or("");
            if !origin_allowed(origin, &state.settings.read().expect("settings lock")) {
                tracing::warn!(%origin, path = %request.uri().path(), "refused a request from an origin not on the list");
                return refusal(
                    StatusCode::FORBIDDEN,
                    "ORIGIN_NOT_ALLOWED",
                    format!("{origin} may not print here — add it to the allowed sites in the Thermal Printer app"),
                );
            }
        }
    }
    next.run(request).await
}

fn cors(state: Shared) -> CorsLayer {
    CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |origin: &HeaderValue, _| {
            origin
                .to_str()
                .is_ok_and(|o| origin_allowed(o, &state.settings.read().expect("settings lock")))
        }))
        // DELETE is the history's console-only clear; the route itself asks for the console token.
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers(Any)
        // Chrome asks a public page's request to a loopback address to opt in to the private
        // network; the bridge exists for exactly that request.
        .allow_private_network(true)
}

/// The whole API: routes, docs, the origin guard, CORS and the body limit.
pub fn router(state: Shared) -> Router {
    routes::routes()
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            origin_guard,
        ))
        .layer(axum::extract::DefaultBodyLimit::max(MAX_BODY))
        .layer(cors(state.clone()))
        .with_state(state)
}

/// Serves the API on 127.0.0.1 at the configured port until the process ends.
pub async fn serve(state: Shared) -> std::io::Result<()> {
    let port = state.settings.read().expect("settings lock").port;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    crate::state::publish_console_token(&state);
    tracing::info!("listening on http://127.0.0.1:{port}");
    axum::serve(listener, router(state)).await
}

/// A refusal with a stable `code` a caller can map to its own words, and an English sentence.
pub fn refusal(status: StatusCode, code: &'static str, message: impl Into<String>) -> Response {
    (
        status,
        axum::Json(serde_json::json!({ "code": code, "error": message.into() })),
    )
        .into_response()
}
