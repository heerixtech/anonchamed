// SPDX-License-Identifier: Apache-2.0

//! Capacity and deadlines for libp2p connection handler work.

use futures_timer::Delay;
use futures_util::{
    future::{poll_fn, BoxFuture},
    stream::{FuturesUnordered, StreamExt},
};
use std::{
    future::Future,
    pin::pin,
    task::{Context, Poll, Waker},
    time::Duration,
};

/// A stream operation reached its deadline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimedOut;

type Completion<Tag, Output> = (Tag, Result<Output, TimedOut>);

/// Work in flight. Tags are returned with each completed or expired operation.
pub struct StreamQueue<Tag, Output> {
    pending: FuturesUnordered<BoxFuture<'static, Completion<Tag, Output>>>,
    capacity: usize,
    timeout: Duration,
    idle_waker: Option<Waker>,
}

impl<Tag: Send + 'static, Output: Send + 'static> StreamQueue<Tag, Output> {
    pub fn new(timeout: Duration, capacity: usize) -> Self {
        Self {
            pending: FuturesUnordered::new(),
            capacity,
            timeout,
            idle_waker: None,
        }
    }

    /// Returns false when the queue is full. A rejected future is dropped.
    pub fn try_push(
        &mut self,
        tag: Tag,
        work: impl Future<Output = Output> + Send + 'static,
    ) -> bool {
        if self.len() >= self.capacity {
            return false;
        }
        let deadline = Delay::new(self.timeout);
        self.pending.push(Box::pin(async move {
            let mut deadline = pin!(deadline);
            let mut work = pin!(work);
            let result = poll_fn(|cx| {
                if deadline.as_mut().poll(cx).is_ready() {
                    Poll::Ready(Err(TimedOut))
                } else {
                    work.as_mut().poll(cx).map(Ok)
                }
            })
            .await;
            (tag, result)
        }));
        if let Some(waker) = self.idle_waker.take() {
            waker.wake();
        }
        true
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    pub fn poll(&mut self, cx: &mut Context<'_>) -> Poll<Completion<Tag, Output>> {
        match self.pending.poll_next_unpin(cx) {
            Poll::Ready(Some(completion)) => Poll::Ready(completion),
            Poll::Ready(None) => {
                self.idle_waker = Some(cx.waker().clone());
                Poll::Pending
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::{future, task::noop_waker_ref};

    #[test]
    fn capacity_is_released_after_completion() {
        let mut cx = Context::from_waker(noop_waker_ref());
        let mut queue = StreamQueue::new(Duration::from_secs(10), 1);
        assert!(queue.try_push(7, future::ready(42)));
        assert!(!queue.try_push(8, future::ready(99)));
        assert_eq!(queue.poll(&mut cx), Poll::Ready((7, Ok(42))));
        assert_eq!(queue.poll(&mut cx), Poll::Pending);
        assert!(queue.try_push(8, future::ready(99)));
        assert_eq!(queue.poll(&mut cx), Poll::Ready((8, Ok(99))));
    }

    #[test]
    fn timeout_drops_pending_work_and_returns_its_tag() {
        let mut cx = Context::from_waker(noop_waker_ref());
        let mut queue = StreamQueue::<_, ()>::new(Duration::from_millis(1), 1);
        assert!(queue.try_push(7, future::pending()));
        let stop = std::time::Instant::now() + Duration::from_secs(2);
        let result = loop {
            if let Poll::Ready(completed) = queue.poll(&mut cx) {
                break completed;
            }
            assert!(std::time::Instant::now() < stop);
            std::thread::sleep(Duration::from_millis(1));
        };
        assert_eq!(result, (7, Err(TimedOut)));
        assert_eq!(queue.len(), 0);
        assert!(queue.try_push(8, future::pending()));
    }
}
