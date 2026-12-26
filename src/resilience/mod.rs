// Copyright (c) 2026 the Sarita project authors

//! Resilience patterns, connection supervision, idempotency, and transactional outboxes.

pub mod backoff;
#[cfg(feature = "async")]
pub mod connection_supervisor;
pub mod desired_state;
#[cfg(feature = "async")]
pub mod resilient_outbox;
pub mod sliding_deduplicator;

pub use backoff::ExponentialBackoff;
#[cfg(feature = "async")]
pub use connection_supervisor::{BoxFuture, ConnectionSupervisor, SupervisorConfig, SupervisorState};
pub use desired_state::DesiredStateReconciler;
#[cfg(feature = "async")]
pub use resilient_outbox::{OutboxState, ResilientOutbox};
pub use sliding_deduplicator::SlidingDeduplicator;
