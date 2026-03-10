// WCLANG Standard Library - Network Module
// Basic TCP/UDP primitives using Tokio.

use tokio::net::{TcpListener, TcpStream};
use std::io;

pub struct TcpSocket {
    inner: Option<TcpStream>,
}

impl TcpSocket {
    pub async fn connect(addr: &str) -> io::Result<Self> {
        let stream = TcpStream::connect(addr).await?;
        Ok(Self { inner: Some(stream) })
    }
}

pub struct ServerSocket {
    listener: TcpListener,
}

impl ServerSocket {
    pub async fn bind(addr: &str) -> io::Result<Self> {
        let listener = TcpListener::bind(addr).await?;
        Ok(Self { listener })
    }

    pub async fn accept(&self) -> io::Result<TcpSocket> {
        let (stream, _) = self.listener.accept().await?;
        Ok(TcpSocket { inner: Some(stream) })
    }
}
