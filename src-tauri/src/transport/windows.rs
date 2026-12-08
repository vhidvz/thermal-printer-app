//! A printer installed in Windows, sent RAW through the print spooler — how most shops' USB
//! thermal printers are reached.
//!
//! The calls follow the Win32 "Sending data directly to a printer" sequence: `OpenPrinterW`,
//! `StartDocPrinterW` with the `RAW` datatype (so the driver passes the ESC/POS bytes through
//! untouched), `StartPagePrinter`, `WritePrinter` until every byte is taken, then the matching
//! `End*` calls and `ClosePrinter` on every path. The spooler accepting the job is all Windows can
//! tell us, so a success is `Delivery::Spooled`.

use super::{Delivery, PrinterInfo, Transport, TransportError, TransportKind};
use crate::raster::Bitmap;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{GetLastError, HANDLE};
use windows_sys::Win32::Graphics::Printing::{
    ClosePrinter, EndDocPrinter, EndPagePrinter, EnumPrintersW, GetDefaultPrinterW, OpenPrinterW,
    StartDocPrinterW, StartPagePrinter, WritePrinter, DOC_INFO_1W, PRINTER_ENUM_CONNECTIONS,
    PRINTER_ENUM_LOCAL, PRINTER_INFO_4W,
};

pub struct Spooler {
    printer: String,
}

impl Spooler {
    pub fn new(printer: String) -> Self {
        Spooler { printer }
    }
}

#[async_trait::async_trait]
impl Transport for Spooler {
    async fn send(&self, bytes: &[u8], _bitmap: &Bitmap) -> Result<Delivery, TransportError> {
        let printer = self.printer.clone();
        let bytes = bytes.to_vec();
        // The spooler calls block; keep them off the async runtime's threads.
        tokio::task::spawn_blocking(move || send_raw(&printer, &bytes))
            .await
            .map_err(|e| TransportError::failed("the print task stopped", e))?
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn last_error(context: &str, printer: &str) -> TransportError {
    // SAFETY: GetLastError only reads the calling thread's last-error value.
    let code = unsafe { GetLastError() };
    TransportError::Failed(format!(
        "{context} for printer \"{printer}\" failed (Windows error {code})"
    ))
}

/// Closes the printer handle on every path out of [`send_raw`].
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful OpenPrinterW and is closed exactly once.
        unsafe { ClosePrinter(self.0) };
    }
}

fn send_raw(printer: &str, bytes: &[u8]) -> Result<Delivery, TransportError> {
    let name = wide(printer);
    let mut raw: HANDLE = null_mut();
    // SAFETY: `name` is NUL-terminated and outlives the call; `raw` receives the handle.
    if unsafe { OpenPrinterW(name.as_ptr(), &mut raw, null()) } == 0 {
        return Err(last_error("Opening the printer", printer));
    }
    let handle = Handle(raw);

    let mut doc_name = wide("Thermal Printer receipt");
    let mut datatype = wide("RAW");
    let info = DOC_INFO_1W {
        pDocName: doc_name.as_mut_ptr(),
        pOutputFile: null_mut(),
        pDatatype: datatype.as_mut_ptr(),
    };
    // SAFETY: `info` and the strings it points at outlive the call.
    if unsafe { StartDocPrinterW(handle.0, 1, &info) } == 0 {
        return Err(last_error("Starting the print job", printer));
    }
    // SAFETY: the document was started on this handle just above.
    if unsafe { StartPagePrinter(handle.0) } == 0 {
        let err = last_error("Starting the page", printer);
        unsafe { EndDocPrinter(handle.0) };
        return Err(err);
    }

    let mut offset = 0usize;
    let mut result = Ok(Delivery::Spooled);
    while offset < bytes.len() {
        let chunk = &bytes[offset..];
        let len = u32::try_from(chunk.len()).unwrap_or(u32::MAX);
        let mut written = 0u32;
        // SAFETY: `chunk` is valid for `len` bytes; `written` receives the count taken.
        let ok = unsafe { WritePrinter(handle.0, chunk.as_ptr().cast(), len, &mut written) };
        if ok == 0 || written == 0 {
            result = Err(last_error("Writing to the printer", printer));
            break;
        }
        offset += written as usize;
    }

    // SAFETY: page and document were started on this handle; each is ended once.
    unsafe {
        EndPagePrinter(handle.0);
        if EndDocPrinter(handle.0) == 0 && result.is_ok() {
            result = Err(last_error("Ending the print job", printer));
        }
    }
    result
}

/// The printers installed on this machine and its connections, with the default marked.
pub fn discover() -> Vec<PrinterInfo> {
    let default = default_printer();
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let (mut needed, mut returned) = (0u32, 0u32);
    // SAFETY: a first call with an empty buffer asks only for the size needed.
    unsafe { EnumPrintersW(flags, null(), 4, null_mut(), 0, &mut needed, &mut returned) };
    if needed == 0 {
        return Vec::new();
    }
    // A u64 buffer keeps PRINTER_INFO_4W's pointers aligned.
    let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
    // SAFETY: the buffer holds `needed` bytes, as the first call asked.
    let ok = unsafe {
        EnumPrintersW(
            flags,
            null(),
            4,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
            &mut returned,
        )
    };
    if ok == 0 {
        return Vec::new();
    }
    // SAFETY: on success the buffer starts with `returned` PRINTER_INFO_4W records.
    let infos = unsafe {
        std::slice::from_raw_parts(buffer.as_ptr().cast::<PRINTER_INFO_4W>(), returned as usize)
    };
    infos
        .iter()
        .filter_map(|info| unsafe { from_wide(info.pPrinterName) })
        .map(|name| PrinterInfo {
            is_default: default.as_deref() == Some(name.as_str()),
            kind: TransportKind::WindowsSpooler,
            name,
        })
        .collect()
}

fn default_printer() -> Option<String> {
    let mut len = 0u32;
    // SAFETY: a first call with no buffer asks only for the length needed.
    unsafe { GetDefaultPrinterW(null_mut(), &mut len) };
    if len == 0 {
        return None;
    }
    let mut buffer = vec![0u16; len as usize];
    // SAFETY: the buffer holds `len` UTF-16 units, as asked.
    if unsafe { GetDefaultPrinterW(buffer.as_mut_ptr(), &mut len) } == 0 {
        return None;
    }
    unsafe { from_wide(buffer.as_mut_ptr()) }
}

/// Reads a NUL-terminated UTF-16 string.
///
/// # Safety
/// `ptr` is null or points at a NUL-terminated UTF-16 string.
unsafe fn from_wide(ptr: *mut u16) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let mut len = 0;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    Some(String::from_utf16_lossy(std::slice::from_raw_parts(
        ptr, len,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_strings_end_with_nul() {
        assert_eq!(wide("RAW"), vec![82, 65, 87, 0]);
    }

    #[test]
    fn discovery_answers_without_crashing() {
        // A CI runner may have no printer at all; listing must still answer.
        let _ = discover();
    }

    #[tokio::test]
    async fn an_unknown_printer_is_refused_with_its_name() {
        let err = Spooler::new("No Such Printer 7f3k".into())
            .send(b"x", &Bitmap::blank(8, 1))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("No Such Printer 7f3k"), "{err}");
    }
}
