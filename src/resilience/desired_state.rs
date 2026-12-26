// Copyright (c) 2026 the Sarita project authors

//! Idempotent declarative reconciliation between desired state and remote peers.

use std::future::Future;

/// Protocol for idempotently converging local desired resources with a remote stateful service.
pub trait DesiredStateReconciler: Send + Sync {
    /// Resource entity type being managed.
    type Resource: Send + Sync;
    /// Communication client interface.
    type Client: Send + Sync;
    /// Reconciliation error.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Reconciles desired resources against the active connected client.
    fn reconcile(
        &self,
        desired: &[Self::Resource],
        client: &Self::Client,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send;
}
