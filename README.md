# CESAR — Consorcio Expense & Service Administration Runtime

Rust-based horizontal property management for Argentine consorcios.
Implements CCC Arts. 2037–2072, CABA Ley 941, and ARCA RG 4290/2018.

## Quick Start

```bash
# Prerequisites: Rust 1.85+, Docker

# 1. Start infrastructure
docker compose up -d

# 2. Configure environment
cp .env.example .env

# 3. Run (migrations auto-apply)
cargo run

# 4. Verify
curl http://localhost:3000/api/v1/health
```

## Modules

| Module | Purpose | Legal Basis |
|--------|---------|-------------|
| **consorcio** | Legal entities, UF, propietarios, fiscal periods | CCC Art. 2044 |
| **expenses** | Categories, concepts, providers, approval flow | CCC Art. 2048 |
| **invoices** | Factura A/B/C, Nota Crédito/Débito, Recibos | ARCA RG 4290 |
| **debt** | Prorrateo engine, interest, liquidaciones, certificados | CCC Arts. 2046–2049 |
| **payments** | Payment registration, reversal, unit balance | CCC Art. 2067(d) |
| **incomes_outputs** | Cash-flow entries, summaries | Phase 1 bridge |

## Architecture

| Component | Choice |
|-----------|--------|
| **Runtime** | Rust 1.85+ |
| **Web** | Axum 0.8 |
| **Database** | PostgreSQL 16 (SQLx 0.8) |
| **Cache** | Redis 7 (idempotency, token blacklist) |
| **Messaging** | NATS 2.10 (inter-context events) |
| **Auth** | JWT Bearer (ADMIN / ACCOUNTANT roles) |
| **Audit** | Append-only with SHA-256 hash chains |
| **Observability** | OpenTelemetry (traces, metrics, structured logs) |

## Documentation

| Document | Description |
|----------|-------------|
| [`docs/CONSTITUTION.md`](docs/CONSTITUTION.md) | Governance, ADRs, tech stack |
| [`docs/PLAN.md`](docs/PLAN.md) | Task decomposition, dependency graph |
| [`docs/COMPLIANCE_REPORT.md`](docs/COMPLIANCE_REPORT.md) | Argentine legal compliance audit |
| [`docs/TESTING.md`](docs/TESTING.md) | All test types and how to run |
| [`docs/CI_CD.md`](docs/CI_CD.md) | CI/CD pipeline and local deployment |
| [`api/openapi.yaml`](api/openapi.yaml) | Full API spec (61 endpoints) |

## Tests

```
1083 tests, 0 failures
```

```bash
cargo test
```

- **487** domain unit tests (value objects, invariants, error conversion)
- **~200** service unit tests (mock repositories)
- **~350** integration tests (BDD-mapped per `.feature` scenario)
- **43** property-based tests (proptest: CUIT, percentages, prorrateo, interest, round-off)

## License

[AGPL-3.0-or-later](https://www.gnu.org/licenses/agpl-3.0.html)
