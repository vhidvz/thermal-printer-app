//! A network printer's raw port (`host:port`, usually 9100): connect, write every byte, close.

use super::{Delivery, Transport, TransportError};
use crate::raster::Bitmap;
use std::time::Duration;

/// How long a connect or the whole write may take before the job is reported failed.
pub const TIMEOUT: Duration = Duration::from_secs(10);

pub struct Network {
    address: String,
}

impl Network {
    pub fn new(address: String) -> Self {
        Network { address }
    }
}

#[async_trait::async_trait]
impl Transport for Network {
    async fn send(&self, bytes: &[u8], _bitmap: &Bitmap) -> Result<Delivery, TransportError> {
        use tokio::io::AsyncWriteExt;
        let address = self.address.trim();
        if address
            .rsplit_once(':')
            .is_none_or(|(host, port)| host.is_empty() || port.parse::<u16>().is_err())
        {
            return Err(TransportError::Failed(format!(
                "the network printer \"{address}\" needs a host:port address, for example 192.168.1.50:9100"
            )));
        }
        let write = async {
            let mut socket = tokio::net::TcpStream::connect(address).await?;
            socket.write_all(bytes).await?;
            socket.shutdown().await
        };
        match tokio::time::timeout(TIMEOUT, write).await {
            Ok(Ok(())) => Ok(Delivery::Sent),
            Ok(Err(e)) => Err(TransportError::failed(
                &format!("sending to the network printer {address}"),
                e,
            )),
            Err(_) => Err(TransportError::Failed(format!(
                "the network printer {address} did not take the job within {} seconds",
                TIMEOUT.as_secs()
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;

    #[tokio::test]
    async fn sends_every_byte_to_the_listener() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let reader = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut got = Vec::new();
            socket.read_to_end(&mut got).await.unwrap();
            got
        });
        let payload: Vec<u8> = (0..200_000u32).map(|i| i as u8).collect();
        let delivery = Network::new(address)
            .send(&payload, &Bitmap::blank(8, 1))
            .await
            .unwrap();
        assert_eq!(delivery, Delivery::Sent);
        assert_eq!(reader.await.unwrap(), payload);
    }

    #[tokio::test]
    async fn a_refused_connection_names_the_address() {
        // Bind then drop: the port is free and nothing listens on it.
        let address = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .unwrap()
            .local_addr()
            .unwrap()
            .to_string();
        let err = Network::new(address.clone())
            .send(b"x", &Bitmap::blank(8, 1))
            .await
            .unwrap_err();
        assert!(err.to_string().contains(&address), "{err}");
    }

    #[tokio::test]
    async fn an_address_without_a_port_is_refused_before_connecting() {
        let err = Network::new("printer.local".into())
            .send(b"x", &Bitmap::blank(8, 1))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("host:port"), "{err}");
    }
}
