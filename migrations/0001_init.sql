CREATE TABLE orders (
    id UUID PRIMARY KEY,
    tenant_id UUID NOT NULL,
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    currency TEXT NOT NULL,
    status TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_orders_tenant ON orders (tenant_id);

CREATE TABLE idempotency_keys (
    tenant_id UUID NOT NULL,
    idem_key TEXT NOT NULL,
    order_id UUID NOT NULL REFERENCES orders(id),
    response_json JSONB NOT NULL,
    PRIMARY KEY (tenant_id, idem_key)
);

CREATE TABLE outbox_events (
    id UUID PRIMARY KEY,
    tenant_id UUID NOT NULL,
    event_type TEXT NOT NULL,
    payload JSONB NOT NULL,
    published_at TIMESTAMPTZ
);