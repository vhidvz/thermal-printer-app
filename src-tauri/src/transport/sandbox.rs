//! A folder instead of a printer: each job writes its bytes (`.bin`) and a preview of what would
//! print (`.png`), so an integration can be built and checked with no hardware.

use super::{Delivery, Transport, TransportError};
use crate::raster::Bitmap;
use std::path::PathBuf;

pub struct Sandbox {
    dir: PathBuf,
}

impl Sandbox {
    pub fn new(dir: PathBuf) -> Self {
        Sandbox { dir }
    }
}

#[async_trait::async_trait]
impl Transport for Sandbox {
    async fn send(&self, bytes: &[u8], bitmap: &Bitmap) -> Result<Delivery, TransportError> {
        tokio::fs::create_dir_all(&self.dir).await.map_err(|e| {
            TransportError::failed(
                &format!("creating the sandbox folder {}", self.dir.display()),
                e,
            )
        })?;
        // A timestamp keeps the folder in print order; the random suffix keeps two jobs in one
        // millisecond apart.
        let stem = format!(
            "{}-{}",
            chrono::Local::now().format("%Y%m%dT%H%M%S%.3f"),
            &uuid::Uuid::new_v4().simple().to_string()[..6]
        );
        let bin = self.dir.join(format!("{stem}.bin"));
        tokio::fs::write(&bin, bytes)
            .await
            .map_err(|e| TransportError::failed(&format!("writing {}", bin.display()), e))?;
        let png = bin.with_extension("png");
        tokio::fs::write(&png, bitmap.to_png())
            .await
            .map_err(|e| TransportError::failed(&format!("writing {}", png.display()), e))?;
        Ok(Delivery::Sandboxed {
            path: bin.display().to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn writes_the_bytes_and_a_preview_png() {
        let dir = tempfile::tempdir().unwrap();
        let mut bitmap = Bitmap::blank(16, 2);
        bitmap.set(3, 1);
        let delivery = Sandbox::new(dir.path().join("jobs"))
            .send(b"\x1b@hello", &bitmap)
            .await
            .unwrap();
        let Delivery::Sandboxed { path } = delivery else {
            panic!("not sandboxed: {delivery:?}")
        };
        let bin = PathBuf::from(&path);
        assert_eq!(std::fs::read(&bin).unwrap(), b"\x1b@hello");
        let preview = image::open(bin.with_extension("png")).unwrap();
        assert_eq!((preview.width(), preview.height()), (16, 2));
    }

    #[tokio::test]
    async fn two_jobs_never_overwrite_each_other() {
        let dir = tempfile::tempdir().unwrap();
        let sandbox = Sandbox::new(dir.path().to_path_buf());
        let bitmap = Bitmap::blank(8, 1);
        let a = sandbox.send(b"a", &bitmap).await.unwrap();
        let b = sandbox.send(b"b", &bitmap).await.unwrap();
        assert_ne!(a, b);
    }
}
