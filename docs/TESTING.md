# TESTING — CESAR

> Strategy, conventions, and commands for all test types.
> 1083 tests, 0 failures as of Phase 1.

---

## 1. Test Overview

| Type | Count | Command | Location |
|------|-------|---------|----------|
| Domain unit | 487 | `cargo test --lib` | `src/*/domain.rs` inline |
| Service unit | ~200 | `cargo test --lib` | `src/*/service.rs` inline |
| Integration / BDD | ~350 | `cargo test --tests` | `tests/{module}_tests.rs` |
| Property-based | 43 | `cargo test --test property_tests` | `tests/property_tests.rs` |
| Smoke | TBD | `cargo test --test smoke_tests` | `tests/smoke_tests.rs` |
| Contract | TBD | `cargo test --test contract_tests` | `tests/contract_tests.rs` |

**Run everything:**
```bash
cargo test
```

---

## 2. Domain Unit Tests (487 tests)

### Location
`src/{module}/domain.rs` inside `#[cfg(test)] mod tests { }`

```
src/consorcio/domain.rs  — 2100 lines (tests inline)
src/debt/domain.rs       —  781 lines
src/expenses/domain.rs   — 3026 lines
src/incomes_outputs/domain.rs — 1859 lines
src/invoices/domain.rs   — 3022 lines
src/payments/domain.rs   — 1530 lines
```

### What they test
- Value object validation (`CUIT::new`, `Money::ars`, `Percentage::new`, `YYYYMM::new`)
- Entity invariants (`Consorcio::new`, `Invoice::new`, `Payment::new`)
- Error conversion (`From<ModuleError> for AppError`)
- State machine transitions (Period Open→Closed→Archived)
- Hash chain integrity (Expense, IncomeOutput, Payment)
- IVA computation across all 5 rates
- CAE format validation

### Commands
```bash
cargo test --lib                          # all domain + service tests
cargo test --lib consorcio::domain        # consorcio only
cargo test --lib invoices::domain::tests  # invoices only
```

### Pattern
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuit_valid_checksum() {
        let cuit = CUIT::new("30711111111".into()).unwrap();
        assert_eq!(cuit.as_str(), "30711111111");
    }

    #[test]
    fn cuit_invalid_checksum_rejected() {
        assert!(CUIT::new("30711111117".into()).is_err());
    }
}
```

---

## 3. Service Unit Tests (~200 tests)

### Location
Inline in `src/{module}/service.rs` alongside service implementations.

### What they test
- Business logic orchestration (create, update, approve, reject)
- Cross-repository coordination
- Error propagation from domain layer
- Mock repository interaction

### Mock pattern
```rust
struct MockConsorcioRepo {
    consorcios: Mutex<HashMap<EntityId, Consorcio>>,
}

#[async_trait]
impl ConsorcioRepository for MockConsorcioRepo {
    async fn save(&self, c: &Consorcio) -> Result<(), AppError> {
        self.consorcios.lock().unwrap().insert(c.id, c.clone());
        Ok(())
    }
    // ...
}
```

### Commands
```bash
cargo test --lib consorcio::service   # consorcio services only
cargo test --lib debt::service        # debt services only
```

---

## 4. Integration / BDD Tests (~350 tests)

### Location
```
tests/consorcio_tests.rs     — 1280 lines,  140 tests
tests/debt_tests.rs          — 1195 lines,   96 tests
tests/expenses_tests.rs      — 1421 lines,  103 tests
tests/incomes_outputs_tests.rs — 1357 lines,  68 tests
tests/invoices_tests.rs      — 1302 lines,   75 tests
tests/payments_tests.rs      — 1247 lines,   60 tests
tests/auth_tests.rs          —   50 lines,    4 tests
tests/health_tests.rs        —   35 lines,    2 tests
tests/middleware_tests.rs    —   81 lines,    2 tests
```

### BDD mapping
Each test function maps to a Gherkin scenario in `features/{module}/*.feature`.

```
features/invoices/factura-a.feature:
  Scenario: Create Factura A with valid RI recipient
    → tests/invoices_tests.rs: fn bdd_factura_a_happy_path()

features/debt/prorrateo.feature:
  Scenario: Prorrateo distributes proportionally
    → tests/debt_tests.rs: fn prorrateo_distributes_proportionally()
```

### Commands
```bash
cargo test --tests                        # all integration tests
cargo test --test consorcio_tests         # consorcio only
cargo test --test invoices_tests          # invoices only
cargo test --test invoices_tests -- bdd_factura_a  # specific test
```

### rstest parameterized tests
```rust
use rstest::rstest;

#[rstest]
#[case("202601", true)]
#[case("202613", false)]
fn period_code_validation(#[case] code: &str, #[case] valid: bool) {
    let result = YYYYMM::new(code.to_string());
    assert_eq!(result.is_ok(), valid);
}
```

---

## 5. Property-Based Tests (43 scenarios)

### Location
`tests/property_tests.rs` — 719 lines

### What they test
Invariants that must hold for all valid inputs:

| Area | # Tests | Invariant |
|------|---------|-----------|
| CUIT | 4 | Valid checksums accepted, invalid rejected |
| Period | 4 | Only valid state transitions allowed |
| CAE | 3 | Alphanumeric ≥10 accepted, others rejected |
| IVA | 4 | IVA = subtotal × rate for all 5 rates |
| Prorrateo | 5 | Sum of shares = total cost |
| Interest | 3 | Interest ≥ 0, zero principal → zero interest |
| Round-off | 3 | \|round_off\| < limit |
| Payments | 5 | Positive amounts accepted, reversal matches original |

### Library
`proptest = "1"` — generates random inputs for each test case.

### Commands
```bash
cargo test --test property_tests
```

---

## 6. Smoke Tests (to be added)

### Purpose
Verify the full stack is wired: Docker Compose → AppState → Router → handlers → response.

### Sample
```rust
use reqwest::StatusCode;

#[tokio::test]
async fn health_endpoint_responds_ok() {
    let client = reqwest::Client::new();
    let resp = client
        .get("http://localhost:3000/api/v1/health")
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}
```

### Location
`tests/smoke_tests.rs`

### Command
```bash
cargo test --test smoke_tests
```

---

## 7. Contract Tests (to be added)

### Purpose
Validate API responses against `api/openapi.yaml` schemas using `schemars`.

### Approach
1. Generate JSON Schema from Rust response types at compile time (`schemars::schema_for!()`)
2. Send HTTP requests via `reqwest`
3. Validate response bodies against the schema

### Location
`tests/contract_tests.rs`

### Command
```bash
cargo test --test contract_tests
```

---

## 8. Test Infrastructure

### Dependencies (`Cargo.toml [dev-dependencies]`)

| Crate | Version | Purpose |
|-------|---------|---------|
| `rstest` | 0.24 | Fixtures, parameterized tests |
| `proptest` | 1 | Property-based testing |
| `reqwest` | 0.12 | HTTP integration testing |
| `testcontainers` | 0.23 | Ephemeral PostgreSQL + Redis for integration tests |
| `testcontainers-modules` | 0.11 | postgres + redis modules |

### Testcontainers
Integration tests requiring a real database use `testcontainers` to spin up ephemeral PostgreSQL/Redis instances. No external services needed.

---

## 9. CI Test Commands

```bash
# Check
cargo check --workspace

# Format
cargo fmt --check

# Lint
cargo clippy -- -D warnings

# Domain + service tests
cargo test --lib

# Integration tests
cargo test --tests

# Property tests
cargo test --test property_tests

# All together
cargo test
```
