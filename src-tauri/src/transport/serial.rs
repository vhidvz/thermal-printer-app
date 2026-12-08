//! A serial thermal printer: `COM3`, `/dev/ttyUSB0`, `/dev/ttyACM0` — the connection most counters
//! already have. A raster receipt is tens of kilobytes, so the flow control matters: without it a
//! printer with a small buffer drops bytes and prints a corrupt receipt.

use super::{Delivery, PrinterInfo, PrinterTarget, Transport, TransportError, TransportKind};
use crate::raster::Bitmap;
use crate::settings::DEFAULT_BAUD;
use crate::transport::FlowControl;
use std::io::{Read, Write};
use std::time::Duration;

/// The speeds the console offers; anything else is refused rather than silently coerced.
pub const BAUDS: [u32; 5] = [9600, 19200, 38400, 57600, 115200];

#[derive(Debug)]
pub struct Serial {
    pub path: String,
    pub baud: u32,
    pub flow: FlowControl,
}

impl Serial {
    /// Reads the port, speed and handshaking from a printer target; a serial printer without a
    /// speed is the 9600 8N1 most of them ship with.
    pub fn from_target(target: &PrinterTarget) -> Result<Serial, TransportError> {
        let path = target.name.trim();
        if path.is_empty() {
            return Err(TransportError::Failed(
                "a serial printer needs a port such as COM3 or /dev/ttyUSB0".to_string(),
            ));
        }
        let baud = target.baud.unwrap_or(DEFAULT_BAUD);
        if !BAUDS.contains(&baud) {
            return Err(TransportError::Failed(format!(
                "{baud} is not a serial speed this app offers: {}",
                BAUDS.map(|b| b.to_string()).join(", ")
            )));
        }
        Ok(Serial {
            path: path.to_string(),
            baud,
            flow: target.flow,
        })
    }
}

#[async_trait::async_trait]
impl Transport for Serial {
    async fn send(&self, bytes: &[u8], _bitmap: &Bitmap) -> Result<Delivery, TransportError> {
        let (path, baud, flow) = (self.path.clone(), self.baud, self.flow);
        let bytes = bytes.to_vec();
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            let mut port = serialport::new(&path, baud)
                .flow_control(flow_control(flow))
                .timeout(Duration::from_secs(15))
                .open()
                .map_err(|e| format!("{path}: {e}"))?;
            // Some printers will not accept bytes until both lines are asserted.
            let _ = port.write_data_terminal_ready(true);
            let _ = port.write_request_to_send(true);
            send_to(&mut *port, &bytes).map_err(|e| format!("{path}: {e}"))
        })
        .await
        .map_err(|e| TransportError::Failed(format!("the serial task stopped: {e}")))?
        .map_err(TransportError::Failed)?;
        Ok(Delivery::Sent)
    }

    async fn status(&self) -> Result<crate::status::PrinterStatus, TransportError> {
        use crate::status::{self, PrinterStatus};
        let (path, baud, flow) = (self.path.clone(), self.baud, self.flow);
        tokio::task::spawn_blocking(move || -> Result<PrinterStatus, String> {
            let mut port = serialport::new(&path, baud)
                .flow_control(flow_control(flow))
                .timeout(status::STATUS_TIMEOUT)
                .open()
                .map_err(|e| format!("{path}: {e}"))?;
            let _ = port.write_data_terminal_ready(true);
            let _ = port.write_request_to_send(true);
            let mut byte = [0u8; 1];
            port.write_all(&status::query(2))
                .map_err(|e| format!("{path}: {e}"))?;
            port.flush().map_err(|e| format!("{path}: {e}"))?;
            port.read_exact(&mut byte)
                .map_err(|e| format!("{path}: {e}"))?;
            let cause = status::from_offline_cause(byte[0]);
            if !matches!(cause, PrinterStatus::Unknown | PrinterStatus::Ready) {
                return Ok(cause);
            }
            port.write_all(&status::query(4))
                .map_err(|e| format!("{path}: {e}"))?;
            port.flush().map_err(|e| format!("{path}: {e}"))?;
            port.read_exact(&mut byte)
                .map_err(|e| format!("{path}: {e}"))?;
            Ok(status::from_paper_sensor(byte[0]))
        })
        .await
        .map_err(|e| TransportError::Failed(format!("the serial task stopped: {e}")))?
        .map_err(TransportError::Failed)
    }
}

pub fn flow_control(flow: FlowControl) -> serialport::FlowControl {
    match flow {
        FlowControl::None => serialport::FlowControl::None,
        FlowControl::XonXoff => serialport::FlowControl::Software,
        FlowControl::RtsCts => serialport::FlowControl::Hardware,
    }
}

/// Writes a whole job and flushes it; the caller has set the port's timeouts.
pub fn send_to<W: Write + ?Sized>(writer: &mut W, bytes: &[u8]) -> std::io::Result<()> {
    writer.write_all(bytes)?;
    writer.flush()
}

/// Every serial port this machine shows, Windows COM ports included.
pub fn discover() -> Vec<PrinterInfo> {
    serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .map(|port| PrinterInfo {
            kind: TransportKind::Serial,
            name: port.port_name,
            is_default: false,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::FlowControl;

    fn target(baud: Option<u32>) -> PrinterTarget {
        PrinterTarget {
            kind: TransportKind::Serial,
            name: "/dev/ttyUSB0".into(),
            width_dots: 576,
            baud,
            flow: FlowControl::XonXoff,
        }
    }

    #[test]
    fn an_unknown_baud_is_refused() {
        let error = Serial::from_target(&target(Some(1234))).unwrap_err();
        let message = error.to_string();
        assert!(message.contains("1234"), "{message}");
        assert!(message.contains("9600"), "{message}");
    }

    #[test]
    fn serial_defaults_are_9600_and_xon_xoff() {
        let serial = Serial::from_target(&target(None)).unwrap();
        assert_eq!((serial.baud, serial.flow), (9600, FlowControl::XonXoff));
    }

    #[test]
    fn an_empty_device_is_refused() {
        let mut empty = target(None);
        empty.name = "  ".into();
        assert!(Serial::from_target(&empty).is_err());
    }

    #[test]
    fn bytes_reach_the_writer_in_order() {
        let mut out = Vec::new();
        send_to(&mut out, b"abc").unwrap();
        assert_eq!(out, b"abc");
    }

    #[test]
    fn the_serial_flow_setting_maps_to_the_port_api() {
        assert!(matches!(
            flow_control(FlowControl::None),
            serialport::FlowControl::None
        ));
        assert!(matches!(
            flow_control(FlowControl::XonXoff),
            serialport::FlowControl::Software
        ));
        assert!(matches!(
            flow_control(FlowControl::RtsCts),
            serialport::FlowControl::Hardware
        ));
    }

    #[test]
    fn discovery_returns_without_a_printer() {
        let _found = discover();
    }

    #[test]
    fn a_serial_printer_opens_through_the_transport() {
        match crate::transport::open(&target(None), std::path::Path::new("/tmp")) {
            Ok(_) => {}
            Err(e) => panic!("{e}"),
        }
    }
}
