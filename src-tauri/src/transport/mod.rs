//! Where a job's bytes go.
//!
//! Every transport takes a whole job and answers how far it got, honestly: the Windows spooler and
//! CUPS can only say they *accepted* it (`Spooled`) — whether paper came out is the spooler's to
//! know, not ours — while a device file or a socket took every byte (`Sent`).

mod cups;
mod device;
mod network;
mod sandbox;
mod serial;
#[cfg(windows)]
mod windows;

use crate::raster::Bitmap;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub use cups::Cups;
pub use device::Device;
pub use network::Network;
pub use sandbox::Sandbox;
pub use serial::{Serial, BAUDS};

/// How far a job got.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "state", rename_all = "UPPERCASE")]
pub enum Delivery {
    /// A print spooler accepted the whole job.
    Spooled,
    /// A device or a socket took every byte.
    Sent,
    /// Written to the sandbox folder instead of a printer.
    Sandboxed { path: String },
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TransportError {
    #[error("{0}")]
    Failed(String),
}

impl TransportError {
    pub fn failed(context: &str, error: impl std::fmt::Display) -> Self {
        TransportError::Failed(format!("{context}: {error}"))
    }
}

/// Which kind of connection a printer is reached through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum TransportKind {
    /// A printer installed in Windows (USB or otherwise), sent RAW through the spooler.
    WindowsSpooler,
    /// A CUPS queue on Linux or macOS, sent with `lp -o raw`.
    CupsRaw,
    /// A device file such as `/dev/usb/lp0`.
    Device,
    /// A serial port such as `COM3` or `/dev/ttyUSB0`.
    Serial,
    /// A network printer's raw port, usually 9100.
    Network,
    /// A folder: the bytes and a preview image, no printer.
    Sandbox,
}

/// How a serial connection paces its bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum FlowControl {
    /// No handshaking: a printer without a large buffer can lose bytes on a long receipt.
    None,
    /// Software flow control (`XON`/`XOFF`), what most ESC/POS serial printers understand.
    #[default]
    XonXoff,
    /// Hardware flow control (`RTS`/`CTS`).
    RtsCts,
}

/// The printer a job goes to. `name` is the Windows printer or CUPS queue name, the device path,
/// `host:port`, or the sandbox folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PrinterTarget {
    pub kind: TransportKind,
    pub name: String,
    /// The printable width in dots: 384 for 58 mm paper, 576 for 80 mm.
    pub width_dots: u32,
    /// A serial connection's speed; 9600 when unset.
    #[serde(default)]
    pub baud: Option<u32>,
    /// A serial connection's handshaking.
    #[serde(default)]
    pub flow: FlowControl,
}

/// A printer found on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PrinterInfo {
    pub kind: TransportKind,
    pub name: String,
    /// The operating system's default printer.
    pub is_default: bool,
}

#[async_trait::async_trait]
pub trait Transport: Send + Sync {
    /// Sends a whole job. `bitmap` is what the bytes draw, for transports that keep a preview.
    async fn send(&self, bytes: &[u8], bitmap: &Bitmap) -> Result<Delivery, TransportError>;

    /// Asks the printer how it is; a connection that cannot answer says `UNKNOWN`.
    async fn status(&self) -> Result<crate::status::PrinterStatus, TransportError> {
        Ok(crate::status::PrinterStatus::Unknown)
    }
}

/// The transport for `target`. `sandbox_dir` is used only when the target is the sandbox and names
/// no folder of its own.
pub fn open(
    target: &PrinterTarget,
    sandbox_dir: &Path,
) -> Result<Box<dyn Transport>, TransportError> {
    match target.kind {
        TransportKind::Sandbox => {
            let dir = if target.name.trim().is_empty() {
                sandbox_dir.to_path_buf()
            } else {
                PathBuf::from(&target.name)
            };
            Ok(Box::new(Sandbox::new(dir)))
        }
        TransportKind::Network => Ok(Box::new(Network::new(target.name.clone()))),
        TransportKind::Device => Ok(Box::new(Device::new(PathBuf::from(&target.name)))),
        TransportKind::Serial => Ok(Box::new(Serial::from_target(target)?)),
        TransportKind::CupsRaw => Ok(Box::new(Cups::new(target.name.clone()))),
        #[cfg(windows)]
        TransportKind::WindowsSpooler => Ok(Box::new(windows::Spooler::new(target.name.clone()))),
        #[cfg(not(windows))]
        TransportKind::WindowsSpooler => Err(TransportError::Failed(
            "the Windows spooler exists only on Windows".to_string(),
        )),
    }
}

/// The printers this machine offers: Windows' installed printers, CUPS queues and USB printer device
/// files, as the platform has them. The sandbox is always available and is not listed.
pub async fn discover() -> Vec<PrinterInfo> {
    let mut found = Vec::new();
    #[cfg(windows)]
    found.extend(windows::discover());
    #[cfg(not(windows))]
    {
        found.extend(cups::discover().await);
        found.extend(device::discover());
    }
    found.extend(serial::discover());
    found
}
