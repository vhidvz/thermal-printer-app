//! The API's routes and their OpenAPI description.

use super::{from_console, refusal, Shared};
use crate::checks::{check_connection, CheckResult};
use crate::console::settings::SettingsInput;
use crate::escpos::{self, Cut, PrintOptions};
use crate::jobs::{capped_width, JobRecord, JobSource, JobState, PrintRequest, Submitted};
use crate::raster::Mode;
use crate::settings::{
    Appearance, AuthView, InstallState, NamedPrinter, ResolveError, Settings, SettingsView,
    UpdateView,
};
use crate::transport::{self, PrinterInfo, PrinterTarget, TransportKind};
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{OpenApi, ToSchema};

#[derive(Debug, Serialize, ToSchema)]
pub struct Health {
    pub ok: bool,
    pub version: String,
    /// The printer a print naming none goes to, or null until one is chosen.
    pub printer: Option<PrinterTarget>,
    /// Every printer, by the name a print may ask for.
    pub printers: Vec<HealthPrinter>,
    /// The name of the printer a print naming none goes to.
    pub default_printer: Option<String>,
    /// Whether a print would go anywhere.
    pub ready: bool,
    /// A settings file that could not be read at start.
    pub problem: Option<String>,
    pub uptime_secs: u64,
}

/// A configured printer with the last state the core has seen for it — never a live query here,
/// because health is polled often and a status query is not free.
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthPrinter {
    pub id: String,
    pub label: String,
    #[serde(flatten)]
    pub target: PrinterTarget,
    pub status: crate::status::PrinterStatus,
    pub status_at: Option<DateTime<Utc>>,
    pub status_stale: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PrinterStates {
    pub printers: Vec<PrinterState>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PrinterState {
    pub id: String,
    pub status: crate::status::PrinterStatus,
    pub at: Option<DateTime<Utc>>,
    pub stale: bool,
    pub detail: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CheckBody {
    /// A configured printer's name.
    pub printer: Option<String>,
    /// Or a connection to test before saving it.
    pub kind: Option<TransportKind>,
    pub name: Option<String>,
}

/// A print job: a PNG of the receipt, rendered by the caller at the paper's width.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PrintBody {
    /// The PNG, as base64 or as a `data:image/png;base64,` URL.
    pub image: String,
    /// The printer's name (its `id`); the default printer when absent.
    pub printer: Option<String>,
    /// Overrides the printer's width in dots for this job (384 for 58 mm, 576 for 80 mm).
    pub width_dots: Option<u32>,
    pub mode: Option<Mode>,
    pub threshold: Option<u8>,
    pub cut: Option<Cut>,
    /// Opens the cash drawer once, before the receipt.
    pub drawer: Option<bool>,
    /// 1 to 5.
    pub copies: Option<u8>,
    pub feed_lines: Option<u8>,
    /// Repeating it within 10 minutes answers the first job instead of printing again.
    pub job_id: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TestBody {
    pub width_dots: Option<u32>,
    /// The printer's name (its `id`); the default printer when absent.
    pub printer: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct JobsQuery {
    pub limit: Option<usize>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Printers {
    pub printers: Vec<PrinterInfo>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Jobs {
    pub jobs: Vec<JobRecord>,
}

/// The answer to a print: the job's record, and whether it answers an earlier print with the same
/// `job_id` (`replayed`) instead of printing again. The stored record carries no `replayed`.
#[derive(Debug, Serialize, ToSchema)]
pub struct PrintAnswer {
    #[serde(flatten)]
    pub record: JobRecord,
    pub replayed: bool,
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Thermal Printer",
        description = "Prints a caller's PNG on a thermal printer as ESC/POS raster."
    ),
    paths(
        health,
        printers,
        print,
        test_page,
        printer_states,
        check_printer,
        jobs,
        clear_jobs,
        diagnostics,
        read_settings,
        write_settings
    ),
    components(schemas(
        Health,
        HealthPrinter,
        PrinterStates,
        PrinterState,
        CheckBody,
        CheckResult,
        PrintBody,
        TestBody,
        Printers,
        Jobs,
        JobRecord,
        PrintAnswer,
        JobState,
        Settings,
        SettingsView,
        crate::console::settings::SettingsInput,
        AuthView,
        UpdateView,
        Appearance,
        InstallState,
        NamedPrinter,
        PrinterTarget,
        PrinterInfo,
        Mode,
        Cut
    ))
)]
pub struct ApiDoc;

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/printers", get(printers))
        .route("/api/v1/printers/status", get(printer_states))
        .route("/api/v1/printers/test", post(check_printer))
        .route("/api/v1/print", post(print))
        .route("/api/v1/test", post(test_page))
        .route("/api/v1/jobs", get(jobs).delete(clear_jobs))
        .route("/api/v1/diagnostics", get(diagnostics))
        .route("/api/v1/settings", get(read_settings).put(write_settings))
        .merge(
            utoipa_swagger_ui::SwaggerUi::new("/api/docs")
                .url("/api/openapi.json", ApiDoc::openapi()),
        )
}

/// Whether the bridge is up, and where a print would go.
#[utoipa::path(get, path = "/api/v1/health", responses((status = 200, body = Health)))]
pub async fn health(State(state): State<Shared>) -> Json<Health> {
    let settings = state.settings.read().expect("settings lock").clone();
    let default = settings.resolve(None).ok();
    let printers = settings
        .printers
        .iter()
        .map(|printer| {
            let fresh = state.statuses.get(&printer.id);
            let stale = state.statuses.get_stale(&printer.id);
            let reading = fresh.clone().or_else(|| stale.clone());
            HealthPrinter {
                id: printer.id.clone(),
                label: printer.label.clone(),
                target: printer.target.clone(),
                status: reading
                    .as_ref()
                    .map(|r| r.status)
                    .unwrap_or(crate::status::PrinterStatus::Unknown),
                status_at: reading.as_ref().map(|r| r.at),
                status_stale: fresh.is_none() && stale.is_some(),
            }
        })
        .collect();
    Json(Health {
        ok: true,
        version: state.version.to_string(),
        printer: default.as_ref().map(|p| p.target.clone()),
        printers,
        default_printer: default.map(|p| p.id),
        ready: settings.resolve(None).is_ok(),
        problem: state.problem.read().expect("problem lock").clone(),
        uptime_secs: state.started.elapsed().as_secs(),
    })
}

/// The printers this machine offers.
#[utoipa::path(get, path = "/api/v1/printers", responses((status = 200, body = Printers)))]
pub async fn printers() -> Json<Printers> {
    Json(Printers {
        printers: transport::discover().await,
    })
}

/// Prints the PNG. 200 with the record when it was spooled, sent or sandboxed; 502 with the record
/// when the printer refused it; 400, 409, 413 or 415 when nothing was attempted.
#[utoipa::path(post, path = "/api/v1/print", request_body = PrintBody,
    responses((status = 200, body = PrintAnswer), (status = 502, body = PrintAnswer), (status = 400), (status = 409), (status = 413), (status = 415)))]
pub async fn print(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<PrintBody>,
) -> Response {
    let settings = state.settings.read().expect("settings lock").clone();
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let (mut target, profile) = match settings.resolve(body.printer.as_deref()) {
        Ok(printer) => {
            let profile = printer.profile(settings.global_profile());
            (printer.target, profile)
        }
        Err(e) => return unresolved(e),
    };

    let copies = body.copies.unwrap_or(1);
    if !(1..=5).contains(&copies) {
        return refusal(
            StatusCode::BAD_REQUEST,
            "BAD_REQUEST",
            format!("copies must be 1 to 5, not {copies}"),
        );
    }
    if let Some(width) = body.width_dots {
        if !(8..=2048).contains(&width) {
            return refusal(
                StatusCode::BAD_REQUEST,
                "BAD_REQUEST",
                format!("width_dots must be 8 to 2048, not {width}"),
            );
        }
    }
    // A request may lower the printer's width, never raise it: a wider image is scaled to fit.
    let (width, width_note) = capped_width(body.width_dots, target.width_dots);
    target.width_dots = width;
    let encoded = body.image.trim();
    let encoded = encoded
        .split_once("base64,")
        .map_or(encoded, |(_, data)| data);
    let png = match base64::Engine::decode(&base64::engine::general_purpose::STANDARD, encoded) {
        Ok(png) => png,
        Err(e) => {
            return refusal(
                StatusCode::BAD_REQUEST,
                "BAD_IMAGE",
                format!("the image is not base64: {e}"),
            )
        }
    };

    let request = PrintRequest {
        png,
        mode: body.mode.unwrap_or(profile.mode),
        threshold: body.threshold.unwrap_or(profile.threshold),
        options: PrintOptions {
            cut: body.cut.unwrap_or(profile.cut),
            drawer: body.drawer.unwrap_or(false),
            copies,
            feed_lines: body.feed_lines.unwrap_or(profile.feed_lines),
        },
        job_id: body.job_id.filter(|id| !id.trim().is_empty()),
        origin,
        width_note,
    };
    match state.jobs.submit(&target, request).await {
        Ok(done) => print_answer(done),
        Err(e) => refusal(StatusCode::BAD_REQUEST, "BAD_IMAGE", e.to_string()),
    }
}

/// Prints the drawn test page at the printer's width, fed and cut as that printer's settings say.
#[utoipa::path(post, path = "/api/v1/test", request_body = TestBody, responses((status = 200, body = JobRecord), (status = 409)))]
pub async fn test_page(State(state): State<Shared>, body: Option<Json<TestBody>>) -> Response {
    let body = body.map(|Json(b)| b);
    let resolved = {
        let settings = state.settings.read().expect("settings lock");
        settings
            .resolve(body.as_ref().and_then(|b| b.printer.as_deref()))
            .map(|printer| {
                let profile = printer.profile(settings.global_profile());
                (printer.target, profile)
            })
    };
    let (mut target, profile) = match resolved {
        Ok(resolved) => resolved,
        Err(e) => return unresolved(e),
    };
    let requested = body.and_then(|b| b.width_dots);
    // 1.0's range check first: an invalid width is refused, not capped into a printed page.
    if let Some(width) = requested.filter(|w| !(8..=2048).contains(w)) {
        return refusal(
            StatusCode::BAD_REQUEST,
            "BAD_REQUEST",
            crate::raster::RasterError::Width(width).to_string(),
        );
    }
    let (width, width_note) = capped_width(requested, target.width_dots);
    target.width_dots = width;
    match escpos::test_page(target.width_dots) {
        Ok(page) => record_response(
            state
                .jobs
                .submit_bitmap(
                    &target,
                    page,
                    profile.test_page_options(),
                    None,
                    JobSource::Test,
                    width_note,
                )
                .await,
        ),
        Err(e) => refusal(StatusCode::BAD_REQUEST, "BAD_REQUEST", e.to_string()),
    }
}

/// A configured printer's state, read now when possible; a printing printer answers from the cache.
#[utoipa::path(get, path = "/api/v1/printers/status", responses((status = 200, body = PrinterStates)))]
pub async fn printer_states(State(state): State<Shared>) -> Json<PrinterStates> {
    let printers = state
        .settings
        .read()
        .expect("settings lock")
        .printers
        .clone();
    let mut listed = Vec::new();
    for printer in &printers {
        let (reading, stale) = crate::status::reading_for(&state, printer).await;
        listed.push(PrinterState {
            id: printer.id.clone(),
            status: reading.status,
            at: Some(reading.at),
            stale,
            detail: reading.detail,
        });
    }
    Json(PrinterStates { printers: listed })
}

/// Opens a printer without printing, to answer "is this the right address?".
#[utoipa::path(post, path = "/api/v1/printers/test", request_body = CheckBody,
    responses((status = 200, body = CheckResult), (status = 403), (status = 409)))]
pub async fn check_printer(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<CheckBody>,
) -> Response {
    if !from_console(&state, &headers) {
        return console_only();
    }
    let target = if let Some(id) = body.printer.as_deref() {
        match state
            .settings
            .read()
            .expect("settings lock")
            .resolve(Some(id))
        {
            Ok(printer) => printer.target,
            Err(e) => return unresolved(e),
        }
    } else if let (Some(kind), Some(name)) = (body.kind, body.name) {
        PrinterTarget {
            kind,
            name,
            width_dots: 576,
            baud: Some(crate::settings::DEFAULT_BAUD),
            flow: crate::transport::FlowControl::XonXoff,
        }
    } else {
        return refusal(
            StatusCode::CONFLICT,
            "NO_PRINTER",
            "name a configured printer, or a connection kind and name to test",
        );
    };
    Json(check_connection(&state, &target).await).into_response()
}

/// The newest jobs first (50 unless `limit` says otherwise, at most 200).
#[utoipa::path(get, path = "/api/v1/jobs", params(("limit" = Option<usize>, Query)), responses((status = 200, body = Jobs)))]
pub async fn jobs(State(state): State<Shared>, Query(q): Query<JobsQuery>) -> Json<Jobs> {
    Json(Jobs {
        jobs: state
            .jobs
            .recent(q.limit.unwrap_or(50).min(crate::jobs::LOG_SIZE)),
    })
}

/// The support bundle; console only, and only while unlocked.
#[utoipa::path(get, path = "/api/v1/diagnostics", responses((status = 200), (status = 403), (status = 423)))]
pub async fn diagnostics(State(state): State<Shared>, headers: HeaderMap) -> Response {
    if !from_console(&state, &headers) {
        return console_only();
    }
    if let Err(e) = crate::auth::require_unlocked(&state) {
        return refusal(StatusCode::LOCKED, "LOCKED", e);
    }
    Json(crate::diagnostics::collect(
        &state,
        state.version,
        crate::diagnostics::package_label(),
    ))
    .into_response()
}

/// Empties the job history; console only, and only while unlocked.
#[utoipa::path(delete, path = "/api/v1/jobs", responses((status = 204), (status = 403), (status = 423)))]
pub async fn clear_jobs(State(state): State<Shared>, headers: HeaderMap) -> Response {
    if !from_console(&state, &headers) {
        return console_only();
    }
    if let Err(e) = crate::auth::require_unlocked(&state) {
        return refusal(StatusCode::LOCKED, "LOCKED", e);
    }
    state.jobs.clear();
    StatusCode::NO_CONTENT.into_response()
}

/// The settings — the console's own origins only.
#[utoipa::path(get, path = "/api/v1/settings", responses((status = 200, body = SettingsView), (status = 403)))]
pub async fn read_settings(State(state): State<Shared>, headers: HeaderMap) -> Response {
    if !from_console(&state, &headers) {
        return console_only();
    }
    Json(state.settings.read().expect("settings lock").view()).into_response()
}

/// Replaces the settings — the console's own origins only. A port change applies after a restart.
#[utoipa::path(put, path = "/api/v1/settings", request_body = SettingsInput, responses((status = 200, body = SettingsView), (status = 400), (status = 403), (status = 423)))]
pub async fn write_settings(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(input): Json<crate::console::settings::SettingsInput>,
) -> Response {
    if !from_console(&state, &headers) {
        return console_only();
    }
    if state.settings.read().expect("settings lock").auth.is_some() {
        return refusal(
            StatusCode::LOCKED,
            "LOCKED",
            "the console holds a password; its own window is the only place settings change",
        );
    }
    // Saved first: settings that cannot be written are not put in force either. A port change
    // rebinds the listener, so the host guard and the console never disagree about the port.
    match crate::console::settings::save_settings_and_apply(&state, input).await {
        Ok(view) => {
            *state.problem.write().expect("problem lock") = None;
            Json(view).into_response()
        }
        Err(e) => refusal(StatusCode::BAD_REQUEST, "BAD_SETTINGS", e),
    }
}

fn console_only() -> Response {
    refusal(
        StatusCode::FORBIDDEN,
        "CONSOLE_ONLY",
        "only the Thermal Printer app, or a program on this computer that sends the token in \
         console.token beside settings.json, may use this",
    )
}

/// 409 when no printer is chosen at all, 404 when the one named does not exist.
fn unresolved(error: ResolveError) -> Response {
    match error {
        ResolveError::NoPrinter => refusal(StatusCode::CONFLICT, "NO_PRINTER", error.to_string()),
        ResolveError::Unknown(_) => {
            refusal(StatusCode::NOT_FOUND, "NO_SUCH_PRINTER", error.to_string())
        }
    }
}

/// 200 with the record, or 502 with it when the printer refused the job.
fn record_response(record: JobRecord) -> Response {
    (record_status(&record), Json(record)).into_response()
}

/// A print's answer: [`record_response`]'s status, the record and `replayed`.
fn print_answer(done: Submitted) -> Response {
    let Submitted { record, replayed } = done;
    (
        record_status(&record),
        Json(PrintAnswer { record, replayed }),
    )
        .into_response()
}

fn record_status(record: &JobRecord) -> StatusCode {
    if record.state == JobState::Failed {
        StatusCode::BAD_GATEWAY
    } else {
        StatusCode::OK
    }
}

#[cfg(test)]
mod tests {
    use super::super::{router, AppState};
    use super::*;
    use crate::jobs::{default_opener, JobQueue};
    use crate::raster::tests::png;
    use crate::settings::{PrintProfile, SettingsStore};
    use crate::transport::TransportKind;
    use axum::body::{to_bytes, Body};
    use axum::http::Request;
    use base64::Engine;
    use image::{Rgba, RgbaImage};
    use std::sync::{Arc, Mutex, RwLock};
    use tower::ServiceExt;

    struct Harness {
        state: Shared,
        dir: tempfile::TempDir,
    }

    fn harness(with_printer: bool) -> Harness {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::default();
        if with_printer {
            // Two printers, as a shop with a counter and a kitchen printer has; `counter` is the default.
            settings.printers = ["counter", "kitchen"]
                .iter()
                .map(|id| crate::settings::NamedPrinter {
                    id: id.to_string(),
                    label: String::new(),
                    target: PrinterTarget {
                        kind: TransportKind::Sandbox,
                        name: dir
                            .path()
                            .join(if *id == "counter" {
                                "out"
                            } else {
                                "out-kitchen"
                            })
                            .display()
                            .to_string(),
                        width_dots: 64,
                        baud: None,
                        flow: crate::transport::FlowControl::XonXoff,
                    },
                    print: None,
                })
                .collect();
        }
        let state = Arc::new(AppState {
            settings: RwLock::new(settings),
            store: SettingsStore::new(dir.path().join("settings.json")),
            jobs: Arc::new(JobQueue::new(default_opener(dir.path().join("sandbox")))),
            problem: RwLock::new(None),
            migration: RwLock::new(None),
            api: Mutex::new(None),
            auth: Arc::new(crate::auth::AuthState::default()),
            statuses: crate::status::StatusCache::new(std::time::Duration::from_secs(5)),
            started: std::time::Instant::now(),
            version: "0.0.0-test",
            console_token: crate::console_token::ConsoleToken::generate(),
            console_token_file: Mutex::new(None),
        });
        Harness { state, dir }
    }

    /// `req` as the console sends it: with this launch's console token.
    fn as_console(h: &Harness, mut req: Request<Body>) -> Request<Body> {
        req.headers_mut().insert(
            "x-console-token",
            h.state.console_token.as_str().parse().unwrap(),
        );
        req
    }

    fn put_settings(s: &Settings) -> Request<Body> {
        let input = crate::console::settings::SettingsInput::from_settings(s);
        Request::put("/api/v1/settings")
            .header("content-type", "application/json")
            .header("origin", "http://tauri.localhost")
            .body(Body::from(serde_json::to_string(&input).unwrap()))
            .unwrap()
    }

    fn printed(h: &Harness) -> usize {
        std::fs::read_dir(h.dir.path().join("out"))
            .map(|d| d.count())
            .unwrap_or(0)
    }

    fn receipt_b64() -> String {
        base64::engine::general_purpose::STANDARD.encode(png(&RgbaImage::from_pixel(
            64,
            8,
            Rgba([0, 0, 0, 255]),
        )))
    }

    async fn call(h: &Harness, req: Request<Body>) -> (StatusCode, serde_json::Value, HeaderMap) {
        let res = router(h.state.clone()).oneshot(req).await.unwrap();
        let (status, headers) = (res.status(), res.headers().clone());
        let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
            headers,
        )
    }

    fn post(path: &str, origin: Option<&str>, body: serde_json::Value) -> Request<Body> {
        let mut b = Request::post(path).header("content-type", "application/json");
        if let Some(o) = origin {
            b = b.header("origin", o);
        }
        b.body(Body::from(body.to_string())).unwrap()
    }

    #[tokio::test]
    async fn health_answers_ok_and_the_configured_printer() {
        let h = harness(true);
        let (status, body, _) = call(
            &h,
            Request::get("/api/v1/health").body(Body::empty()).unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            (body["ok"].as_bool(), body["ready"].as_bool()),
            (Some(true), Some(true))
        );
        assert_eq!(body["printer"]["width_dots"], 64);
    }

    #[tokio::test]
    async fn health_lists_every_printer_and_the_default() {
        let (_, body, _) = call(
            &harness(true),
            Request::get("/api/v1/health").body(Body::empty()).unwrap(),
        )
        .await;
        let ids: Vec<&str> = body["printers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, vec!["counter", "kitchen"]);
        assert_eq!(body["default_printer"], "counter");
    }

    #[tokio::test]
    async fn print_goes_to_the_named_printer() {
        let h = harness(true);
        let (status, body, _) = call(
            &h,
            post(
                "/api/v1/print",
                None,
                serde_json::json!({ "image": receipt_b64(), "printer": "kitchen" }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(printed(&h), 0);
        assert_eq!(
            std::fs::read_dir(h.dir.path().join("out-kitchen"))
                .unwrap()
                .count(),
            2
        );
    }

    #[tokio::test]
    async fn an_unknown_printer_is_404_and_prints_nothing() {
        let h = harness(true);
        let (status, body, _) = call(
            &h,
            post(
                "/api/v1/print",
                None,
                serde_json::json!({ "image": receipt_b64(), "printer": "bar" }),
            ),
        )
        .await;
        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::NOT_FOUND, Some("NO_SUCH_PRINTER"))
        );
        assert_eq!(printed(&h), 0);
    }

    #[tokio::test]
    async fn the_test_page_prints_on_the_named_printer() {
        let h = harness(true);
        let (status, _, _) = call(
            &h,
            post(
                "/api/v1/test",
                None,
                serde_json::json!({ "printer": "kitchen" }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            std::fs::read_dir(h.dir.path().join("out-kitchen"))
                .unwrap()
                .count(),
            2
        );
    }

    #[tokio::test]
    async fn health_without_a_printer_is_not_ready() {
        let (_, body, _) = call(
            &harness(false),
            Request::get("/api/v1/health").body(Body::empty()).unwrap(),
        )
        .await;
        assert_eq!(body["ready"], false);
    }

    #[tokio::test]
    async fn print_accepts_a_data_url_from_an_allowed_origin() {
        let h = harness(true);
        let image = format!("data:image/png;base64,{}", receipt_b64());
        let (status, body, headers) = call(
            &h,
            post(
                "/api/v1/print",
                Some("https://landau.ir"),
                serde_json::json!({ "image": image }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["state"], "SANDBOXED");
        assert_eq!(
            headers.get("access-control-allow-origin").unwrap(),
            "https://landau.ir"
        );
        assert_eq!(printed(&h), 2); // the .bin and its preview
    }

    #[tokio::test]
    async fn print_accepts_plain_base64_from_a_local_program() {
        let h = harness(true);
        let (status, body, _) = call(
            &h,
            post(
                "/api/v1/print",
                None,
                serde_json::json!({ "image": receipt_b64() }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }

    #[tokio::test]
    async fn a_repeated_job_id_prints_once() {
        let h = harness(true);
        let body = serde_json::json!({ "image": receipt_b64(), "job_id": "C-140509-7F3K" });
        let (_, first, _) = call(&h, post("/api/v1/print", None, body.clone())).await;
        let (_, second, _) = call(&h, post("/api/v1/print", None, body)).await;
        assert_eq!(first["id"], second["id"]);
        assert_eq!(printed(&h), 2);
    }

    #[tokio::test]
    async fn print_without_a_printer_is_409() {
        let (status, body, _) = call(
            &harness(false),
            post(
                "/api/v1/print",
                None,
                serde_json::json!({ "image": receipt_b64() }),
            ),
        )
        .await;
        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::CONFLICT, Some("NO_PRINTER"))
        );
    }

    #[tokio::test]
    async fn print_refuses_an_unreadable_image_with_400() {
        let h = harness(true);
        let (status, body, _) = call(
            &h,
            post(
                "/api/v1/print",
                None,
                serde_json::json!({ "image": "bm90IGEgcG5n" }),
            ),
        )
        .await;
        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::BAD_REQUEST, Some("BAD_IMAGE"))
        );
        assert_eq!(printed(&h), 0);
    }

    #[tokio::test]
    async fn print_refuses_copies_outside_1_to_5() {
        let h = harness(true);
        for copies in [0, 6] {
            let (status, body, _) = call(
                &h,
                post(
                    "/api/v1/print",
                    None,
                    serde_json::json!({ "image": receipt_b64(), "copies": copies }),
                ),
            )
            .await;
            assert_eq!(
                (status, body["code"].as_str()),
                (StatusCode::BAD_REQUEST, Some("BAD_REQUEST"))
            );
        }
    }

    #[tokio::test]
    async fn print_refuses_a_body_over_5_mb_with_413() {
        let h = harness(true);
        let huge = "A".repeat(super::super::MAX_BODY + 1);
        let (status, _, _) = call(
            &h,
            post("/api/v1/print", None, serde_json::json!({ "image": huge })),
        )
        .await;
        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[tokio::test]
    async fn a_text_plain_print_from_a_page_is_refused_and_prints_nothing() {
        let h = harness(true);
        let req = Request::post("/api/v1/print")
            .header("content-type", "text/plain")
            .header("origin", "https://landau.ir")
            .body(Body::from(
                serde_json::json!({ "image": receipt_b64() }).to_string(),
            ))
            .unwrap();
        let (status, _, _) = call(&h, req).await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(printed(&h), 0);
    }

    #[tokio::test]
    async fn another_origin_is_refused_403_and_prints_nothing() {
        let h = harness(true);
        let (status, body, headers) = call(
            &h,
            post(
                "/api/v1/print",
                Some("https://evil.example"),
                serde_json::json!({ "image": receipt_b64() }),
            ),
        )
        .await;
        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::FORBIDDEN, Some("ORIGIN_NOT_ALLOWED"))
        );
        assert!(headers.get("access-control-allow-origin").is_none());
        assert_eq!(printed(&h), 0);
    }

    #[tokio::test]
    async fn a_preflight_from_an_allowed_origin_allows_the_private_network() {
        let h = harness(true);
        let req = Request::builder()
            .method("OPTIONS")
            .uri("/api/v1/print")
            .header("origin", "https://landau.ir")
            .header("access-control-request-method", "POST")
            .header("access-control-request-headers", "content-type")
            .header("access-control-request-private-network", "true")
            .body(Body::empty())
            .unwrap();
        let (status, _, headers) = call(&h, req).await;
        assert!(status.is_success(), "{status}");
        assert_eq!(
            headers.get("access-control-allow-origin").unwrap(),
            "https://landau.ir"
        );
        assert_eq!(
            headers.get("access-control-allow-private-network").unwrap(),
            "true"
        );
    }

    #[tokio::test]
    async fn settings_refuse_an_allowed_web_origin_and_answer_the_console() {
        let h = harness(true);
        let req = |origin: &str| {
            Request::get("/api/v1/settings")
                .header("origin", origin)
                .body(Body::empty())
                .unwrap()
        };
        let (status, body, _) = call(&h, req("https://landau.ir")).await;
        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::FORBIDDEN, Some("CONSOLE_ONLY"))
        );
        let (status, body, _) = call(&h, as_console(&h, req("tauri://localhost"))).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["port"], crate::settings::DEFAULT_PORT);
    }

    #[tokio::test]
    async fn settings_put_from_the_console_saves_validates_and_answers() {
        let h = harness(false);
        let mut next = Settings::default();
        next.threshold = 150;
        let (status, body, _) = call(&h, as_console(&h, put_settings(&next))).await;
        assert_eq!(
            (status, body["threshold"].as_u64()),
            (StatusCode::OK, Some(150))
        );
        assert_eq!(h.state.store.load().settings.threshold, 150);
        next.port = 0;
        let (status, _, _) = call(&h, as_console(&h, put_settings(&next))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            h.state.settings.read().unwrap().port,
            crate::settings::DEFAULT_PORT
        );
    }

    #[tokio::test]
    async fn http_settings_writes_are_refused_when_a_password_exists() {
        let h = harness(false);
        h.state.settings.write().unwrap().auth = Some(crate::settings::Auth {
            hash: crate::auth::hash_password("secret-123").unwrap(),
            idle_minutes: 15,
        });
        let next = Settings::default();
        let (status, body, _) = call(&h, as_console(&h, put_settings(&next))).await;
        assert_eq!(status, StatusCode::LOCKED);
        assert_eq!(body["code"], "LOCKED");
    }

    /// The raster rows of a sandboxed job: the bytes of its first `GS v 0` band.
    fn raster_rows(record: &serde_json::Value) -> Vec<u8> {
        let path = record["sandbox_path"].as_str().expect("a sandbox path");
        let bytes = std::fs::read(path).unwrap();
        let at = bytes
            .windows(4)
            .position(|w| w == [0x1D, 0x76, 0x30, 0x00])
            .expect("a raster command");
        let word = |i: usize| usize::from(u16::from_le_bytes([bytes[at + i], bytes[at + i + 1]]));
        bytes[at + 8..at + 8 + word(4) * word(6)].to_vec()
    }

    fn grey_b64(level: u8) -> String {
        base64::engine::general_purpose::STANDARD.encode(png(&RgbaImage::from_pixel(
            64,
            8,
            Rgba([level, level, level, 255]),
        )))
    }

    fn text_profile(threshold: u8, cut: Cut, feed_lines: u8) -> PrintProfile {
        PrintProfile {
            mode: Mode::Text,
            threshold,
            cut,
            feed_lines,
        }
    }

    #[tokio::test]
    async fn print_resolves_request_then_printer_then_global() {
        let h = harness(true);
        {
            let mut s = h.state.settings.write().unwrap();
            s.threshold = 160;
            s.printers[0].print = Some(text_profile(120, Cut::Partial, 4));
        }
        let print =
            |body: serde_json::Value| post("/api/v1/print", Some("https://landau.ir"), body);
        // Grey 140 is not below the counter's own 120: white.
        let (_, record, _) = call(&h, print(serde_json::json!({ "image": grey_b64(140) }))).await;
        assert!(raster_rows(&record).iter().all(|b| *b == 0), "{record}");
        // The request's 200 beats the printer's 120: black.
        let (_, record, _) = call(
            &h,
            print(serde_json::json!({ "image": grey_b64(140), "threshold": 200 })),
        )
        .await;
        assert!(raster_rows(&record).iter().all(|b| *b == 0xFF), "{record}");
        // The kitchen printer has no profile of its own and takes the global 160: black.
        let (_, record, _) = call(
            &h,
            print(serde_json::json!({ "image": grey_b64(140), "printer": "kitchen" })),
        )
        .await;
        assert!(raster_rows(&record).iter().all(|b| *b == 0xFF), "{record}");
    }

    #[tokio::test]
    async fn the_test_page_uses_the_printers_cut_and_feed() {
        let h = harness(true);
        h.state.settings.write().unwrap().printers[0].print = Some(text_profile(160, Cut::None, 0));
        let (status, record, _) = call(&h, post("/api/v1/test", None, serde_json::json!({}))).await;
        assert_eq!(status, StatusCode::OK);
        let bytes = std::fs::read(record["sandbox_path"].as_str().unwrap()).unwrap();
        // `ESC d 0` and nothing after it: no feed run, no `GS V` cut.
        assert!(
            bytes.ends_with(&[0x1B, 0x64, 0x00]),
            "{:02X?}",
            &bytes[bytes.len() - 8..]
        );
    }

    #[tokio::test]
    async fn a_put_without_print_keeps_the_stored_profile() {
        let h = harness(true);
        let own = text_profile(120, Cut::Partial, 4);
        h.state.settings.write().unwrap().printers[0].print = Some(own);
        let current = h.state.settings.read().unwrap().clone();
        // What a client that does not know the field sends: the printers with no `print`.
        let mut input = serde_json::to_value(SettingsInput::from_settings(&current)).unwrap();
        for printer in input["printers"].as_array_mut().unwrap() {
            printer.as_object_mut().unwrap().remove("print");
        }
        let request = Request::put("/api/v1/settings")
            .header("content-type", "application/json")
            .header("origin", "http://tauri.localhost")
            .body(Body::from(input.to_string()))
            .unwrap();
        let (status, body, _) = call(&h, as_console(&h, request)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            h.state.settings.read().unwrap().printers[0].print,
            Some(own)
        );
        assert_eq!(h.state.store.load().settings.printers[0].print, Some(own));
    }

    #[tokio::test]
    async fn a_put_changing_the_global_fields_moves_every_printer_that_followed_them() {
        let h = harness(true);
        let global = h.state.settings.read().unwrap().global_profile();
        let own = PrintProfile {
            threshold: 120,
            ..global
        };
        {
            let mut s = h.state.settings.write().unwrap();
            s.printers[0].print = Some(global);
            s.printers[1].print = Some(own);
        }
        // What the 1.0 console sends: every printer as it read it, and a new global value.
        let mut next = h.state.settings.read().unwrap().clone();
        next.threshold = 90;
        let (status, body, _) = call(&h, as_console(&h, put_settings(&next))).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let s = h.state.settings.read().unwrap();
        assert_eq!(s.threshold, 90);
        assert_eq!(s.printers[0].print.map(|p| p.threshold), Some(90));
        assert_eq!(s.printers[1].print, Some(own));
    }

    #[tokio::test]
    async fn a_printer_added_through_the_1_0_console_gets_the_shared_settings() {
        let h = harness(true);
        let mut next = h.state.settings.read().unwrap().clone();
        next.threshold = 140;
        // The 1.0 console's add(): a new printer with no `print`, the shared fields beside it.
        let mut added = next.printers[1].clone();
        added.id = "bar".into();
        added.print = None;
        next.printers.push(added);
        let (status, body, _) = call(&h, as_console(&h, put_settings(&next))).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["printers"][2]["print"]["threshold"], 140);
        let loaded = h.state.store.load();
        assert_eq!(
            loaded.settings.printers[2].print.map(|p| p.threshold),
            Some(140)
        );
        assert!(loaded.migration.is_none(), "{:?}", loaded.migration);
    }

    #[tokio::test]
    async fn a_print_records_the_origin_it_came_from() {
        let h = harness(true);
        let (status, body, _) = call(
            &h,
            post(
                "/api/v1/print",
                Some("https://landau.ir"),
                serde_json::json!({ "image": receipt_b64() }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["origin"], "https://landau.ir");
        assert_eq!(body["source"], "print");
    }

    #[tokio::test]
    async fn a_spooler_printer_reports_unknown_not_ready() {
        let h = harness(false);
        h.state.settings.write().unwrap().printers = vec![crate::settings::NamedPrinter {
            id: "counter".into(),
            label: String::new(),
            target: PrinterTarget {
                kind: TransportKind::WindowsSpooler,
                name: "XP-80C".into(),
                width_dots: 576,
                baud: None,
                flow: crate::transport::FlowControl::XonXoff,
            },
            print: None,
        }];
        let request = Request::get("/api/v1/printers/status")
            .header("origin", "tauri://localhost")
            .body(Body::empty())
            .unwrap();
        let (status, body, _) = call(&h, request).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["printers"][0]["id"], "counter");
        assert_eq!(body["printers"][0]["status"], "unknown");
    }

    #[tokio::test]
    async fn printers_status_lists_configured_printers_only() {
        let h = harness(true);
        let request = Request::get("/api/v1/printers/status")
            .header("origin", "tauri://localhost")
            .body(Body::empty())
            .unwrap();
        let (status, body, _) = call(&h, request).await;
        assert_eq!(status, StatusCode::OK);
        let ids: Vec<&str> = body["printers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, vec!["counter", "kitchen"]);
    }

    #[tokio::test]
    async fn test_without_a_printer_answers_unreachable() {
        let h = harness(false);
        let (status, body, _) = call(
            &h,
            as_console(
                &h,
                post(
                    "/api/v1/printers/test",
                    Some("tauri://localhost"),
                    serde_json::json!({ "kind": "network", "name": "127.0.0.1:1" }),
                ),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["reachable"], false);
        assert_eq!(body["status"], "unknown");
    }

    #[tokio::test]
    async fn a_connection_check_waits_for_the_printer_turn() {
        let h = harness(true);
        let target = h.state.settings.read().unwrap().printers[0].target.clone();
        let guard = h.state.jobs.connections().turn(&target).await;
        let check = call(
            &h,
            as_console(
                &h,
                post(
                    "/api/v1/printers/test",
                    Some("tauri://localhost"),
                    serde_json::json!({ "printer": "counter" }),
                ),
            ),
        );
        let result = tokio::time::timeout(std::time::Duration::from_millis(80), check).await;
        assert!(
            result.is_err(),
            "the check ran while a receipt held the printer"
        );
        drop(guard);
    }

    #[tokio::test]
    async fn clearing_jobs_needs_an_unlocked_console() {
        let h = harness(true);
        call(
            &h,
            post(
                "/api/v1/print",
                None,
                serde_json::json!({ "image": receipt_b64() }),
            ),
        )
        .await;
        h.state.settings.write().unwrap().auth = Some(crate::settings::Auth {
            hash: crate::auth::hash_password("secret-123").unwrap(),
            idle_minutes: 15,
        });
        let clear = || {
            as_console(
                &h,
                Request::delete("/api/v1/jobs")
                    .header("origin", "tauri://localhost")
                    .body(Body::empty())
                    .unwrap(),
            )
        };
        let (status, _, _) = call(&h, clear()).await;
        assert_eq!(status, StatusCode::LOCKED);
        h.state
            .auth
            .unlock(&h.state.settings.read().unwrap(), "secret-123")
            .unwrap();
        let (status, _, _) = call(&h, clear()).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert!(h.state.jobs.recent(10).is_empty());
    }

    #[tokio::test]
    async fn jobs_lists_the_newest_first() {
        let h = harness(true);
        for id in ["a", "b"] {
            call(
                &h,
                post(
                    "/api/v1/print",
                    None,
                    serde_json::json!({ "image": receipt_b64(), "job_id": id }),
                ),
            )
            .await;
        }
        let (_, body, _) = call(
            &h,
            Request::get("/api/v1/jobs?limit=1")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        let jobs = body["jobs"].as_array().unwrap();
        assert_eq!((jobs.len(), jobs[0]["job_id"].as_str()), (1, Some("b")));
    }

    #[tokio::test]
    async fn the_test_page_prints_at_the_printer_width() {
        let h = harness(true);
        let (status, body, _) = call(&h, post("/api/v1/test", None, serde_json::json!({}))).await;
        assert_eq!(
            (status, body["state"].as_str()),
            (StatusCode::OK, Some("SANDBOXED"))
        );
    }

    #[tokio::test]
    async fn a_rebound_host_is_refused_even_without_an_origin() {
        // DNS rebinding: evil.example now resolves to 127.0.0.1, and a same-origin GET carries no Origin.
        let h = harness(true);
        let req = Request::get("/api/v1/settings")
            .header("host", "evil.example:4381")
            .body(Body::empty())
            .unwrap();
        let (status, body, _) = call(&h, req).await;
        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::FORBIDDEN, Some("HOST_NOT_ALLOWED"))
        );
    }

    #[tokio::test]
    async fn the_loopback_host_at_the_configured_port_is_served() {
        let h = harness(true);
        for host in ["127.0.0.1:4381", "localhost:4381"] {
            let req = Request::get("/api/v1/settings")
                .header("host", host)
                .body(Body::empty())
                .unwrap();
            let (status, _, _) = call(&h, as_console(&h, req)).await;
            assert_eq!(status, StatusCode::OK, "{host}");
        }
        let req = Request::get("/api/v1/health")
            .header("host", "127.0.0.1:9999")
            .body(Body::empty())
            .unwrap();
        assert_eq!(call(&h, req).await.0, StatusCode::FORBIDDEN);
    }

    /// One sandbox printer `width` dots wide, as a Landau counter PC has, with Landau's site allowed.
    fn landau_harness(width: u32) -> Harness {
        let h = harness(true);
        {
            let mut settings = h.state.settings.write().unwrap();
            settings.printers.truncate(1);
            settings.printers[0].target.width_dots = width;
            settings.allowed_origins = vec!["https://landau.ir".to_string()];
        }
        h
    }

    fn black_b64(width: u32) -> String {
        base64::engine::general_purpose::STANDARD.encode(png(&RgbaImage::from_pixel(
            width,
            8,
            Rgba([0, 0, 0, 255]),
        )))
    }

    /// `xL`, `xH` of a sandboxed job's first `GS v 0`: the bytes in one raster row.
    fn raster_header(record: &serde_json::Value) -> (u8, u8) {
        let path = record["sandbox_path"].as_str().expect("a sandbox path");
        let bytes = std::fs::read(path).unwrap();
        let at = bytes
            .windows(4)
            .position(|w| w == [0x1D, 0x76, 0x30, 0x00])
            .expect("a raster command");
        (bytes[at + 4], bytes[at + 5])
    }

    #[tokio::test]
    async fn landau_contract() {
        // Landau's counter (lnd-frontend usePrinterBridge): health first, then print with these fields.
        let landau = Some("https://landau.ir");
        let h = landau_harness(576);
        let health = |origin: &str| {
            Request::get("/api/v1/health")
                .header("origin", origin)
                .body(Body::empty())
                .unwrap()
        };
        let (status, body, _) = call(&h, health("https://landau.ir")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["ready"], true, "{body}");
        assert!(body["default_printer"].is_string(), "{body}");
        assert_eq!(body["printer"]["width_dots"], 576);

        let receipt = |job_id: &str| {
            serde_json::json!({
                "image": format!("data:image/png;base64,{}", black_b64(576)),
                "width_dots": 576,
                "copies": 1,
                "job_id": job_id,
            })
        };
        let (status, first, _) = call(&h, post("/api/v1/print", landau, receipt("S1-80"))).await;
        assert_eq!(status, StatusCode::OK, "{first}");
        assert!(
            chrono::DateTime::parse_from_rfc3339(first["at"].as_str().unwrap()).is_ok(),
            "{first}"
        );
        assert!(first["printer"].is_string(), "{first}");
        assert_eq!(first["replayed"], false, "{first}");
        let sent = printed(&h);
        let (status, again, _) = call(&h, post("/api/v1/print", landau, receipt("S1-80"))).await;
        assert_eq!(status, StatusCode::OK, "{again}");
        assert_eq!(again["replayed"], true, "{again}");
        assert_eq!((&again["id"], &again["at"]), (&first["id"], &first["at"]));
        assert_eq!(printed(&h), sent, "the repeat printed again");

        // An 80 mm printer with a 512-dot head: Landau still sends 576.
        let narrow = landau_harness(512);
        let (status, body, _) =
            call(&narrow, post("/api/v1/print", landau, receipt("S1-81"))).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(
            body["width_warning"]
                .as_str()
                .is_some_and(|w| w.contains("scaled to fit")),
            "{body}"
        );
        assert_eq!(raster_header(&body), (64, 0));

        // A site not on the list: Landau's browser fallback starts from this answer.
        let (status, body, _) = call(&h, health("https://elsewhere.example")).await;
        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::FORBIDDEN, Some("ORIGIN_NOT_ALLOWED"))
        );
    }

    #[tokio::test]
    async fn a_wider_request_is_capped_and_warned() {
        let h = landau_harness(384);
        let (status, body, _) = call(
            &h,
            post(
                "/api/v1/print",
                None,
                serde_json::json!({ "image": black_b64(576), "width_dots": 576 }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(raster_header(&body), (48, 0));
        assert!(
            body["width_warning"]
                .as_str()
                .is_some_and(|w| w.contains("scaled to fit")),
            "{body}"
        );
    }

    #[tokio::test]
    async fn a_narrower_request_is_not_capped() {
        let h = landau_harness(576);
        let (status, body, _) = call(
            &h,
            post(
                "/api/v1/print",
                None,
                serde_json::json!({ "image": black_b64(384), "width_dots": 384 }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(raster_header(&body), (48, 0));
        assert!(body["width_warning"].is_null(), "{body}");
    }

    #[tokio::test]
    async fn a_test_page_width_outside_8_to_2048_is_refused_as_in_1_0() {
        let h = harness(true);
        for width in [4, 3000] {
            let (status, body, _) = call(
                &h,
                post(
                    "/api/v1/test",
                    None,
                    serde_json::json!({ "width_dots": width }),
                ),
            )
            .await;
            assert_eq!(
                (status, body["code"].as_str()),
                (StatusCode::BAD_REQUEST, Some("BAD_REQUEST")),
                "{width}: {body}"
            );
        }
        assert_eq!(printed(&h), 0, "an invalid width printed");
    }

    #[tokio::test]
    async fn a_test_page_wider_than_the_printer_is_capped() {
        let h = harness(true);
        let (status, body, _) = call(
            &h,
            post(
                "/api/v1/test",
                None,
                serde_json::json!({ "width_dots": 128 }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(raster_header(&body), (8, 0));
        assert!(
            body["width_warning"]
                .as_str()
                .is_some_and(|w| w.contains("scaled to fit")),
            "{body}"
        );
    }

    #[tokio::test]
    async fn a_repeated_job_id_answers_replayed_true() {
        let h = harness(true);
        let body = serde_json::json!({ "image": receipt_b64(), "job_id": "C-1" });
        let (_, first, _) = call(&h, post("/api/v1/print", None, body.clone())).await;
        let (status, again, _) = call(&h, post("/api/v1/print", None, body)).await;
        assert_eq!(first["replayed"], false, "{first}");
        assert_eq!(
            (status, again["replayed"].as_bool()),
            (StatusCode::OK, Some(true))
        );
        assert_eq!((&again["id"], &again["at"]), (&first["id"], &first["at"]));
    }

    #[tokio::test]
    async fn a_failed_job_id_retries_and_answers_replayed_false() {
        let h = harness(true);
        // A file stands where the sandbox printer writes, so the first attempt fails.
        let out = h.dir.path().join("out");
        std::fs::write(&out, b"in the way").unwrap();
        let body = serde_json::json!({ "image": receipt_b64(), "job_id": "C-2" });
        let (status, failed, _) = call(&h, post("/api/v1/print", None, body.clone())).await;
        assert_eq!(
            (
                status,
                failed["state"].as_str(),
                failed["replayed"].as_bool()
            ),
            (StatusCode::BAD_GATEWAY, Some("FAILED"), Some(false)),
            "{failed}"
        );
        std::fs::remove_file(&out).unwrap();
        let (status, retry, _) = call(&h, post("/api/v1/print", None, body)).await;
        assert_eq!(
            (status, retry["replayed"].as_bool()),
            (StatusCode::OK, Some(false)),
            "{retry}"
        );
        assert_ne!(retry["id"], failed["id"]);
    }

    #[tokio::test]
    async fn the_browser_console_may_send_a_tokened_delete() {
        // The console in a plain browser (dev, 127.0.0.1:14381) clears the history over HTTP; the
        // preflight must allow DELETE and the token header, or the browser never sends it.
        let h = harness(true);
        let req = Request::builder()
            .method("OPTIONS")
            .uri("/api/v1/jobs")
            .header("origin", "http://127.0.0.1:14381")
            .header("access-control-request-method", "DELETE")
            .header("access-control-request-headers", "x-console-token")
            .body(Body::empty())
            .unwrap();
        let (status, _, headers) = call(&h, req).await;
        assert!(status.is_success(), "{status}");
        let methods = headers
            .get("access-control-allow-methods")
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default();
        assert!(methods.contains("DELETE"), "{methods:?}");
    }

    fn token(h: &Harness) -> String {
        h.state.console_token.as_str().to_string()
    }

    /// Every console-only route, as a request with neither an Origin nor a token. A settings write
    /// would put `https://evil.example` on the allowed list.
    fn console_only_requests(h: &Harness) -> Vec<Request<Body>> {
        let mut widened = h.state.settings.read().unwrap().clone();
        widened.allowed_origins.push("https://evil.example".into());
        let json = |method: &str, path: &str, body: String| {
            Request::builder()
                .method(method)
                .uri(path)
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap()
        };
        vec![
            Request::get("/api/v1/settings")
                .body(Body::empty())
                .unwrap(),
            json(
                "PUT",
                "/api/v1/settings",
                serde_json::to_string(&SettingsInput::from_settings(&widened)).unwrap(),
            ),
            Request::get("/api/v1/diagnostics")
                .body(Body::empty())
                .unwrap(),
            Request::delete("/api/v1/jobs").body(Body::empty()).unwrap(),
            json(
                "POST",
                "/api/v1/printers/test",
                r#"{"printer":"counter"}"#.into(),
            ),
        ]
    }

    #[tokio::test]
    async fn a_console_route_refuses_no_origin_and_no_token() {
        // A local program with no Origin was the console in 1.0; without the token it no longer is.
        let h = harness(true);
        for req in console_only_requests(&h) {
            let route = format!("{} {}", req.method(), req.uri());
            let (status, body, _) = call(&h, req).await;
            assert_eq!(
                (status, body["code"].as_str()),
                (StatusCode::FORBIDDEN, Some("CONSOLE_ONLY")),
                "{route}"
            );
        }
        assert!(!h
            .state
            .settings
            .read()
            .unwrap()
            .allowed_origins
            .contains(&"https://evil.example".to_string()));
    }

    #[tokio::test]
    async fn a_console_route_refuses_a_wrong_or_partial_token() {
        let h = harness(true);
        let real = token(&h);
        for presented in [
            "wrong".to_string(),
            String::new(),
            real[..real.len() - 1].to_string(),
            format!("{real}0"),
        ] {
            for mut req in console_only_requests(&h) {
                let headers = req.headers_mut();
                headers.insert("origin", "tauri://localhost".parse().unwrap());
                headers.insert("x-console-token", presented.parse().unwrap());
                let route = format!("{} {}", req.method(), req.uri());
                let (status, body, _) = call(&h, req).await;
                assert_eq!(
                    (status, body["code"].as_str()),
                    (StatusCode::FORBIDDEN, Some("CONSOLE_ONLY")),
                    "{route} with {presented:?}"
                );
            }
        }
    }

    #[tokio::test]
    async fn a_console_route_accepts_the_token_without_origin() {
        // printd's operator and the smoke script: a local program holding console.token.
        let h = harness(true);
        let with_token = |req: axum::http::request::Builder| {
            req.header("x-console-token", token(&h))
                .body(Body::empty())
                .unwrap()
        };
        let (status, body, _) = call(&h, with_token(Request::get("/api/v1/settings"))).await;
        assert_eq!(
            (status, body["port"].as_u64()),
            (StatusCode::OK, Some(crate::settings::DEFAULT_PORT as u64))
        );
        let (status, _, _) = call(&h, with_token(Request::get("/api/v1/diagnostics"))).await;
        assert_eq!(status, StatusCode::OK);
        let (status, _, _) = call(&h, with_token(Request::delete("/api/v1/jobs"))).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn a_website_origin_with_the_right_token_is_still_refused() {
        // A page that somehow learned the token is still a page: the 1.0 origin rule stands.
        let h = landau_harness(576);
        for req in [
            Request::get("/api/v1/settings"),
            Request::get("/api/v1/diagnostics"),
            Request::delete("/api/v1/jobs"),
        ] {
            let req = req
                .header("origin", "https://landau.ir")
                .header("x-console-token", token(&h))
                .body(Body::empty())
                .unwrap();
            let (status, body, _) = call(&h, req).await;
            assert_eq!(
                (status, body["code"].as_str()),
                (StatusCode::FORBIDDEN, Some("CONSOLE_ONLY"))
            );
        }
        let check = Request::post("/api/v1/printers/test")
            .header("content-type", "application/json")
            .header("origin", "https://landau.ir")
            .header("x-console-token", token(&h))
            .body(Body::from(r#"{"printer":"counter"}"#))
            .unwrap();
        assert_eq!(call(&h, check).await.0, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn print_and_health_ignore_the_token() {
        let h = landau_harness(576);
        let landau = Some("https://landau.ir");
        let (status, _, _) = call(
            &h,
            Request::get("/api/v1/health")
                .header("origin", "https://landau.ir")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let receipt = serde_json::json!({ "image": black_b64(576) });
        let (status, body, _) = call(&h, post("/api/v1/print", landau, receipt.clone())).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        // A wrong token on a print is not a console request; it prints as in 1.0.
        let mut wrong = post("/api/v1/print", landau, receipt);
        wrong
            .headers_mut()
            .insert("x-console-token", "wrong".parse().unwrap());
        let (status, body, _) = call(&h, wrong).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }

    #[tokio::test]
    async fn the_openapi_document_lists_the_print_route() {
        let (status, body, _) = call(
            &harness(false),
            Request::get("/api/openapi.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(body["paths"]["/api/v1/print"].is_object());
    }
}
