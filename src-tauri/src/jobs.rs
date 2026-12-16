//! The print queue: one job at a time, in submission order, each recorded with an honest state.
//!
//! A `job_id` the caller repeats within [`IDEMPOTENCY_WINDOW`] answers the first job's record and
//! prints nothing: a double tap, a retry after a lost reply or a reloaded page must never put a
//! second receipt in the customer's hand.

use crate::escpos::{self, PrintOptions};
use crate::raster::{self, Bitmap, Mode, RasterError};
use crate::transport::{self, Delivery, PrinterTarget, Transport, TransportError, TransportKind};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const IDEMPOTENCY_WINDOW: Duration = Duration::from_secs(10 * 60);
/// How many finished jobs the log keeps.
pub const LOG_SIZE: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum JobState {
    /// Accepted and being printed right now; a restart turns it into `FAILED`.
    #[serde(rename = "IN_FLIGHT")]
    InFlight,
    /// A print spooler accepted the job; whether paper came out is the spooler's to know.
    Spooled,
    /// A device or socket took every byte.
    Sent,
    /// Written to the sandbox folder.
    Sandboxed,
    Failed,
}

/// Where a job came from: a site's API call, the console's test page, or the tray's test page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum JobSource {
    #[default]
    Print,
    Test,
    Tray,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct JobRecord {
    pub id: String,
    pub job_id: Option<String>,
    pub state: JobState,
    pub error: Option<String>,
    pub printer: String,
    pub kind: TransportKind,
    pub at: DateTime<Utc>,
    /// Printed rows (dots tall) per copy.
    pub rows: u32,
    pub bytes: usize,
    pub sandbox_path: Option<String>,
    #[serde(default)]
    pub source: JobSource,
    /// The web origin a page printed from; absent for a local program and for the console.
    #[serde(default)]
    pub origin: Option<String>,
    /// A word to the operator when the image and the configured width disagree by more than 10 %.
    #[serde(default)]
    pub width_warning: Option<String>,
}

/// A print request whose image is already decoded from its transport encoding.
pub struct PrintRequest {
    pub png: Vec<u8>,
    pub mode: Mode,
    pub threshold: u8,
    pub options: PrintOptions,
    pub job_id: Option<String>,
    /// The web origin the request came from, for the record.
    pub origin: Option<String>,
    /// Why the width was lowered to the printer's, when it was ([`capped_width`]); recorded in place
    /// of the mismatch warning.
    pub width_note: Option<String>,
}

/// A submitted print: its record, and whether that record answers an earlier job with the same
/// `job_id` instead of a new print.
#[derive(Debug, Clone)]
pub struct Submitted {
    pub record: JobRecord,
    pub replayed: bool,
}

/// What a job carries besides its pixels and print options.
struct JobMeta {
    job_id: Option<String>,
    source: JobSource,
    origin: Option<String>,
    width_warning: Option<String>,
}

/// The width to print at: a request may lower the printer's width but never raise it. A wider
/// request is printed at the printer's width, scaled to fit, with a note that says so.
pub fn capped_width(requested: Option<u32>, configured: u32) -> (u32, Option<String>) {
    match requested {
        Some(asked) if asked > configured => (
            configured,
            Some(format!(
                "asked for {asked} dots; this printer prints {configured} — scaled to fit"
            )),
        ),
        Some(asked) => (asked, None),
        None => (configured, None),
    }
}

/// A width mismatch worth telling the operator about: more than 10 % either way.
pub fn needs_width_warning(source: u32, target: u32) -> Option<String> {
    let (source, target) = (u64::from(source), u64::from(target));
    let difference = source.abs_diff(target);
    if difference * 10 > target {
        Some(format!(
            "the image is {source} dots wide but this printer prints {target}"
        ))
    } else {
        None
    }
}

pub type Opener =
    Arc<dyn Fn(&PrinterTarget) -> Result<Box<dyn Transport>, TransportError> + Send + Sync>;

/// One lock per `job_id` while a twin may be waiting on it.
type ClaimLock = Arc<tokio::sync::Mutex<()>>;

/// The opener every real queue uses: [`transport::open`] with the sandbox folder as its default.
pub fn default_opener(sandbox_dir: PathBuf) -> Opener {
    Arc::new(move |target| transport::open(target, &sandbox_dir))
}

struct Inner {
    log: VecDeque<JobRecord>,
    seen: HashMap<String, (Instant, JobRecord)>,
}

/// The queue's state, shared with the task each job runs in.
struct Shared {
    inner: Mutex<Inner>,
    /// One claim per `job_id` while a job with it is waiting or printing, taken before any printer's turn — always in
    /// that order, so two locks never deadlock. It keeps the idempotency global: a twin sent to another printer waits
    /// on the claim, then finds the first job's record, instead of printing on its own printer at the same time.
    claims: Mutex<HashMap<String, ClaimLock>>,
    opener: Opener,
    window: Duration,
    /// Where the log is kept; `None` for tests and for a queue that must not touch disk.
    path: Option<PathBuf>,
    persist_warned: AtomicBool,
    /// One writer at a time: two printers finishing together must not interleave one temp file.
    persist_lock: Mutex<()>,
}

/// A held `job_id` claim; on drop it leaves the map clean when nobody else waits on it.
struct Claim {
    shared: Arc<Shared>,
    job_id: String,
    guard: Option<tokio::sync::OwnedMutexGuard<()>>,
}

impl Drop for Claim {
    fn drop(&mut self) {
        let mut claims = self.shared.claims.lock().expect("claims lock");
        // The map and this guard hold two references; any more is a twin still waiting, which keeps the entry.
        if claims
            .get(&self.job_id)
            .is_some_and(|lock| Arc::strong_count(lock) <= 2)
        {
            claims.remove(&self.job_id);
        }
        self.guard.take();
    }
}

pub struct JobQueue {
    shared: Arc<Shared>,
    connections: Arc<crate::connections::Connections>,
}

impl JobQueue {
    pub fn new(opener: Opener) -> Self {
        Self::with_window(opener, IDEMPOTENCY_WINDOW)
    }

    pub fn with_window(opener: Opener, window: Duration) -> Self {
        Self::build(opener, window, None)
    }

    /// A queue whose log survives a restart, kept at `path`.
    pub fn with_store(opener: Opener, window: Duration, path: PathBuf) -> Self {
        Self::build(opener, window, Some(path))
    }

    fn build(opener: Opener, window: Duration, path: Option<PathBuf>) -> Self {
        let mut inner = Inner {
            log: VecDeque::with_capacity(LOG_SIZE),
            seen: HashMap::new(),
        };
        if let Some(path) = &path {
            load_into(path, window, &mut inner);
        }
        JobQueue {
            shared: Arc::new(Shared {
                inner: Mutex::new(inner),
                claims: Mutex::new(HashMap::new()),
                opener,
                window,
                path,
                persist_warned: AtomicBool::new(false),
                persist_lock: Mutex::new(()),
            }),
            connections: Arc::new(crate::connections::Connections::default()),
        }
    }

    /// Opens `target` as a print would, without printing: the connection check.
    pub fn open(&self, target: &PrinterTarget) -> Result<Box<dyn Transport>, TransportError> {
        (self.shared.opener)(target)
    }

    /// The printer turns this queue holds, shared with the status reader.
    pub fn connections(&self) -> Arc<crate::connections::Connections> {
        self.connections.clone()
    }

    /// Rasterises and prints `req` on `target`. An image that cannot be printed is the caller's
    /// error and is returned as such, unlogged; a transport failure is a `FAILED` record.
    ///
    /// The turn is taken here, in submission order (tokio's mutex is fair), and the job then runs
    /// in a task of its own: a caller that stops waiting — a closed connection, a reloaded page —
    /// can no longer leave a job half printed and unrecorded, which would let its retry print twice.
    pub async fn submit(
        &self,
        target: &PrinterTarget,
        req: PrintRequest,
    ) -> Result<Submitted, RasterError> {
        // Answer a repeat before waiting for a turn or spending the CPU on its image.
        if let Some(record) = self.shared.repeat_of(req.job_id.as_deref()) {
            return Ok(Submitted {
                record,
                replayed: true,
            });
        }
        let claim = Shared::claim(&self.shared, req.job_id.as_deref()).await;
        let turn = self.connections.turn(target).await;
        let (shared, target) = (self.shared.clone(), target.clone());
        // The header is enough to warn about a width mismatch; the pixels stay for the blocking task.
        let source_width = image::ImageReader::new(std::io::Cursor::new(&req.png))
            .with_guessed_format()
            .ok()
            .and_then(|reader| reader.into_dimensions().ok())
            .map(|(width, _)| width);
        let PrintRequest {
            png,
            mode,
            threshold,
            options,
            job_id,
            origin,
            width_note,
        } = req;
        let width_warning = width_note.or_else(|| {
            source_width.and_then(|width| needs_width_warning(width, target.width_dots))
        });
        tokio::spawn(async move {
            let (_claim, _turn) = (claim, turn);
            // Checked again in turn: a twin submitted earlier has finished by now.
            if let Some(record) = shared.repeat_of(job_id.as_deref()) {
                return Ok(Submitted {
                    record,
                    replayed: true,
                });
            }
            let width = target.width_dots;
            let bitmap = tokio::task::spawn_blocking(move || {
                raster::rasterize(&png, width, mode, threshold)
            })
            .await
            .map_err(|e| RasterError::Decode(format!("the image task stopped: {e}")))??;
            let record = shared
                .print(
                    &target,
                    bitmap,
                    options,
                    JobMeta {
                        job_id,
                        source: JobSource::Print,
                        origin,
                        width_warning,
                    },
                )
                .await;
            Ok(Submitted {
                record,
                replayed: false,
            })
        })
        .await
        .map_err(|e| RasterError::Decode(format!("the print task stopped: {e}")))?
    }

    /// Prints an already-rasterised bitmap (the test page) on `target`, in turn, as [`Self::submit`].
    /// `width_note` is recorded as the record's width warning ([`capped_width`]).
    pub async fn submit_bitmap(
        &self,
        target: &PrinterTarget,
        bitmap: Bitmap,
        options: PrintOptions,
        job_id: Option<String>,
        source: JobSource,
        width_note: Option<String>,
    ) -> JobRecord {
        let claim = Shared::claim(&self.shared, job_id.as_deref()).await;
        let turn = self.connections.turn(target).await;
        let (shared, target) = (self.shared.clone(), target.clone());
        tokio::spawn(async move {
            let (_claim, _turn) = (claim, turn);
            if let Some(record) = shared.repeat_of(job_id.as_deref()) {
                return record;
            }
            shared
                .print(
                    &target,
                    bitmap,
                    options,
                    JobMeta {
                        job_id,
                        source,
                        origin: None,
                        width_warning: width_note,
                    },
                )
                .await
        })
        .await
        .expect("a print task does not panic")
    }

    /// The newest `limit` records, newest first.
    pub fn recent(&self, limit: usize) -> Vec<JobRecord> {
        self.shared
            .inner
            .lock()
            .expect("job log lock")
            .log
            .iter()
            .take(limit)
            .cloned()
            .collect()
    }

    /// Jobs accepted but not yet finished.
    pub fn in_flight(&self) -> usize {
        self.shared
            .inner
            .lock()
            .expect("job log lock")
            .log
            .iter()
            .filter(|record| record.state == JobState::InFlight)
            .count()
    }

    /// Waits until nothing is printing, or `timeout` passes; `false` means a job is still in flight.
    pub async fn wait_idle(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while self.in_flight() > 0 {
            if Instant::now() >= deadline {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        true
    }

    /// Empties the history and the idempotency index.
    pub fn clear(&self) {
        {
            let mut inner = self.shared.inner.lock().expect("job log lock");
            inner.log.clear();
            inner.seen.clear();
        }
        self.shared.persist();
    }
}

impl Shared {
    /// Waits for, then holds, the claim on `job_id`; nothing to claim for a job without one.
    async fn claim(shared: &Arc<Shared>, job_id: Option<&str>) -> Option<Claim> {
        let job_id = job_id?.to_string();
        let lock = shared
            .claims
            .lock()
            .expect("claims lock")
            .entry(job_id.clone())
            .or_default()
            .clone();
        let guard = lock.lock_owned().await;
        Some(Claim {
            shared: shared.clone(),
            job_id,
            guard: Some(guard),
        })
    }

    /// Sends one job and records it, from acceptance to outcome. The caller holds the turn.
    async fn print(
        &self,
        target: &PrinterTarget,
        bitmap: Bitmap,
        options: PrintOptions,
        meta: JobMeta,
    ) -> JobRecord {
        let JobMeta {
            job_id,
            source,
            origin,
            width_warning,
        } = meta;
        let bytes = escpos::job_bytes(&bitmap, &options);
        let accepted = JobRecord {
            id: uuid::Uuid::new_v4().to_string(),
            job_id,
            state: JobState::InFlight,
            error: None,
            printer: target.name.clone(),
            kind: target.kind,
            at: Utc::now(),
            rows: bitmap.height,
            bytes: bytes.len(),
            sandbox_path: None,
            source,
            origin,
            width_warning,
        };
        self.upsert(accepted.clone());

        let outcome = match (self.opener)(target) {
            Ok(transport) => transport.send(&bytes, &bitmap).await,
            Err(e) => Err(e),
        };
        let (state, error, sandbox_path) = match outcome {
            Ok(Delivery::Spooled) => (JobState::Spooled, None, None),
            Ok(Delivery::Sent) => (JobState::Sent, None, None),
            Ok(Delivery::Sandboxed { path }) => (JobState::Sandboxed, None, Some(path)),
            Err(TransportError::Failed(message)) => (JobState::Failed, Some(message), None),
        };
        let record = JobRecord {
            state,
            error,
            sandbox_path,
            ..accepted
        };
        if state == JobState::Failed {
            tracing::warn!(job = %record.id, printer = %record.printer, error = ?record.error, "print job failed");
        }
        self.upsert(record.clone());
        record
    }

    /// Puts a record in the log (newest first, keeping the newest [`LOG_SIZE`]), updates the
    /// idempotency index and writes the file. A failed attempt is not remembered, so it can retry.
    fn upsert(&self, record: JobRecord) {
        {
            let mut inner = self.inner.lock().expect("job log lock");
            if let Some(existing) = inner.log.iter_mut().find(|r| r.id == record.id) {
                *existing = record.clone();
            } else {
                if inner.log.len() == LOG_SIZE {
                    inner.log.pop_back();
                }
                inner.log.push_front(record.clone());
            }
            match record.state {
                JobState::Failed => {
                    if let Some(job_id) = &record.job_id {
                        inner.seen.remove(job_id);
                    }
                }
                JobState::InFlight => {}
                _ => {
                    if let Some(job_id) = &record.job_id {
                        inner
                            .seen
                            .insert(job_id.clone(), (Instant::now(), record.clone()));
                    }
                }
            }
        }
        self.persist();
    }

    /// Writes the log beside the settings; a failure is logged once and never fails a print.
    fn persist(&self) {
        let Some(path) = &self.path else {
            return;
        };
        // The snapshot and the write happen under one lock, so the file always ends on the last
        // complete state and two printers finishing together never share the temp file.
        let _guard = self.persist_lock.lock().expect("persist lock");
        let records: Vec<JobRecord> = self
            .inner
            .lock()
            .expect("job log lock")
            .log
            .iter()
            .cloned()
            .collect();
        if let Err(e) = write_records(path, &records) {
            if !self.persist_warned.swap(true, Ordering::Relaxed) {
                tracing::warn!(path = %path.display(), "the job log could not be written: {e}");
            }
        }
    }

    /// The record a repeated `job_id` answers, while its window lasts; expired entries are dropped.
    fn repeat_of(&self, job_id: Option<&str>) -> Option<JobRecord> {
        let job_id = job_id?;
        let mut inner = self.inner.lock().expect("job log lock");
        let window = self.window;
        inner.seen.retain(|_, (at, _)| at.elapsed() < window);
        inner.seen.get(job_id).map(|(_, record)| record.clone())
    }
}

/// Reads a saved log, turning a job a restart cut off into a visible failure and rebuilding the
/// ten-minute idempotency index from the successes.
fn load_into(path: &Path, window: Duration, inner: &mut Inner) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let Ok(mut records) = serde_json::from_str::<Vec<JobRecord>>(&text) else {
        tracing::warn!(path = %path.display(), "the job log is not readable; starting empty");
        return;
    };
    for record in &mut records {
        if record.state == JobState::InFlight {
            record.state = JobState::Failed;
            record.error = Some("interrupted by a restart".to_string());
        }
    }
    for record in &records {
        if record.state == JobState::Failed || record.state == JobState::InFlight {
            continue;
        }
        let Some(job_id) = &record.job_id else {
            continue;
        };
        let age = Utc::now().signed_duration_since(record.at);
        if age.to_std().is_ok_and(|age| age < window) {
            inner
                .seen
                .insert(job_id.clone(), (Instant::now(), record.clone()));
        }
    }
    inner.log = records.into();
}

fn write_records(path: &Path, records: &[JobRecord]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(
        &tmp,
        serde_json::to_vec(records).expect("job records serialise"),
    )?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::tests::png;
    use image::{Rgba, RgbaImage};

    #[derive(Default)]
    struct Fake {
        sends: Mutex<Vec<Vec<u8>>>,
        fail: Option<String>,
    }

    struct FakeTransport(Arc<Fake>);

    #[async_trait::async_trait]
    impl Transport for FakeTransport {
        async fn send(&self, bytes: &[u8], _bitmap: &Bitmap) -> Result<Delivery, TransportError> {
            tokio::time::sleep(Duration::from_millis(5)).await;
            self.0.sends.lock().unwrap().push(bytes.to_vec());
            match &self.0.fail {
                Some(msg) => Err(TransportError::Failed(msg.clone())),
                None => Ok(Delivery::Spooled),
            }
        }
    }

    fn queue(fake: Arc<Fake>, window: Duration) -> JobQueue {
        JobQueue::with_window(
            Arc::new(move |_| Ok(Box::new(FakeTransport(fake.clone())) as Box<dyn Transport>)),
            window,
        )
    }

    fn target() -> PrinterTarget {
        PrinterTarget {
            kind: TransportKind::WindowsSpooler,
            name: "XP-80C".into(),
            width_dots: 64,
            baud: None,
            flow: crate::transport::FlowControl::XonXoff,
        }
    }

    fn request(job_id: Option<&str>) -> PrintRequest {
        PrintRequest {
            png: png(&RgbaImage::from_pixel(64, 10, Rgba([0, 0, 0, 255]))),
            mode: Mode::Text,
            threshold: 160,
            options: PrintOptions::default(),
            job_id: job_id.map(str::to_string),
            origin: None,
            width_note: None,
        }
    }

    fn queue_at(path: std::path::PathBuf, fake: Arc<Fake>) -> JobQueue {
        JobQueue::with_store(
            Arc::new(move |_| Ok(Box::new(FakeTransport(fake.clone())) as Box<dyn Transport>)),
            IDEMPOTENCY_WINDOW,
            path,
        )
    }

    #[tokio::test]
    async fn prints_and_records_a_spooled_job() {
        let fake = Arc::new(Fake::default());
        let q = queue(fake.clone(), IDEMPOTENCY_WINDOW);
        let record = q.submit(&target(), request(None)).await.unwrap().record;
        assert_eq!(record.state, JobState::Spooled);
        assert_eq!((record.rows, record.printer.as_str()), (10, "XP-80C"));
        assert_eq!(fake.sends.lock().unwrap().len(), 1);
        assert_eq!(record.bytes, fake.sends.lock().unwrap()[0].len());
    }

    #[tokio::test]
    async fn a_repeated_job_id_within_the_window_answers_the_first_record_and_prints_once() {
        let fake = Arc::new(Fake::default());
        let q = Arc::new(queue(fake.clone(), IDEMPOTENCY_WINDOW));
        // Two submits racing, as a double tap does.
        let t = target();
        let (a, b) = tokio::join!(
            q.submit(&t, request(Some("sale-7"))),
            q.submit(&t, request(Some("sale-7")))
        );
        assert_eq!(a.unwrap().record.id, b.unwrap().record.id);
        assert_eq!(fake.sends.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn after_the_window_the_same_job_id_prints_again() {
        let fake = Arc::new(Fake::default());
        let q = queue(fake.clone(), Duration::from_millis(30));
        let first = q
            .submit(&target(), request(Some("sale-7")))
            .await
            .unwrap()
            .record;
        tokio::time::sleep(Duration::from_millis(60)).await;
        let second = q
            .submit(&target(), request(Some("sale-7")))
            .await
            .unwrap()
            .record;
        assert_ne!(first.id, second.id);
        assert_eq!(fake.sends.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn jobs_run_in_submission_order_without_interleaving() {
        let fake = Arc::new(Fake::default());
        let q = Arc::new(queue(fake.clone(), IDEMPOTENCY_WINDOW));
        let mut tasks = Vec::new();
        for i in 0..5u8 {
            let q = q.clone();
            let mut req = request(None);
            req.options.feed_lines = i;
            tasks.push(tokio::spawn(async move {
                q.submit(&target(), req).await.unwrap().record
            }));
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        for t in tasks {
            t.await.unwrap();
        }
        let feeds: Vec<u8> = fake
            .sends
            .lock()
            .unwrap()
            .iter()
            .map(|b| b[b.len() - 5])
            .collect();
        assert_eq!(feeds, vec![0, 1, 2, 3, 4]);
    }

    /// A printer that takes the bytes at once, then spends `hold` printing them.
    struct SlowPrinter(Arc<Fake>, Duration);

    #[async_trait::async_trait]
    impl Transport for SlowPrinter {
        async fn send(&self, bytes: &[u8], _bitmap: &Bitmap) -> Result<Delivery, TransportError> {
            self.0.sends.lock().unwrap().push(bytes.to_vec());
            tokio::time::sleep(self.1).await;
            Ok(Delivery::Sent)
        }
    }

    #[tokio::test]
    async fn a_request_cancelled_mid_print_still_records_its_job_so_the_retry_prints_nothing() {
        // The page reloads while the receipt is on the wire: the server drops the request's future.
        let fake = Arc::new(Fake::default());
        let printer = fake.clone();
        let q = JobQueue::new(Arc::new(move |_| {
            Ok(
                Box::new(SlowPrinter(printer.clone(), Duration::from_millis(150)))
                    as Box<dyn Transport>,
            )
        }));
        let t = target();
        let cancelled = tokio::time::timeout(
            Duration::from_millis(40),
            q.submit(&t, request(Some("sale-1"))),
        )
        .await;
        assert!(
            cancelled.is_err(),
            "the first request should have been cut off mid-print"
        );
        let retry = q.submit(&t, request(Some("sale-1"))).await.unwrap().record;
        assert_eq!(
            fake.sends.lock().unwrap().len(),
            1,
            "the retry printed a second receipt"
        );
        assert_eq!(retry.job_id.as_deref(), Some("sale-1"));
        assert_eq!(q.recent(10).len(), 1);
    }

    #[tokio::test]
    async fn two_printers_print_at_the_same_time() {
        let fake = Arc::new(Fake::default());
        let printer = fake.clone();
        let q = Arc::new(JobQueue::new(Arc::new(move |_| {
            Ok(
                Box::new(SlowPrinter(printer.clone(), Duration::from_millis(200)))
                    as Box<dyn Transport>,
            )
        })));
        let counter = target();
        let kitchen = PrinterTarget {
            name: "XP-58".into(),
            ..target()
        };
        let started = Instant::now();
        let (a, b) = tokio::join!(
            q.submit(&counter, request(None)),
            q.submit(&kitchen, request(None))
        );
        a.unwrap();
        b.unwrap();
        // Each holds its own printer for 200 ms; one after the other would take at least 400 ms.
        assert!(
            started.elapsed() < Duration::from_millis(380),
            "{:?}",
            started.elapsed()
        );
    }

    #[tokio::test]
    async fn one_job_id_sent_to_two_printers_at_once_prints_once() {
        // A retry after the default printer changed: the same receipt, now resolved to another printer.
        let fake = Arc::new(Fake::default());
        let printer = fake.clone();
        let q = JobQueue::new(Arc::new(move |_| {
            Ok(
                Box::new(SlowPrinter(printer.clone(), Duration::from_millis(120)))
                    as Box<dyn Transport>,
            )
        }));
        let (counter, kitchen) = (
            target(),
            PrinterTarget {
                name: "XP-58".into(),
                ..target()
            },
        );
        let (a, b) = tokio::join!(
            q.submit(&counter, request(Some("sale-2"))),
            q.submit(&kitchen, request(Some("sale-2")))
        );
        assert_eq!(a.unwrap().record.id, b.unwrap().record.id);
        assert_eq!(
            fake.sends.lock().unwrap().len(),
            1,
            "the receipt printed on both printers"
        );
    }

    #[tokio::test]
    async fn one_printer_still_takes_its_jobs_one_at_a_time() {
        let fake = Arc::new(Fake::default());
        let printer = fake.clone();
        let q = Arc::new(JobQueue::new(Arc::new(move |_| {
            Ok(
                Box::new(SlowPrinter(printer.clone(), Duration::from_millis(120)))
                    as Box<dyn Transport>,
            )
        })));
        let t = target();
        let started = Instant::now();
        let (a, b) = tokio::join!(q.submit(&t, request(None)), q.submit(&t, request(None)));
        a.unwrap();
        b.unwrap();
        assert!(
            started.elapsed() >= Duration::from_millis(240),
            "{:?}",
            started.elapsed()
        );
    }

    #[tokio::test]
    async fn a_tall_receipt_submitted_first_prints_first() {
        let fake = Arc::new(Fake::default());
        let q = Arc::new(queue(fake.clone(), IDEMPOTENCY_WINDOW));
        let tall = PrintRequest {
            png: png(&RgbaImage::from_pixel(64, 15_000, Rgba([0, 0, 0, 255]))),
            ..request(None)
        };
        let short = request(None);
        let (qa, qb) = (q.clone(), q.clone());
        let a = tokio::spawn(async move { qa.submit(&target(), tall).await.unwrap().record });
        tokio::time::sleep(Duration::from_millis(2)).await;
        let b = tokio::spawn(async move { qb.submit(&target(), short).await.unwrap().record });
        let (a, b) = (a.await.unwrap(), b.await.unwrap());
        let sends = fake.sends.lock().unwrap();
        assert_eq!(
            sends[0].len(),
            a.bytes,
            "the short receipt jumped the queue"
        );
        assert_eq!(sends[1].len(), b.bytes);
    }

    #[tokio::test]
    async fn the_log_keeps_the_newest_200_newest_first() {
        let q = queue(Arc::new(Fake::default()), IDEMPOTENCY_WINDOW);
        for _ in 0..(LOG_SIZE + 5) {
            q.submit_bitmap(
                &target(),
                Bitmap::blank(64, 1),
                PrintOptions::default(),
                None,
                JobSource::Test,
                None,
            )
            .await;
        }
        let all = q.recent(1000);
        assert_eq!(all.len(), LOG_SIZE);
        assert!(all[0].at >= all[LOG_SIZE - 1].at);
        assert_eq!(q.recent(3).len(), 3);
    }

    #[tokio::test]
    async fn a_transport_error_records_failed_with_its_message() {
        let fake = Arc::new(Fake {
            fail: Some("the printer is out of paper".into()),
            ..Fake::default()
        });
        let q = queue(fake, IDEMPOTENCY_WINDOW);
        let record = q.submit(&target(), request(None)).await.unwrap().record;
        assert_eq!(record.state, JobState::Failed);
        assert_eq!(record.error.as_deref(), Some("the printer is out of paper"));
        assert_eq!(q.recent(1)[0].id, record.id);
    }

    #[tokio::test]
    async fn a_failed_job_id_may_be_retried_at_once() {
        // A failure printed nothing, so the same job_id must not be stuck on it for ten minutes.
        let fake = Arc::new(Fake {
            fail: Some("offline".into()),
            ..Fake::default()
        });
        let q = queue(fake.clone(), IDEMPOTENCY_WINDOW);
        q.submit(&target(), request(Some("sale-9"))).await.unwrap();
        q.submit(&target(), request(Some("sale-9"))).await.unwrap();
        assert_eq!(fake.sends.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn an_unreadable_image_is_the_callers_error_and_is_not_logged() {
        let q = queue(Arc::new(Fake::default()), IDEMPOTENCY_WINDOW);
        let mut req = request(None);
        req.png = b"nope".to_vec();
        assert!(matches!(
            q.submit(&target(), req).await,
            Err(RasterError::Decode(_))
        ));
        assert!(q.recent(10).is_empty());
    }

    #[tokio::test]
    async fn an_unopenable_printer_is_a_failed_record() {
        let q = JobQueue::new(Arc::new(|_| {
            Err(TransportError::Failed("no such printer".into()))
        }));
        let record = q.submit(&target(), request(None)).await.unwrap().record;
        assert_eq!(
            (record.state, record.error.as_deref()),
            (JobState::Failed, Some("no such printer"))
        );
    }

    #[tokio::test]
    async fn the_job_log_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("jobs.json");
        let fake = Arc::new(Fake::default());
        queue_at(path.clone(), fake.clone())
            .submit(&target(), request(None))
            .await
            .unwrap();

        let reloaded = JobQueue::with_store(
            Arc::new(|_| unreachable!("a reloaded queue prints nothing")),
            IDEMPOTENCY_WINDOW,
            path,
        );
        let records = reloaded.recent(10);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].state, JobState::Spooled);
    }

    #[tokio::test]
    async fn a_successful_job_id_is_still_blocked_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("jobs.json");
        let fake = Arc::new(Fake::default());
        queue_at(path.clone(), fake.clone())
            .submit(&target(), request(Some("sale-11")))
            .await
            .unwrap();

        let reloaded = queue_at(path, fake.clone());
        let record = reloaded
            .submit(&target(), request(Some("sale-11")))
            .await
            .unwrap()
            .record;
        assert_eq!(record.job_id.as_deref(), Some("sale-11"));
        assert_eq!(
            fake.sends.lock().unwrap().len(),
            1,
            "the retry printed a second receipt"
        );
    }

    #[tokio::test]
    async fn an_in_flight_job_becomes_failed_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("jobs.json");
        let record = JobRecord {
            id: "j1".into(),
            job_id: Some("sale-12".into()),
            state: JobState::InFlight,
            error: None,
            printer: "XP-80C".into(),
            kind: TransportKind::WindowsSpooler,
            at: Utc::now(),
            rows: 10,
            bytes: 5,
            sandbox_path: None,
            source: JobSource::Print,
            origin: None,
            width_warning: None,
        };
        std::fs::write(&path, serde_json::to_vec(&vec![record]).unwrap()).unwrap();

        let q = JobQueue::with_store(
            Arc::new(|_| unreachable!("a reloaded queue prints nothing")),
            IDEMPOTENCY_WINDOW,
            path,
        );
        let records = q.recent(10);
        assert_eq!(records[0].state, JobState::Failed);
        assert!(records[0]
            .error
            .as_deref()
            .unwrap_or_default()
            .contains("interrupted"));
    }

    #[test]
    fn capped_width_lowers_but_never_raises() {
        assert_eq!(
            capped_width(Some(576), 384),
            (
                384,
                Some("asked for 576 dots; this printer prints 384 — scaled to fit".to_string())
            )
        );
        assert_eq!(capped_width(Some(384), 576), (384, None));
        assert_eq!(capped_width(None, 576), (576, None));
    }

    #[tokio::test]
    async fn a_capped_request_records_its_note_instead_of_the_mismatch_warning() {
        let q = queue(Arc::new(Fake::default()), IDEMPOTENCY_WINDOW);
        let note = "asked for 128 dots; this printer prints 64 — scaled to fit".to_string();
        let wide = PrintRequest {
            png: png(&RgbaImage::from_pixel(128, 10, Rgba([0, 0, 0, 255]))),
            width_note: Some(note.clone()),
            ..request(None)
        };
        let done = q.submit(&target(), wide).await.unwrap();
        assert_eq!(done.record.width_warning, Some(note));
    }

    #[tokio::test]
    async fn a_repeat_answers_replayed_from_the_first_check() {
        let fake = Arc::new(Fake::default());
        let q = queue(fake.clone(), IDEMPOTENCY_WINDOW);
        let first = q.submit(&target(), request(Some("sale-3"))).await.unwrap();
        let again = q.submit(&target(), request(Some("sale-3"))).await.unwrap();
        assert_eq!((first.replayed, again.replayed), (false, true));
        assert_eq!(first.record, again.record);
        assert_eq!(fake.sends.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_twin_waiting_for_its_turn_answers_replayed() {
        // Both pass the first check while the first is still printing; the twin finds it in turn.
        let fake = Arc::new(Fake::default());
        let q = queue(fake.clone(), IDEMPOTENCY_WINDOW);
        let t = target();
        let (a, b) = tokio::join!(
            q.submit(&t, request(Some("sale-4"))),
            q.submit(&t, request(Some("sale-4")))
        );
        let (a, b) = (a.unwrap(), b.unwrap());
        assert_eq!((a.replayed, b.replayed), (false, true));
        assert_eq!(a.record.id, b.record.id);
        assert_eq!(fake.sends.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_retry_after_a_failure_is_not_replayed() {
        let fake = Arc::new(Fake {
            fail: Some("offline".into()),
            ..Fake::default()
        });
        let q = queue(fake, IDEMPOTENCY_WINDOW);
        let first = q.submit(&target(), request(Some("sale-5"))).await.unwrap();
        let retry = q.submit(&target(), request(Some("sale-5"))).await.unwrap();
        assert_eq!((first.replayed, retry.replayed), (false, false));
        assert_ne!(first.record.id, retry.record.id);
    }

    #[tokio::test]
    async fn a_width_mismatch_over_ten_percent_is_recorded() {
        let q = queue(Arc::new(Fake::default()), IDEMPOTENCY_WINDOW);
        let wide = PrintRequest {
            png: png(&RgbaImage::from_pixel(128, 10, Rgba([0, 0, 0, 255]))),
            ..request(None)
        };
        let record = q.submit(&target(), wide).await.unwrap().record;
        assert!(record.width_warning.is_some(), "{record:?}");

        let near = PrintRequest {
            png: png(&RgbaImage::from_pixel(60, 10, Rgba([0, 0, 0, 255]))),
            ..request(None)
        };
        let record = q.submit(&target(), near).await.unwrap().record;
        assert_eq!(record.width_warning, None);
    }

    #[tokio::test]
    async fn a_persist_failure_does_not_fail_the_print() {
        // The parent is a file, so the directory cannot be created: the write fails, the print does not.
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"not a directory").unwrap();
        let q = queue_at(blocker.join("jobs.json"), Arc::new(Fake::default()));
        let record = q.submit(&target(), request(None)).await.unwrap().record;
        assert_eq!(record.state, JobState::Spooled);
    }

    #[tokio::test]
    async fn a_test_page_is_marked_test_and_a_page_print_is_marked_print() {
        let q = queue(Arc::new(Fake::default()), IDEMPOTENCY_WINDOW);
        let test = q
            .submit_bitmap(
                &target(),
                Bitmap::blank(64, 1),
                PrintOptions::default(),
                None,
                JobSource::Test,
                None,
            )
            .await;
        let page = q.submit(&target(), request(None)).await.unwrap().record;
        assert_eq!(test.source, JobSource::Test);
        assert_eq!(page.source, JobSource::Print);
    }

    #[tokio::test]
    async fn wait_for_a_busy_queue_times_out() {
        let fake = Arc::new(Fake::default());
        let printer = fake.clone();
        let q = Arc::new(JobQueue::new(Arc::new(move |_| {
            Ok(
                Box::new(SlowPrinter(printer.clone(), Duration::from_millis(150)))
                    as Box<dyn Transport>,
            )
        })));
        let t = target();
        let run = tokio::spawn({
            let q = q.clone();
            async move { q.submit(&t, request(None)).await }
        });
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(!q.wait_idle(Duration::from_millis(20)).await);
        run.await.unwrap().unwrap();
        assert!(q.wait_idle(Duration::from_secs(1)).await);
    }

    #[tokio::test]
    async fn a_concurrent_log_write_stays_readable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("jobs.json");
        let fake = Arc::new(Fake::default());
        let q = Arc::new(queue_at(path.clone(), fake.clone()));
        let mut tasks = Vec::new();
        for i in 0..24u8 {
            let q = q.clone();
            let printer = PrinterTarget {
                name: format!("XP-{i}"),
                ..target()
            };
            tasks.push(tokio::spawn(async move {
                q.submit(&printer, request(None)).await.unwrap().record
            }));
        }
        for task in tasks {
            task.await.unwrap();
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let records: Vec<JobRecord> = serde_json::from_str(&text).expect("the log is not readable");
        assert_eq!(records.len(), 24, "the log lost a job");
        let reloaded = JobQueue::with_store(Arc::new(|_| unreachable!()), IDEMPOTENCY_WINDOW, path);
        assert_eq!(reloaded.recent(100).len(), 24);
    }

    #[tokio::test]
    async fn clearing_the_history_forgets_the_idempotency_index_too() {
        let fake = Arc::new(Fake::default());
        let q = queue(fake.clone(), IDEMPOTENCY_WINDOW);
        q.submit(&target(), request(Some("sale-13"))).await.unwrap();
        q.clear();
        assert!(q.recent(10).is_empty());
        q.submit(&target(), request(Some("sale-13"))).await.unwrap();
        assert_eq!(fake.sends.lock().unwrap().len(), 2);
    }
}
