# Ledgergate

A multi-tenant order processing and transactional outbox backend written in Rust. Built with a layered 5-crate Cargo workspace (`domain`, `infra`, `api`, `worker`, `telemetry`), PostgreSQL (`sqlx`), Axum, Tokio, and structured JSON logging via `tracing`.

---

## Architecture (5-Crate Workspace)

The workspace is split into five crates to keep pure business rules isolated from HTTP, database, and background I/O:

| Crate | Purpose |
| :--- | :--- |
| `crates/domain` | Pure business rules, integer minor-unit currency (`MoneyMinor(i64)`), order validation, and domain error types (no HTTP/SQL dependencies). |
| `crates/infra` | PostgreSQL connection pooling (`PgPool`), embedded migrations (`sqlx::migrate!`), and database helpers. |
| `crates/api` | Axum HTTP server, shared `Arc<AppState>`, tenant/RBAC header extractor, health probes, and idempotent `POST /orders`. |
| `crates/worker` | Background Tokio worker polling `outbox_events` with graceful `SIGTERM` shutdown. |
| `crates/telemetry` | Structured JSON `tracing` setup (`RUST_LOG`), `/health/live` & `/health/ready` helpers, and shutdown signal handling. |

## Project Structure

```text
ledgergate/
├── .github/
│   └── workflows/
│       └── ci.yml          # GitHub Actions (fmt, clippy, tests, SQLX_OFFLINE)
├── .sqlx/                  # Offline SQLx query metadata for CI builds
├── migrations/
│   └── 0001_init.sql       # PostgreSQL schema (orders, idempotency_keys, outbox_events)
├── Cargo.toml              # Workspace root & shared dependency versions
├── .gitignore
└── crates/
    ├── api/
    ├── domain/
    ├── infra/
    ├── telemetry/
    └── worker/
```

## Database Schema

Defined in `migrations/0001_init.sql`:
- **`orders`** — Multi-tenant order records indexed by `tenant_id`, with `amount_minor BIGINT CHECK (amount_minor > 0)`.
- **`idempotency_keys`** — Composite primary key `(tenant_id, idem_key)` so different tenants can safely reuse the same idempotency key without colliding.
- **`outbox_events`** — Transactional outbox table so order creation and event publishing commit atomically in a single database transaction.

---

## Prerequisites

- [Rust & Cargo](https://www.rust-lang.org/tools/install)
- PostgreSQL (local install, Docker, or Podman)
- `sqlx-cli` (to run migrations and refresh offline query metadata):
  ```bash
  cargo install sqlx-cli --no-default-features --features postgres
  ```

---

## Getting Started (Local Setup)

### 1. Clone the repository
```bash
git clone https://github.com/KshitijM17/Ledgergate.git
cd Ledgergate
```

### 2. Create the database
Create a PostgreSQL database named `ledgergate` (via `psql`, DBeaver, or your preferred client).

### 3. Configure `.env`
Create a `.env` file in the repository root (already ignored by `.gitignore`):
```env
DATABASE_URL=postgres://postgres:<your_password>@localhost:5432/ledgergate
RUST_LOG=info
```

### 4. Run migrations
```bash
set -a && source .env && set +a
sqlx migrate run
```

### 5. Run the API server & background worker
Open **two terminals** from the repo root:

**Terminal 1 — API Server (`127.0.0.1:8080`):**
```bash
set -a && source .env && set +a
cargo run -p api
```

**Terminal 2 — Outbox Worker:**
```bash
set -a && source .env && set +a
cargo run -p worker
```

---

## Testing the API (cURL Commands)

Open a **third terminal** while both `api` and `worker` are running.

### 1. Health Probes
```bash
# Liveness (process is running)
curl -i http://127.0.0.1:8080/health/live

# Readiness (PostgreSQL is reachable)
curl -i http://127.0.0.1:8080/health/ready
```

### 2. Create an Order (First Call -> `201 Created`)
```bash
TENANT_ID="11111111-1111-1111-1111-111111111111"

curl -i -X POST http://127.0.0.1:8080/orders \
  -H "Content-Type: application/json" \
  -H "x-tenant-id: $TENANT_ID" \
  -H "x-role: billing_admin" \
  -H "Idempotency-Key: order-key-001" \
  -d '{"amount_minor": 1999, "currency": "USD"}'
```
Expected response: `201 Created` with `"idempotent_replay": false`.

### 3. Test Idempotency Replay (Second Call -> `200 OK`)
Run the exact same command again with the same `Idempotency-Key`:
```bash
curl -i -X POST http://127.0.0.1:8080/orders \
  -H "Content-Type: application/json" \
  -H "x-tenant-id: $TENANT_ID" \
  -H "x-role: billing_admin" \
  -H "Idempotency-Key: order-key-001" \
  -d '{"amount_minor": 1999, "currency": "USD"}'
```
Expected response: `200 OK` with `"idempotent_replay": true` (no duplicate row inserted in `orders`).

### 4. Test RBAC Rejection (`viewer` -> `403 Forbidden`)
```bash
curl -i -X POST http://127.0.0.1:8080/orders \
  -H "Content-Type: application/json" \
  -H "x-tenant-id: $TENANT_ID" \
  -H "x-role: viewer" \
  -H "Idempotency-Key: order-key-002" \
  -d '{"amount_minor": 1999, "currency": "USD"}'
```
Expected response: `403 Forbidden`.

### 5. Test Domain Validation (Invalid Amount -> `400 Bad Request`)
```bash
curl -i -X POST http://127.0.0.1:8080/orders \
  -H "Content-Type: application/json" \
  -H "x-tenant-id: $TENANT_ID" \
  -H "x-role: billing_admin" \
  -H "Idempotency-Key: order-key-003" \
  -d '{"amount_minor": -500, "currency": "USD"}'
```
Expected response: `400 Bad Request`.

### 6. Inspect PostgreSQL Tables
In `psql` or DBeaver, verify the persisted rows and confirm `worker` populated `published_at`:
```sql
SELECT * FROM orders ORDER BY created_at DESC;
SELECT * FROM idempotency_keys;
SELECT id, tenant_id, event_type, published_at, payload FROM outbox_events ORDER BY id;
```

---

## Development & CI Checks

GitHub Actions (`.github/workflows/ci.yml`) runs formatting, linting, and tests using offline SQLx metadata (`SQLX_OFFLINE=true`):

```bash
# Format check
cargo fmt --all -- --check

# Clippy lints
cargo clippy --workspace --all-targets -- -D warnings

# Run tests without a live database
SQLX_OFFLINE=true cargo test --workspace
```

If you add or modify any `sqlx::query!` macros, regenerate `.sqlx/` while PostgreSQL is running:
```bash
set -a && source .env && set +a
cargo sqlx prepare --workspace
```

## Current Scope & Roadmap

> **Note:** `x-tenant-id` and `x-role` headers are currently used for local development/testing. They are not a substitute for authenticated claims in production.

Planned next improvements:
- JWT/mTLS authentication replacing dev headers
- Automated API integration tests (RBAC & idempotency replay)
- Worker retry/backoff with attempt tracking and dead-letter handling
- OpenTelemetry OTLP trace export
