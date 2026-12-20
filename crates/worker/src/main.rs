use infra::{connect_pool, run_migrations};
use sqlx::PgPool;
use std::time::Duration;
use telemetry::{init_logging, shutdown_signal};
use uuid::Uuid;

#[derive(sqlx::FromRow)]
struct OutboxRow {
    id: Uuid,
    event_type: String,
    payload: serde_json::Value,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_logging("ledgergate-worker")?;

    let database_url = std::env::var("DATABASE_URL")?;
    let pool = connect_pool(&database_url).await?;
    run_migrations(&pool).await?;

    tracing::info!("worker started, polling outbox_events");

    let shutdown = shutdown_signal();
    tokio::pin!(shutdown);

    loop {
        tokio::select! {
            _ = &mut shutdown => {
                tracing::info!("shutting down worker cleanly");
                break;
            }
            _ = tokio::time::sleep(Duration::from_secs(2)) => {
                if let Err(err) = process_batch(&pool).await {
                    tracing::error!(error = %err, "failed to process outbox batch");
                }
            }
        }
    }

    Ok(())
}

async fn process_batch(pool: &PgPool) -> anyhow::Result<()> {
    let rows = sqlx::query_as!(
        OutboxRow,
        r#"
        SELECT id, event_type, payload as "payload!"
        FROM outbox_events
        WHERE published_at IS NULL
        ORDER BY id
        LIMIT 10
        "#
    )
    .fetch_all(pool)
    .await?;

    for row in rows {
        tracing::info!(
            event_id = %row.id,
            event_type = %row.event_type,
            payload = %row.payload,
            "delivering outbox event"
        );

        // Placeholder for invoice generation, email, or webhook delivery.
        sqlx::query!(
            "UPDATE outbox_events SET published_at = NOW() WHERE id = $1",
            row.id
        )
        .execute(pool)
        .await?;
    }

    Ok(())
}
