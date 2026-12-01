use std::convert::Infallible;
use std::io;
use std::path::Path;
use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

fn unavailable<T>() -> io::Result<T> {
    Err(io::ErrorKind::Unsupported.into())
}

pub struct UnixStream(Infallible);

impl UnixStream {
    pub async fn connect(_path: impl AsRef<Path>) -> io::Result<Self> {
        unavailable()
    }
}

impl AsyncRead for UnixStream {
    fn poll_read(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        _: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.0 {}
    }
}

impl AsyncWrite for UnixStream {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, _: &[u8]) -> Poll<io::Result<usize>> {
        match self.0 {}
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.0 {}
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.0 {}
    }
}

pub struct UnixListener(Infallible);

impl UnixListener {
    pub fn bind(_path: impl AsRef<Path>) -> io::Result<Self> {
        unavailable()
    }

    pub async fn accept(&self) -> io::Result<(UnixStream, ())> {
        match self.0 {}
    }
}
