//! A printer device file, such as `/dev/usb/lp0` on Linux: open for writing, write every byte.

use super::{Delivery, Transport, TransportError};
#[cfg(not(windows))]
use super::{PrinterInfo, TransportKind};
use crate::raster::Bitmap;
use std::path::PathBuf;

pub struct Device {
    path: PathBuf,
}

impl Device {
    pub fn new(path: PathBuf) -> Self {
        Device { path }
    }
}

#[async_trait::async_trait]
impl Transport for Device {
    async fn send(&self, bytes: &[u8], _bitmap: &Bitmap) -> Result<Delivery, TransportError> {
        use tokio::io::AsyncWriteExt;
        let fail = |e: std::io::Error| {
            TransportError::failed(&format!("writing to the device {}", self.path.display()), e)
        };
        // Write-only and never created: a printer device that is absent must fail, not become a file.
        let mut file = tokio::fs::OpenOptions::new()
            .write(true)
            .open(&self.path)
            .await
            .map_err(fail)?;
        file.write_all(bytes).await.map_err(fail)?;
        file.flush().await.map_err(fail)?;
        Ok(Delivery::Sent)
    }
}

/// USB printer-class device files (`/dev/usb/lp*`), where the OS exposes them.
#[cfg(not(windows))]
pub fn discover() -> Vec<PrinterInfo> {
    let Ok(entries) = std::fs::read_dir("/dev/usb") else {
        return Vec::new();
    };
    let mut found: Vec<PrinterInfo> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("lp"))
        .map(|e| PrinterInfo {
            kind: TransportKind::Device,
            name: e.path().display().to_string(),
            is_default: false,
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn writes_every_byte_to_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lp0");
        std::fs::write(&path, b"").unwrap();
        let delivery = Device::new(path.clone())
            .send(b"\x1b@ok", &Bitmap::blank(8, 1))
            .await
            .unwrap();
        assert_eq!(delivery, Delivery::Sent);
        assert_eq!(std::fs::read(path).unwrap(), b"\x1b@ok");
    }

    #[tokio::test]
    async fn a_missing_device_names_its_path() {
        let err = Device::new(PathBuf::from("/nonexistent/lp9"))
            .send(b"x", &Bitmap::blank(8, 1))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("/nonexistent/lp9"), "{err}");
    }
}
