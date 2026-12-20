use api::{router, AppState};
use infra::{connect_pool, run_migrations};
use std::{net::SocketAddr, sync::Arc};
use telemetry::{init_logging, shutdown_signal};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_logging("ledgergate-api")?;

    let database_url = std::env::var("DATABASE_URL")?;
    let pool = connect_pool(&database_url).await?;
    run_migrations(&pool).await?;

    let state = Arc::new(AppState { db: pool });
    let app = router(state);

    let addr: SocketAddr = "127.0.0.1:8080".parse()?;
    let listener = TcpListener::bind(addr).await?;
    tracing::info!(%addr, "API server listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}
