use crate::error::AppResult;
use crate::metrics::{MetricsSnapshot, SystemInfo};
use async_trait::async_trait;

pub mod ssh;

/// Abstraction over the transport used to collect metrics from a remote host.
/// The current implementation is `SshProvider`; a future `AgentProvider`
/// (HTTP/gRPC to a small daemon installed on the VPS) will plug in here.
#[async_trait]
pub trait MetricsProvider: Send + Sync {
    async fn fetch(&self) -> AppResult<(SystemInfo, MetricsSnapshot)>;
}
