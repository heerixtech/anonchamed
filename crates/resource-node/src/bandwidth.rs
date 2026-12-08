use libp2p::futures::io::{AsyncRead, AsyncWrite};
use std::{
    future::Future,
    io,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
    time::Duration,
};
use tokio::time::{sleep_until, Instant, Sleep};

const WINDOW: Duration = Duration::from_millis(100);

#[derive(Clone)]
pub(crate) struct Bandwidth {
    download: Arc<Mutex<Budget>>,
    upload: Arc<Mutex<Budget>>,
}

struct Budget {
    allowance: usize,
    remaining: usize,
    renew_at: Instant,
    total: u64,
}

impl Budget {
    fn new(kib_per_second: u32) -> Mutex<Self> {
        let allowance = kib_per_second as usize * 1024 / 10;
        Mutex::new(Self {
            allowance,
            remaining: allowance,
            renew_at: Instant::now() + WINDOW,
            total: 0,
        })
    }

    fn transfer(
        &mut self,
        cx: &mut Context<'_>,
        timer: &mut Option<Pin<Box<Sleep>>>,
        io: impl FnOnce(&mut Context<'_>, usize) -> Poll<io::Result<usize>>,
    ) -> Poll<io::Result<usize>> {
        let now = Instant::now();
        if now >= self.renew_at {
            self.remaining = self.allowance;
            self.renew_at = now + WINDOW;
        }
        if self.remaining == 0 {
            let sleep = timer.get_or_insert_with(|| Box::pin(sleep_until(self.renew_at)));
            sleep.as_mut().reset(self.renew_at);
            if sleep.as_mut().poll(cx).is_ready() {
                cx.waker().wake_by_ref();
            }
            return Poll::Pending;
        }
        let result = io(cx, self.remaining);
        if let Poll::Ready(Ok(bytes)) = result {
            self.remaining -= bytes;
            self.total = self.total.saturating_add(bytes as u64);
        }
        result
    }
}

impl Bandwidth {
    pub(crate) fn new(download_kib: u32, upload_kib: u32) -> Self {
        Self {
            download: Arc::new(Budget::new(download_kib)),
            upload: Arc::new(Budget::new(upload_kib)),
        }
    }

    pub(crate) fn totals(&self) -> (u64, u64) {
        (
            self.download.lock().unwrap().total,
            self.upload.lock().unwrap().total,
        )
    }
}

pub(crate) struct Stream<T> {
    inner: T,
    limits: Option<Bandwidth>,
    read_wait: Option<Pin<Box<Sleep>>>,
    write_wait: Option<Pin<Box<Sleep>>>,
}

impl<T> Stream<T> {
    pub(crate) fn new(inner: T, limits: Option<Bandwidth>) -> Self {
        Self {
            inner,
            limits,
            read_wait: None,
            write_wait: None,
        }
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for Stream<T> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut [u8],
    ) -> Poll<io::Result<usize>> {
        if buffer.is_empty() {
            return Poll::Ready(Ok(0));
        }
        let this = self.get_mut();
        if let Some(limits) = &this.limits {
            let len = buffer.len();
            return limits.download.lock().unwrap().transfer(
                cx,
                &mut this.read_wait,
                |cx, available| {
                    Pin::new(&mut this.inner).poll_read(cx, &mut buffer[..len.min(available)])
                },
            );
        }
        Pin::new(&mut this.inner).poll_read(cx, buffer)
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Stream<T> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        if buffer.is_empty() {
            return Poll::Ready(Ok(0));
        }
        let this = self.get_mut();
        if let Some(limits) = &this.limits {
            return limits.upload.lock().unwrap().transfer(
                cx,
                &mut this.write_wait,
                |cx, available| {
                    Pin::new(&mut this.inner).poll_write(cx, &buffer[..buffer.len().min(available)])
                },
            );
        }
        Pin::new(&mut this.inner).poll_write(cx, buffer)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }

    fn poll_close(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_close(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use libp2p::futures::io::{AsyncReadExt, AsyncWriteExt, Cursor};

    #[tokio::test(start_paused = true)]
    async fn streams_share_one_budget_per_direction() {
        let limits = Bandwidth::new(1, 2);
        let mut first = Stream::new(Cursor::new(vec![0; 250]), Some(limits.clone()));
        let mut second = Stream::new(Cursor::new(vec![0; 250]), Some(limits.clone()));
        let mut buffer = [0; 250];
        assert_eq!(first.read(&mut buffer).await.unwrap(), 102);
        let start = Instant::now();
        assert_eq!(second.write(&buffer).await.unwrap(), 204);
        assert_eq!(second.read(&mut buffer).await.unwrap(), 46);
        assert!(start.elapsed() >= WINDOW);
        assert_eq!(limits.totals(), (148, 204));
    }
}
