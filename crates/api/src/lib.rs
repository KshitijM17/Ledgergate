use axum::{
    extract::{FromRequestParts, State},
    http::{request::Parts, HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use domain::{validate_order_input, MoneyMinor, Order};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::sync::Arc;
use telemetry::{liveness_status, readiness_check};
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
}

#[derive(Clone, Debug)]
pub struct AuthCtx {
    pub tenant_id: Uuid,
    pub role: String,
}

#[axum::async_trait]
impl<S> FromRequestParts<S> for AuthCtx
where
    S: Send + Sync,
{
    type Rejection = (StatusCode, &'static str);

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let tenant_id = parts
            .headers
            .get("x-tenant-id")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or((StatusCode::BAD_REQUEST, "missing or invalid x-tenant-id"))?;

        let role = parts
            .headers
            .get("x-role")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("viewer")
            .to_string();

        Ok(Self { tenant_id, role })
    }
}

#[derive(Deserialize)]
pub struct CreateOrderRequest {
    pub amount_minor: i64,
    pub currency: String,
}

#[derive(Serialize)]
pub struct OrderResponse {
    pub order: Order,
    pub idempotent_replay: bool,
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/health/live", get(health_live))
        .route("/health/ready", get(health_ready))
        .route("/orders", post(create_order))
        .with_state(state)
}

async fn health_live() -> &'static str {
    liveness_status()
}

async fn health_ready(
    State(state): State<Arc<AppState>>,
) -> Result<&'static str, (StatusCode, String)> {
    readiness_check(|| async {
        sqlx::query_scalar!("SELECT 1")
            .fetch_one(&state.db)
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, e))
}

async fn create_order(
    State(state): State<Arc<AppState>>,
    auth: AuthCtx,
    headers: HeaderMap,
    Json(req): Json<CreateOrderRequest>,
) -> Result<(StatusCode, Json<OrderResponse>), (StatusCode, String)> {
    if auth.role != "billing_admin" {
        return Err((StatusCode::FORBIDDEN, "requires billing_admin role".into()));
    }

    validate_order_input(MoneyMinor(req.amount_minor), &req.currency)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let idem_key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.trim().is_empty())
        .ok_or((
            StatusCode::BAD_REQUEST,
            "missing Idempotency-Key header".into(),
        ))?;

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if let Some(existing_order_id) = sqlx::query_scalar!(
        "SELECT order_id FROM idempotency_keys WHERE tenant_id = $1 AND idem_key = $2",
        auth.tenant_id,
        idem_key
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    {
        let row = sqlx::query!(
            "SELECT id, tenant_id, amount_minor, currency, status FROM orders WHERE id = $1 AND tenant_id = $2",
            existing_order_id,
            auth.tenant_id
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

        return Ok((
            StatusCode::OK,
            Json(OrderResponse {
                order: Order {
                    id: row.id,
                    tenant_id: row.tenant_id,
                    amount: MoneyMinor(row.amount_minor),
                    currency: row.currency,
                    status: row.status,
                },
                idempotent_replay: true,
            }),
        ));
    }

    let order_id = Uuid::new_v4();
    let payload = serde_json::json!({
        "order_id": order_id,
        "tenant_id": auth.tenant_id,
        "amount_minor": req.amount_minor,
        "currency": req.currency,
    });

    sqlx::query!(
        "INSERT INTO orders (id, tenant_id, amount_minor, currency, status) VALUES ($1, $2, $3, $4, 'created')",
        order_id,
        auth.tenant_id,
        req.amount_minor,
        req.currency
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    sqlx::query!(
        "INSERT INTO idempotency_keys (tenant_id, idem_key, order_id, response_json) VALUES ($1, $2, $3, $4)",
        auth.tenant_id,
        idem_key,
        order_id,
        payload
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    sqlx::query!(
        "INSERT INTO outbox_events (id, tenant_id, event_type, payload) VALUES ($1, $2, 'order.created', $3)",
        Uuid::new_v4(),
        auth.tenant_id,
        payload
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    tx.commit()
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok((
        StatusCode::CREATED,
        Json(OrderResponse {
            order: Order {
                id: order_id,
                tenant_id: auth.tenant_id,
                amount: MoneyMinor(req.amount_minor),
                currency: req.currency,
                status: "created".into(),
            },
            idempotent_replay: false,
        }),
    ))
}
