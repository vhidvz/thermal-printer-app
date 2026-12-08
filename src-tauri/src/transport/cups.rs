//! A CUPS queue on Linux or macOS: `lp -d <queue> -o raw` with the job on standard input, so CUPS
//! passes the bytes through untouched.

use super::{Delivery, Transport, TransportError};
#[cfg(not(windows))]
use super::{PrinterInfo, TransportKind};
use crate::raster::Bitmap;
use std::path::PathBuf;

pub struct Cups {
    queue: String,
    program: PathBuf,
}

impl Cups {
    pub fn new(queue: String) -> Self {
        Cups {
            queue,
            program: PathBuf::from("lp"),
        }
    }

    /// Uses `program` in place of `lp` — tests stand a script in for CUPS.
    pub fn with_program(queue: String, program: PathBuf) -> Self {
        Cups { queue, program }
    }
}

#[async_trait::async_trait]
impl Transport for Cups {
    async fn send(&self, bytes: &[u8], _bitmap: &Bitmap) -> Result<Delivery, TransportError> {
        use std::process::Stdio;
        use tokio::io::AsyncWriteExt;
        let queue = &self.queue;
        let mut child = tokio::process::Command::new(&self.program)
            .args(["-d", queue, "-o", "raw"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                TransportError::failed(&format!("starting lp for the CUPS queue \"{queue}\""), e)
            })?;
        let mut stdin = child.stdin.take().expect("stdin was piped");
        stdin.write_all(bytes).await.map_err(|e| {
            TransportError::failed(&format!("handing the job to the CUPS queue \"{queue}\""), e)
        })?;
        drop(stdin);
        let out = child.wait_with_output().await.map_err(|e| {
            TransportError::failed(&format!("waiting for lp on the CUPS queue \"{queue}\""), e)
        })?;
        if out.status.success() {
            Ok(Delivery::Spooled)
        } else {
            Err(TransportError::Failed(format!(
                "lp refused the job for the CUPS queue \"{queue}\" ({}): {}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            )))
        }
    }
}

/// CUPS queues from `lpstat -e`, the default from `lpstat -d`; nothing when CUPS is absent.
#[cfg(not(windows))]
pub async fn discover() -> Vec<PrinterInfo> {
    let run = |args: &'static [&'static str]| async move {
        tokio::process::Command::new("lpstat")
            .args(args)
            .output()
            .await
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    };
    let default = run(&["-d"]).await;
    let default = default
        .rsplit(':')
        .next()
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    run(&["-e"])
        .await
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|name| PrinterInfo {
            kind: TransportKind::CupsRaw,
            name: name.to_string(),
            is_default: name == default,
        })
        .collect()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A stand-in for `lp`: records its arguments and standard input, answers like CUPS.
    fn fake_lp(dir: &std::path::Path, exit: i32) -> PathBuf {
        let script = dir.join("lp");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\necho \"$@\" > \"{d}/args\"\ncat > \"{d}/stdin\"\necho 'request id is shop-7 (1 file(s))'\nexit {exit}\n",
                d = dir.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    #[tokio::test]
    async fn sends_the_job_raw_to_the_queue_on_stdin() {
        let dir = tempfile::tempdir().unwrap();
        let cups = Cups::with_program("shop".into(), fake_lp(dir.path(), 0));
        let delivery = cups.send(b"\x1b@raw", &Bitmap::blank(8, 1)).await.unwrap();
        assert_eq!(delivery, Delivery::Spooled);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("args"))
                .unwrap()
                .trim(),
            "-d shop -o raw"
        );
        assert_eq!(
            std::fs::read(dir.path().join("stdin")).unwrap(),
            b"\x1b@raw"
        );
    }

    #[tokio::test]
    async fn a_failing_lp_reports_its_exit() {
        let dir = tempfile::tempdir().unwrap();
        let cups = Cups::with_program("shop".into(), fake_lp(dir.path(), 3));
        let err = cups.send(b"x", &Bitmap::blank(8, 1)).await.unwrap_err();
        assert!(err.to_string().contains("shop"), "{err}");
    }
}
