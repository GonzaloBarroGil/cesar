# CI/CD — CESAR

> Continuous integration and local deployment instructions.
> CI pipeline: GitHub Actions. Registry: GitHub Container Registry.

---

## 1. Prerequisites

| Tool | Version | Check |
|------|---------|-------|
| Rust | 1.85+ | `rustc --version` |
| Docker | 24+ | `docker --version` |
| Docker Compose | 2+ | `docker compose version` |
| Git | 2+ | `git --version` |

---

## 2. Local Development Setup

### Step 1 — Start infrastructure
```bash
docker compose up -d
```

This starts:
- **PostgreSQL 16** — port 5432
- **Redis 7** — port 6379
- **NATS 2.10** — port 4222

### Step 2 — Configure environment
```bash
cp .env.example .env
```

Edit `.env` if needed. Defaults work out of the box for local development.

### Step 3 — Run the application
```bash
cargo run
```

Migrations auto-apply via `sqlx::migrate!()` at startup. No manual migration step required.

### Step 4 — Verify
```bash
curl http://localhost:3000/api/v1/health
# {"status":"ok","version":"0.1.0"}
```

---

## 3. Environment Variables

| Variable | Required | Default | Description |
|----------|----------|---------|-------------|
| `DATABASE_URL` | Yes | `postgres://cesar:cesar_dev@localhost:5432/cesar` | PostgreSQL connection string |
| `REDIS_URL` | Yes | `redis://localhost:6379` | Redis connection string |
| `NATS_URL` | Yes | `nats://localhost:4222` | NATS connection string |
| `JWT_SECRET` | Yes | (none) | Secret key for JWT token signing |
| `LOG_LEVEL` | No | `info` | Tracing log level (debug, info, warn, error) |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | No | `http://localhost:4317` | OpenTelemetry collector endpoint |

Set secrets in GitHub: Settings → Secrets and variables → Actions → Repository secrets.

---

## 4. Local Deployment Options

### Option A — `cargo build --release`
```bash
cargo build --release
./target/release/cesar
```
Binary size: ~15–20 MB. No container needed.

### Option B — Docker multi-stage build
```bash
docker build -t cesar:latest .
docker run --network=host -e DATABASE_URL=... -e REDIS_URL=... -e JWT_SECRET=... cesar:latest
```

### Option C — Full stack via Docker Compose
Add an `app` service to `docker-compose.yml`:
```yaml
  app:
    build: .
    ports:
      - "3000:3000"
    environment:
      DATABASE_URL: postgres://cesar:cesar_dev@postgres:5432/cesar
      REDIS_URL: redis://redis:6379
      NATS_URL: nats://nats:4222
    depends_on:
      postgres:
        condition: service_healthy
      redis:
        condition: service_healthy
      nats:
        condition: service_healthy
```

---

## 5. Docker Multi-Stage Build

Create `Dockerfile` at project root:

```dockerfile
# Stage 1: Build
FROM rust:1.85-slim AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY migrations ./migrations
RUN cargo build --release

# Stage 2: Runtime
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/cesar /usr/local/bin/cesar
COPY migrations /migrations
EXPOSE 3000
CMD ["cesar"]
```

Build and test:
```bash
docker build -t cesar:latest .
docker run --rm -p 3000:3000 --env-file .env cesar:latest
```

---

## 6. Database Migrations

Managed by `sqlx::migrate!()` which runs at application startup.

### Manual control
```bash
# Install sqlx CLI
cargo install sqlx-cli --features postgres

# Run migrations
sqlx migrate run --database-url "$DATABASE_URL"

# Create a new migration
sqlx migrate add -r create_new_table
```

### Migration files
```
migrations/
  20260622000001_create_users.sql
  20260622000002_create_consorcios.sql
```

Migrations are embedded into the binary at compile time. No external SQL files at runtime.

---

## 7. GitHub Actions CI Pipeline

Create `.github/workflows/ci.yml`:

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:
    branches: [main]

env:
  CARGO_TERM_COLOR: always
  RUSTFLAGS: "-D warnings"

jobs:
  check:
    name: Check + Format
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt
      - uses: Swatinem/rust-cache@v2
      - run: cargo check --workspace
      - run: cargo fmt --check

  test:
    name: Test
    runs-on: ubuntu-latest
    needs: check
    services:
      postgres:
        image: postgres:16-alpine
        env:
          POSTGRES_USER: cesar
          POSTGRES_PASSWORD: cesar_dev
          POSTGRES_DB: cesar
        ports:
          - 5432:5432
        options: >-
          --health-cmd pg_isready
          --health-interval 3s
          --health-timeout 3s
          --health-retries 5
      redis:
        image: redis:7-alpine
        ports:
          - 6379:6379
        options: >-
          --health-cmd "redis-cli ping"
          --health-interval 3s
          --health-timeout 3s
          --health-retries 5
    env:
      DATABASE_URL: postgres://cesar:cesar_dev@localhost:5432/cesar
      REDIS_URL: redis://localhost:6379
      JWT_SECRET: ci-test-secret-do-not-use-in-production
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - uses: Swatinem/rust-cache@v2
      - run: cargo test --lib
      - run: cargo test --tests
      - run: cargo test --test property_tests

  lint:
    name: Clippy
    runs-on: ubuntu-latest
    needs: check
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: clippy
      - uses: Swatinem/rust-cache@v2
      - run: cargo clippy -- -D warnings

  build:
    name: Build (release)
    runs-on: ubuntu-latest
    needs: [test, lint]
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - uses: Swatinem/rust-cache@v2
      - run: cargo build --release
      - uses: actions/upload-artifact@v4
        with:
          name: cesar-linux-amd64
          path: target/release/cesar
```

The pipeline runs on every push to `main` and every PR. Stages: check → test → lint → build.

---

## 8. GitHub Container Registry

Publish on git tag:
```bash
git tag v0.1.0
git push origin v0.1.0
```

Or build and push manually:
```bash
docker build -t ghcr.io/gonzalobarrogil/cesar:latest .
docker push ghcr.io/gonzalobarrogil/cesar:latest
```

Tag strategy:
- `latest` — main branch
- `v0.1.0` — release tags
- `sha-{commit}` — per-commit for debugging

---

## 9. Health Check

The application exposes a health endpoint. Use it for container orchestration health checks:

```bash
curl http://localhost:3000/api/v1/health
# {"status":"ok","version":"0.1.0"}
```

Docker Compose health check:
```yaml
healthcheck:
  test: ["CMD", "curl", "-f", "http://localhost:3000/api/v1/health"]
  interval: 10s
  timeout: 3s
  retries: 3

---

## 10. Database Backups

### Render Production Backups (GitHub Actions)

A scheduled GitHub Actions workflow backs up the Render production database daily at 2 AM UTC. Backups are uploaded to Cloudflare R2 (primary) with GitHub Actions artifacts (fallback, 7-day retention).

**One-time setup:**

| Secret | Source |
|--------|--------|
| `PROD_DATABASE_URL` | Render dashboard → cesar-db → Connections → External Database URL |
| `R2_ENDPOINT_URL` | Cloudflare dashboard → R2 → `https://<account_id>.r2.cloudflarestorage.com` |
| `R2_ACCESS_KEY_ID` | Cloudflare dashboard → R2 → Manage API tokens |
| `R2_SECRET_ACCESS_KEY` | Cloudflare dashboard → R2 → Manage API tokens |
| `R2_BUCKET_NAME` | Name of your R2 bucket (create one first) |

Add all five as **GitHub Actions secrets** in repo Settings → Secrets and variables → Actions.

**Prerequisites:**
- Enable external connections on the Render database (cesar-db settings)
- Create an R2 bucket (free tier: 10 GB, no egress fees)
- Create an R2 API token with Object Read & Write permissions

**R2 lifecycle policy (recommended):** set a bucket lifecycle rule to delete objects older than 90 days.

**Manual trigger:**
```bash
gh workflow run backup.yml
```

Or use the GitHub Actions UI: Actions → Database Backup → Run workflow.

**Automatic schedule:** daily at 2 AM UTC.

### Local Backups

See `scripts/backup.sh` and `scripts/restore.sh` for local database backup and restore.

```bash
cd ~/Repos/cesar
./scripts/backup.sh                          # dump + compress to ~/backups/cesar/
./scripts/restore.sh ~/backups/cesar/cesar_backup_20260725_120000.sql.gz  # restore
```

Backups are stored in `~/backups/cesar/` with a rolling retention of 7 days.
```
