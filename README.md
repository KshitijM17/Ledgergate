
Ledgergate
A multi-tenant order processing and transactional outbox backend written in Rust. Built with a clean layered Cargo workspace architecture, PostgreSQL (sqlx), Axum, and background worker processing.

Architecture (5 Layers)
The workspace is split into five crates to keep business rules isolated from HTTP, database, and background I/O:

Crate	Purpose
crates/domain	Pure business rules, minor-unit money (MoneyMinor), order validation, and domain error types (no HTTP/SQL dependencies).
crates/infra	PostgreSQL connection pooling (PgPool), SQL migrations (sqlx::migrate!), and database/outbox queries.
crates/api	Axum HTTP server, shared Arc<AppState>, multi-tenant/RBAC handling, and idempotent order endpoints.
crates/worker	Background Tokio loop polling outbox_events with graceful SIGTERM shutdown for reliable delivery.
crates/telemetry	Structured logging (tracing), OpenTelemetry setup, health probes (/health/live, /health/ready), and shutdown helpers.
Project Structure

# Ledgergate

A multi-tenant order processing and transactional outbox backend written in Rust. Built with a clean layered Cargo workspace architecture, PostgreSQL (`sqlx`), Axum, and background worker processing.

## Architecture (5 Layers)

The workspace is split into five crates to keep business rules isolated from HTTP, database, and background I/O:

| Crate | Purpose |
| :--- | :--- |
| `crates/domain` | Pure business rules, minor-unit money (`MoneyMinor`), order validation, and domain error types (no HTTP/SQL dependencies). |
| `crates/infra` | PostgreSQL connection pooling (`PgPool`), SQL migrations (`sqlx::migrate!`), and database/outbox queries. |
| `crates/api` | Axum HTTP server, shared `Arc<AppState>`, multi-tenant/RBAC handling, and idempotent order endpoints. |
| `crates/worker` | Background Tokio loop polling `outbox_events` with graceful `SIGTERM` shutdown for reliable delivery. |
| `crates/telemetry` | Structured logging (`tracing`), OpenTelemetry setup, health probes (`/health/live`, `/health/ready`), and shutdown helpers. |

## Project Structure

```text

ledgergate/
├── Cargo.toml
├── .gitignore
├── migrations/
│   └── 0001_init.sql
└── crates/
    ├── api/
    ├── domain/
    ├── infra/
    ├── telemetry/

    └── worker/

    └── worker/

