// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Keeps one client connection alive: connect with timeout, health-probe it on a heartbeat, and reconnect with
//! jittered exponential backoff.

use crate::algorithms::Xoshiro256StarStar;
use parking_lot::Mutex;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Supervisor lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupervisorState {
    /// Not started yet.
    Disconnected,
    /// A connection attempt is in progress.
    Connecting,
    /// Connected and passing health probes.
    Connected,
    /// Waiting out the backoff before the next attempt.
    Reconnecting,
    /// Stopped.
    Closed,
}

/// Timing settings (Swift defaults: 0.5 s → 30 s backoff, 10 s heartbeat, 5 s timeout).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SupervisorConfig {
    /// First reconnect delay.
    pub reconnect_min_backoff: Duration,
    /// Largest reconnect delay.
    pub reconnect_max_backoff: Duration,
    /// Interval between health probes while connected.
    pub heartbeat_interval: Duration,
    /// Timeout for a connect attempt or a probe (zero disables it).
    pub heartbeat_timeout: Duration,
}

impl Default for SupervisorConfig {
    fn default() -> Self {
        Self {
            reconnect_min_backoff: Duration::from_millis(500),
            reconnect_max_backoff: Duration::from_secs(30),
            heartbeat_interval: Duration::from_secs(10),
            heartbeat_timeout: Duration::from_secs(5),
        }
    }
}

/// Boxed future returned by supervisor callbacks.
pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;
type ConnectFactory<C> = Arc<dyn Fn() -> BoxFuture<Result<C, String>> + Send + Sync>;
type HealthProbe<C> = Arc<dyn Fn(C) -> BoxFuture<Result<bool, String>> + Send + Sync>;
type ConnectedHook<C> = Arc<dyn Fn(C) -> BoxFuture<()> + Send + Sync>;
type DisconnectedHook = Arc<dyn Fn() -> BoxFuture<()> + Send + Sync>;

struct Inner<C> {
    state: SupervisorState,
    active_client: Option<C>,
    total_reconnects: u64,
    connect: Option<ConnectFactory<C>>,
    probe: Option<HealthProbe<C>>,
    on_connected: Vec<ConnectedHook<C>>,
    on_disconnected: Vec<DisconnectedHook>,
    task: Option<tokio::task::JoinHandle<()>>,
}

/// Supervises one client connection of type `C` (cloned into probes and hooks).
pub struct ConnectionSupervisor<C: Clone + Send + Sync + 'static> {
    config: SupervisorConfig,
    running: Arc<AtomicBool>,
    inner: Arc<Mutex<Inner<C>>>,
}

impl<C: Clone + Send + Sync + 'static> ConnectionSupervisor<C> {
    /// Creates a stopped supervisor.
    #[must_use]
    pub fn new(config: SupervisorConfig) -> Self {
        Self {
            config,
            running: Arc::new(AtomicBool::new(false)),
            inner: Arc::new(Mutex::new(Inner {
                state: SupervisorState::Disconnected,
                active_client: None,
                total_reconnects: 0,
                connect: None,
                probe: None,
                on_connected: Vec::new(),
                on_disconnected: Vec::new(),
                task: None,
            })),
        }
    }

    /// Timing settings.
    #[must_use]
    pub fn config(&self) -> SupervisorConfig {
        self.config
    }

    /// Sets how a client is created.
    pub fn set_connect_factory<F, Fut>(&self, factory: F)
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<C, String>> + Send + 'static,
    {
        self.inner.lock().connect = Some(Arc::new(move || Box::pin(factory())));
    }

    /// Sets the health probe run after connecting and on every heartbeat; `Ok(false)` or `Err` triggers a reconnect.
    pub fn set_health_probe<F, Fut>(&self, probe: F)
    where
        F: Fn(C) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<bool, String>> + Send + 'static,
    {
        self.inner.lock().probe = Some(Arc::new(move |c| Box::pin(probe(c))));
    }

    /// Adds a hook run after each successful connection (e.g. reconcile state, flush an outbox).
    pub fn add_on_connected<F, Fut>(&self, hook: F)
    where
        F: Fn(C) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.inner
            .lock()
            .on_connected
            .push(Arc::new(move |c| Box::pin(hook(c))));
    }

    /// Adds a hook run after a connection is lost and on [`Self::stop`].
    pub fn add_on_disconnected<F, Fut>(&self, hook: F)
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.inner
            .lock()
            .on_disconnected
            .push(Arc::new(move || Box::pin(hook())));
    }

    /// Current state.
    #[must_use]
    pub fn state(&self) -> SupervisorState {
        self.inner.lock().state
    }

    /// The connected client, if any.
    #[must_use]
    pub fn active_client(&self) -> Option<C> {
        self.inner.lock().active_client.clone()
    }

    /// Reconnect attempts made after a connection failed or was lost.
    #[must_use]
    pub fn total_reconnects(&self) -> u64 {
        self.inner.lock().total_reconnects
    }

    /// Starts the supervision loop (no-op if already running). Must be called inside a Tokio runtime.
    pub fn start(&self) {
        if self.running.swap(true, Ordering::AcqRel) {
            return;
        }
        let task = tokio::spawn(run_loop(
            self.config,
            Arc::clone(&self.running),
            Arc::clone(&self.inner),
        ));
        self.inner.lock().task = Some(task);
    }

    /// Stops supervision, drops the client and runs the disconnect hooks.
    pub async fn stop(&self) {
        self.running.store(false, Ordering::Release);
        let hooks = {
            let mut st = self.inner.lock();
            if let Some(task) = st.task.take() {
                task.abort();
            }
            st.active_client = None;
            st.state = SupervisorState::Closed;
            st.on_disconnected.clone()
        };
        for hook in hooks {
            hook().await;
        }
    }
}

async fn with_timeout<T>(limit: Duration, fut: BoxFuture<Result<T, String>>) -> Result<T, String> {
    if limit.is_zero() {
        return fut.await;
    }
    tokio::time::timeout(limit, fut)
        .await
        .unwrap_or_else(|_| Err("timed out".to_string()))
}

fn set_state<C>(inner: &Mutex<Inner<C>>, state: SupervisorState) {
    inner.lock().state = state;
}

async fn run_loop<C: Clone + Send + Sync + 'static>(
    config: SupervisorConfig,
    running: Arc<AtomicBool>,
    inner: Arc<Mutex<Inner<C>>>,
) {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let mut rng = Xoshiro256StarStar::new(seed);
    let mut backoff = config.reconnect_min_backoff;
    let is_running = || running.load(Ordering::Acquire);

    while is_running() {
        set_state(&inner, SupervisorState::Connecting);
        let (connect, probe) = {
            let st = inner.lock();
            (st.connect.clone(), st.probe.clone())
        };
        let Some(connect) = connect else {
            set_state(&inner, SupervisorState::Disconnected);
            break;
        };

        if let Ok(client) = with_timeout(config.heartbeat_timeout, connect()).await {
            if !is_running() {
                break;
            }
            inner.lock().active_client = Some(client.clone());
            let healthy = match &probe {
                Some(p) => matches!(
                    with_timeout(config.heartbeat_timeout, p(client.clone())).await,
                    Ok(true)
                ),
                None => true,
            };
            if healthy && is_running() {
                set_state(&inner, SupervisorState::Connected);
                backoff = config.reconnect_min_backoff;
                let hooks = inner.lock().on_connected.clone();
                for hook in hooks {
                    if !is_running() {
                        break;
                    }
                    hook(client.clone()).await;
                }
                while is_running() {
                    tokio::time::sleep(config.heartbeat_interval).await;
                    if !is_running() {
                        break;
                    }
                    if let Some(p) = &probe {
                        if !matches!(
                            with_timeout(config.heartbeat_timeout, p(client.clone())).await,
                            Ok(true)
                        ) {
                            break;
                        }
                    }
                }
            }
        }

        inner.lock().active_client = None;
        if !is_running() {
            break;
        }
        let hooks = inner.lock().on_disconnected.clone();
        for hook in hooks {
            hook().await;
        }
        if !is_running() {
            break;
        }
        {
            let mut st = inner.lock();
            st.state = SupervisorState::Reconnecting;
            st.total_reconnects += 1;
        }
        let delay = backoff
            .mul_f64(rng.next_range(0.8, 1.2))
            .min(config.reconnect_max_backoff);
        tokio::time::sleep(delay).await;
        backoff = backoff.mul_f64(2.0).min(config.reconnect_max_backoff);
    }

    let mut st = inner.lock();
    st.active_client = None;
    st.state = SupervisorState::Closed; // Swift ends in `.closed` on every exit path
}
