// telemetry crate
use std::future::Future;
use tokio::signal::unix::{signal, SignalKind};
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// Initializes structured JSON logging controlled by RUST_LOG (default: info).
pub fn init_logging(service_name: &str) -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));

    let fmt_layer = fmt::layer()
        .json()
        .with_target(true)
        .with_current_span(true);

    tracing_subscriber::registry()
        .with(filter)
        .with(fmt_layer)
        .try_init()?;

    tracing::info!(service = service_name, "telemetry initialized");
    Ok(())
}

/// Liveness probe: process is alive and event loop is responsive.
pub fn liveness_status() -> &'static str {
    "ok"
}

/// Readiness probe: confirms downstream dependencies (like Postgres) are reachable.
pub async fn readiness_check<F, Fut>(check_db: F) -> Result<&'static str, String>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<(), String>>,
{
    check_db().await?;
    Ok("ready")
}

/// Waits for Ctrl+C (SIGINT) or SIGTERM so callers can drain in-flight work.
pub async fn shutdown_signal() {
    let mut sigterm = signal(SignalKind::terminate())
        .expect("failed to install SIGTERM handler");

    tokio::select! {
        _ = tokio::signal::ctrl_c() => {
            tracing::info!("received SIGINT (Ctrl+C), starting graceful shutdown");
        }
        _ = sigterm.recv() => {
            tracing::info!("received SIGTERM, starting graceful shutdown");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn readiness_reports_ready_when_db_ok() {
        let res = readiness_check(|| async { Ok(()) }).await;
        assert_eq!(res, Ok("ready"));
    }

    #[tokio::test]
    async fn readiness_reports_err_when_db_down() {
        let res = readiness_check(|| async { Err("db timeout".into()) }).await;
        assert_eq!(res, Err("db timeout".into()));
    }
}