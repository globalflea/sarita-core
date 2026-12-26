// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Asynchronous fault-tolerant mutation buffer isolating application workflows from network latency and outages.
//!
//! A bounded FIFO (drop-oldest when full) drained by a dispatcher. Enqueueing starts
//! a background flush when a dispatcher is set; a failed send schedules a retry after an exponential backoff with
//! ±20 % jitter, so pending items never strand. The lock is never held while the dispatcher runs, so `enqueue` stays
//! responsive during network I/O.

use crate::algorithms::Xoshiro256StarStar;
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Outbox lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutboxState {
    /// Nothing pending.
    Idle,
    /// Draining the queue.
    Flushing,
    /// Last send failed; a retry is scheduled.
    Retrying,
    /// Items are pending but no dispatcher is set.
    Paused,
}

type DispatchFuture = Pin<Box<dyn Future<Output = Result<bool, String>> + Send>>;
type Dispatcher<Item> = Arc<dyn Fn(Item) -> DispatchFuture + Send + Sync>;

struct Inner<Item> {
    queue: VecDeque<(u64, Item)>,
    next_id: u64,
    capacity: usize,
    state: OutboxState,
    backoff: Duration,
    min_backoff: Duration,
    max_backoff: Duration,
    is_flushing: bool,
    dropped: u64,
    dispatcher: Option<Dispatcher<Item>>,
    retry_task: Option<tokio::task::JoinHandle<()>>,
    rng: Xoshiro256StarStar,
}

/// Bounded, self-retrying outbox.
pub struct ResilientOutbox<Item: Clone + Send + 'static> {
    inner: Arc<Mutex<Inner<Item>>>,
}

impl<Item: Clone + Send + 'static> Clone for ResilientOutbox<Item> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<Item: Clone + Send + 'static> ResilientOutbox<Item> {
    /// Creates an outbox holding at most `capacity` items (at least 1), with retry delays between the two bounds.
    #[must_use]
    pub fn new(capacity: usize, min_backoff: Duration, max_backoff: Duration) -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        Self {
            inner: Arc::new(Mutex::new(Inner {
                queue: VecDeque::with_capacity(capacity.clamp(1, 1024)),
                next_id: 1,
                capacity: capacity.max(1),
                state: OutboxState::Idle,
                backoff: min_backoff,
                min_backoff,
                max_backoff: max_backoff.max(min_backoff),
                is_flushing: false,
                dropped: 0,
                dispatcher: None,
                retry_task: None,
                rng: Xoshiro256StarStar::new(seed),
            })),
        }
    }

    /// Sets (or clears) the dispatcher. It returns `Ok(true)` when the item was delivered; `Ok(false)` or `Err` keeps
    /// the item and schedules a retry.
    pub fn set_dispatcher<F, Fut, E>(&self, dispatcher: Option<F>)
    where
        F: Fn(Item) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<bool, E>> + Send + 'static,
        E: std::fmt::Display,
    {
        self.inner.lock().dispatcher = dispatcher.map(|f| {
            let f = Arc::new(f);
            let d: Dispatcher<Item> = Arc::new(move |item| {
                let fut = f(item);
                Box::pin(async move { fut.await.map_err(|e| e.to_string()) }) as DispatchFuture
            });
            d
        });
    }

    /// Queues an item, evicting the oldest when full, and starts a background flush if a dispatcher is set.
    /// Always returns `true` (Swift parity); see [`Self::dropped_count`] for evictions.
    ///
    /// Async though it never awaits: it spawns the flush onto the current Tokio runtime (`tokio::spawn` panics
    /// outside one), and an `async` method can only be driven from async code, where a runtime is current.
    // Newer clippy releases know this lint; older ones must not fail on its name.
    #[allow(unknown_lints, clippy::unused_async_trait_impl)] // async on purpose: see above.
    pub async fn enqueue(&self, item: Item) -> bool {
        let start_flush = {
            let mut st = self.inner.lock();
            let id = st.next_id;
            st.next_id = st.next_id.wrapping_add(1);
            if st.queue.len() >= st.capacity {
                st.queue.pop_front();
                st.dropped += 1;
            }
            st.queue.push_back((id, item));
            st.dispatcher.is_some() && !st.is_flushing
        };
        if start_flush {
            let this = self.clone();
            tokio::spawn(async move { this.flush().await });
        }
        true
    }

    /// Items waiting to be sent.
    pub fn pending_count(&self) -> usize {
        self.inner.lock().queue.len()
    }

    /// Whether nothing is pending.
    pub fn is_empty(&self) -> bool {
        self.inner.lock().queue.is_empty()
    }

    /// Current state.
    pub fn state(&self) -> OutboxState {
        self.inner.lock().state
    }

    /// Items evicted because the outbox was full.
    pub fn dropped_count(&self) -> u64 {
        self.inner.lock().dropped
    }

    /// Delay the next scheduled retry will use.
    pub fn current_backoff(&self) -> Duration {
        self.inner.lock().backoff
    }

    /// Drops every pending item, cancels a scheduled retry and resets the backoff.
    pub async fn clear(&self) {
        let mut st = self.inner.lock();
        if let Some(task) = st.retry_task.take() {
            task.abort();
        }
        st.queue.clear();
        st.state = OutboxState::Idle;
        st.backoff = st.min_backoff;
    }

    /// Sends pending items in order until the queue is empty or a send fails. Returns `true` when drained.
    ///
    /// Without a dispatcher the outbox becomes [`OutboxState::Paused`]. A concurrent call while a flush is running
    /// returns `false` immediately.
    pub async fn flush(&self) -> bool {
        self.flush_inner(false).await
    }

    // Returns a named boxed future: the retry task re-enters this function, and an `async fn` would make the future
    // type recursive, which the compiler cannot prove `Send`.
    fn flush_inner(&self, from_retry_task: bool) -> Pin<Box<dyn Future<Output = bool> + Send + '_>> {
        Box::pin(async move { self.flush_body(from_retry_task).await })
    }

    async fn flush_body(&self, from_retry_task: bool) -> bool {
        let dispatcher = {
            let mut st = self.inner.lock();
            if st.is_flushing {
                return false;
            }
            let Some(d) = st.dispatcher.clone() else {
                st.state = if st.queue.is_empty() {
                    OutboxState::Idle
                } else {
                    OutboxState::Paused
                };
                return st.queue.is_empty();
            };
            // The retry task calls in here itself: it must drop its own handle, not abort itself mid-send.
            if let Some(task) = st.retry_task.take() {
                if !from_retry_task {
                    task.abort();
                }
            }
            st.is_flushing = true;
            st.state = OutboxState::Flushing;
            d
        };

        loop {
            let Some((id, item)) = self.inner.lock().queue.front().cloned() else {
                break;
            };
            let delivered = matches!(dispatcher(item).await, Ok(true));
            let mut st = self.inner.lock();
            if delivered {
                // Only dequeue the item we sent: `clear` or an eviction may have changed the head meanwhile.
                if st.queue.front().is_some_and(|(head, _)| *head == id) {
                    st.queue.pop_front();
                }
                st.backoff = st.min_backoff;
            } else {
                st.state = OutboxState::Retrying;
                let jitter = st.rng.next_range(0.8, 1.2);
                st.backoff = st.backoff.mul_f64(2.0 * jitter).min(st.max_backoff);
                break;
            }
        }

        let mut st = self.inner.lock();
        st.is_flushing = false;
        if st.queue.is_empty() {
            st.state = OutboxState::Idle;
            st.backoff = st.min_backoff;
            return true;
        }
        if st.state == OutboxState::Retrying {
            let delay = st.backoff;
            let weak = Arc::downgrade(&self.inner);
            st.retry_task = Some(tokio::spawn(async move {
                tokio::time::sleep(delay).await;
                if let Some(inner) = weak.upgrade() {
                    let outbox = Self { inner };
                    outbox.flush_inner(true).await;
                }
            }));
        }
        false
    }
}
