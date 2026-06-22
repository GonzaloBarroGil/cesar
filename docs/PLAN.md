# PLAN — CESAR Phase 1

> **Status: APPROVED (2026-06-21)** | **Phase: COMPLETE. Next → TASKS.**

## 1. Task Decomposition

### T0 — Shared Foundation (no domain module, blocking)

| ID | Task | Subagent | Depends On |
|----|------|----------|------------|
| T0.1 | Cargo project: `Cargo.toml`, `main.rs`, dependencies | rust-developer | — |
| T0.2 | Docker Compose: PostgreSQL 16 + Redis + NATS | rust-developer | — |
| T0.3 | SQLx migrations: initial schema (schema per module) | rust-developer | T0.2 |
| T0.4 | Common value objects: `Money`, `CUIT`, `Percentage`, `YYYYMM`, `Uuid`, `Timestamp` | domain-modeler | — |
| T0.5 | Error framework: `ApiError`, `DomainError`, `AppError` | domain-modeler | — |
| T0.6 | Auth middleware: JWT extractor, role guard (ADMIN, ACCOUNTANT) | rust-developer | T0.4 |
| T0.7 | Idempotency middleware: Redis-backed key check + result store | rust-developer | T0.2, T0.5 |
| T0.8 | OpenTelemetry: tracing, metrics, structured logging setup | rust-developer | T0.1 |
| T0.9 | Axum app router: module wiring, state, middleware stack | rust-developer | T0.6, T0.7, T0.8 |

### T1 — Consorcio Module

| ID | Task | Subagent | Depends On |
|----|------|----------|------------|
| T1.1 | Domain: value objects (`CUIT`, `RazonSocial`, `Matricula`, `Percentage`, `YYYYMM`, `UfCode`, `TaxId`, `IvaCondition`, `Month`) | domain-modeler | T0.4 |
| T1.2 | Domain: entities (`Consorcio`, `UnidadFuncional`, `Propietario`, `Period`, `Exemption`), invariants | domain-modeler | T1.1 |
| T1.3 | Domain: error types (`ConsorcioError`) | domain-modeler | T0.5 |
| T1.4 | Domain: repository traits | domain-modeler | T1.2 |
| T1.5 | Service: `ConsorcioService` (create, get, update, UF config with percentage sum invariant) | rust-developer | T1.4 |
| T1.6 | Service: `PropietarioService` (register, list) | rust-developer | T1.4 |
| T1.7 | Service: `PeriodService` (open, close, archive with state machine) | rust-developer | T1.4 |
| T1.8 | Handlers: Axum routes for all consorcio endpoints | rust-developer | T1.5, T1.6, T1.7, T0.6, T0.7 |
| T1.9 | BDD: `features/consorcio/*.feature` — percentage sum, CUIT validation, period lifecycle, UF exemption | bdd-scenario-writer | T1.2 |
| T1.10 | SQLx migration: consorcio schema tables | rust-developer | T1.2, T0.3 |
| T1.11 | Tests: unit + property-based (percentage normalization, CUIT checksum) | test-engineer | T1.5, T1.6, T1.7 |
| T1.12 | Tests: BDD step definitions + integration tests | test-engineer | T1.8, T1.9 |
| T1.13 | API: OpenAPI contract for consorcio endpoints | api-contract-designer | T1.2, T0.6 |

### T2 — Expenses Module

| ID | Task | Subagent | Depends On |
|----|------|----------|------------|
| T2.1 | Domain: value objects (`Money` refinement, `ExpenseType`, `ApprovalStatus`) | domain-modeler | T0.4 |
| T2.2 | Domain: entities (`Concept`, `Category`, `Provider`, `Expense`), invariants (append-only, hash chain) | domain-modeler | T2.1 |
| T2.3 | Domain: error types (`ExpenseError`) | domain-modeler | T0.5 |
| T2.4 | Domain: repository traits | domain-modeler | T2.2 |
| T2.5 | Service: `ExpenseService` (create, list, tombstone, version history, multi-term splitting) | rust-developer | T2.4 |
| T2.6 | Service: `ConceptService`, `CategoryService`, `ProviderService` (CRUD) | rust-developer | T2.4 |
| T2.7 | Handlers: Axum routes for all expenses endpoints | rust-developer | T2.5, T2.6, T0.6, T0.7 |
| T2.8 | BDD: `features/expenses/*.feature` — ordinary/extraordinary, multi-term, immutability | bdd-scenario-writer | T2.2 |
| T2.9 | SQLx migration: expenses schema tables | rust-developer | T2.2, T0.3 |
| T2.10 | Tests: unit + property (hash chain integrity, multi-term split math) | test-engineer | T2.5 |
| T2.11 | Tests: BDD step definitions + integration tests | test-engineer | T2.7, T2.8 |
| T2.12 | API: OpenAPI contract for expenses endpoints | api-contract-designer | T2.2 |

### T3 — Invoices Module

| ID | Task | Subagent | Depends On |
|----|------|----------|------------|
| T3.1 | Domain: value objects (`CAE`, `IvaRate`, `TaxLine`, `PuntoDeVenta`, `ComprobanteNumero`, `InvoiceType`, `AdjustmentReason`) | domain-modeler | T0.4 |
| T3.2 | Domain: entities (`Invoice`, `InvoiceLine`, `NotaCredito`, `NotaDebito`, `Recibo`), invariants (CAE, sequential numbering, ARCA rules) | domain-modeler | T3.1 |
| T3.3 | Domain: error types (`InvoiceError`) | domain-modeler | T0.5 |
| T3.4 | Domain: repository traits | domain-modeler | T3.2 |
| T3.5 | Service: `InvoiceService` (create Factura A/B/C, validate CAE, sequential numbering) | rust-developer | T3.4 |
| T3.6 | Service: `NotaService` (create NC/ND linking to original) | rust-developer | T3.4 |
| T3.7 | Service: `ReciboService` (create Recibo B/C) | rust-developer | T3.4 |
| T3.8 | Handlers: Axum routes for all invoices endpoints | rust-developer | T3.5, T3.6, T3.7, T0.6, T0.7 |
| T3.9 | BDD: `features/invoices/*.feature` — Factura A/B/C, NC/ND, Recibo, CAE, QR, IVA Contenido | bdd-scenario-writer | T3.2 |
| T3.10 | SQLx migration: invoices schema tables (JSONB for items, adicionales_rg) | rust-developer | T3.2, T0.3 |
| T3.11 | Tests: unit + property (IVA total math, sequential number gaps, CAE uniqueness) | test-engineer | T3.5, T3.6, T3.7 |
| T3.12 | Tests: BDD step definitions + integration tests | test-engineer | T3.8, T3.9 |
| T3.13 | API: OpenAPI contract for invoices endpoints | api-contract-designer | T3.2 |

### T4 — Debt Module (critical path)

| ID | Task | Subagent | Depends On |
|----|------|----------|------------|
| T4.1 | Domain: value objects (`DistributionType`, `LiquidacionStatus`, `CertStatus`) | domain-modeler | T0.4 |
| T4.2 | Domain: entities (`Liquidacion`, `ExpenseAllocation`, `InterestTable`, `CompensatoryInterest`, `CertificadoDeuda`), invariants | domain-modeler | T4.1 |
| T4.3 | Domain: error types (`DebtError`) | domain-modeler | T0.5 |
| T4.4 | Domain: repository traits | domain-modeler | T4.2 |
| T4.5 | Service: `ProrrateoEngine` — the core algorithm (per-group distribution, exemption handling, normalization) | rust-developer | T4.4 |
| T4.6 | Service: `InterestCalculator` — punitive interest (previous_balance × rate/12), compensatory (per-unit config) | rust-developer | T4.4 |
| T4.7 | Service: `LiquidacionService` — orchestrates prorrateo + interest + payment application + round-off | rust-developer | T4.5, T4.6 |
| T4.8 | Service: `LiquidacionPdfGenerator` — PDF with QR code, expense breakdown, supporting docs link | rust-developer | T4.7 |
| T4.9 | Service: `CertificadoDeudaService` — generate executive title with deadline tracking | rust-developer | T4.7 |
| T4.10 | Handlers: Axum routes for all debt endpoints | rust-developer | T4.7, T4.8, T4.9, T0.6, T0.7 |
| T4.11 | BDD: `features/debt/*.feature` — prorrateo, exemptions, interest, cascade, round-off, certificado | bdd-scenario-writer | T4.2 |
| T4.12 | SQLx migration: debt schema tables | rust-developer | T4.2, T0.3 |
| T4.13 | Tests: **property-based** — prorrateo sum == total, interest always ≥ 0, cascade integrity, round-off bounds | test-engineer | T4.7 |
| T4.14 | Tests: unit (each algorithm step) | test-engineer | T4.5, T4.6, T4.9 |
| T4.15 | Tests: BDD step definitions + integration tests | test-engineer | T4.10, T4.11 |
| T4.16 | API: OpenAPI contract for debt endpoints | api-contract-designer | T4.2 |

### T5 — Payments Module

| ID | Task | Subagent | Depends On |
|----|------|----------|------------|
| T5.1 | Domain: value objects (`PaymentMethod`, `PaymentStatus`) | domain-modeler | T0.4 |
| T5.2 | Domain: entity (`Payment`), invariants (amount > 0, period lock, append-only) | domain-modeler | T5.1 |
| T5.3 | Domain: error types (`PaymentError`) | domain-modeler | T0.5 |
| T5.4 | Domain: repository traits | domain-modeler | T5.2 |
| T5.5 | Service: `PaymentService` (create, reverse, auto-generate Recibo) | rust-developer | T5.4, T3.7 |
| T5.6 | Handlers: Axum routes for all payments endpoints | rust-developer | T5.5, T0.6, T0.7 |
| T5.7 | BDD: `features/payments/*.feature` — cash, transfer, reversal, Recibo auto-gen | bdd-scenario-writer | T5.2 |
| T5.8 | SQLx migration: payments schema tables | rust-developer | T5.2, T0.3 |
| T5.9 | Tests: unit (positive amount, period lock, reversal creates REVERSED entry) | test-engineer | T5.5 |
| T5.10 | Tests: BDD step definitions + integration tests | test-engineer | T5.6, T5.7 |
| T5.11 | API: OpenAPI contract for payments endpoints | api-contract-designer | T5.2 |

### T6 — Incomes/Outputs Module

| ID | Task | Subagent | Depends On |
|----|------|----------|------------|
| T6.1 | Domain: value objects (`FlowDirection`, `FlowSubType`, `IncomeOutputStatus`) | domain-modeler | T0.4 |
| T6.2 | Domain: entity (`IncomeOutput`), invariants (amount > 0, period lock, migration tags) | domain-modeler | T6.1 |
| T6.3 | Domain: error types (`IncomeOutputError`) | domain-modeler | T0.5 |
| T6.4 | Domain: repository traits | domain-modeler | T6.2 |
| T6.5 | Service: `IncomeOutputService` (create, list, filter, financial summaries) | rust-developer | T6.4 |
| T6.6 | Handlers: Axum routes for all incomes-outputs endpoints | rust-developer | T6.5, T0.6, T0.7 |
| T6.7 | BDD: `features/incomes_outputs/*.feature` — income types, output types, filtering, summaries | bdd-scenario-writer | T6.2 |
| T6.8 | SQLx migration: incomes-outputs schema tables | rust-developer | T6.2, T0.3 |
| T6.9 | Tests: unit (direction sign, period lock, migration tags) | test-engineer | T6.5 |
| T6.10 | Tests: BDD step definitions + integration tests | test-engineer | T6.6, T6.7 |
| T6.11 | API: OpenAPI contract for incomes-outputs endpoints | api-contract-designer | T6.2 |

### T7 — OpenAPI Merge

| ID | Task | Subagent | Depends On |
|----|------|----------|------------|
| T7.1 | Merge all per-module OpenAPI contracts into single `api/openapi.yaml` | api-contract-designer | T1.13, T2.12, T3.13, T4.16, T5.11, T6.11 |

### T8 — Legal Compliance Audit

| ID | Task | Subagent | Depends On |
|----|------|----------|------------|
| T8.1 | Validate domain models against CCC, CABA, ARCA norms | legal-compliance-checker | T1.2, T2.2, T3.2, T4.2, T5.2, T6.2 |
| T8.2 | Validate BDD scenarios cover all legal requirements | legal-compliance-checker | T1.9, T2.8, T3.9, T4.11, T5.7, T6.7 |

---

## 2. Dependency Graph

```
T0.2 (Docker)
  → T0.3 (Migrations)
  → T0.7 (Idempotency)

T0.1 (Cargo)
  → T0.4 (Common types)  ←───────────────┐
  → T0.8 (Telemetry)                       │
                                           │
T0.4 ──→ ALL domain modeling tasks ────────┤
                                           │
T0.5 (Errors) ──→ ALL error type tasks ────┤
                                           │
T0.6 (Auth) ──→ ALL handler tasks ────────┘
T0.7 (Idempotency) ──→ ALL handler tasks ──┘

Module internal chains (consorcio as example):
T1.1 → T1.2 → T1.3 → T1.4 → T1.5,T1.6,T1.7 → T1.8 → T1.11,T1.12
T1.2 → T1.9 (BDD, parallel with T1.3-T1.4)
T1.2 → T1.10 (Migration, parallel)
T1.2 → T1.13 (API contract, parallel)

Cross-module dependencies:
T3.7 (ReciboService) ← T5.5 (PaymentService auto-gen Recibo)
T2.2 (Expenses)       ← T4.5 (ProrrateoEngine reads expenses)
T5.2 (Payments)       ← T4.7 (LiquidacionService reads payments)
T1.2 (UnidadFuncional) ← T4.5 (ProrrateoEngine reads percentages)

Execution waves:
W1: T0.1 → T0.2, T0.4, T0.8
W2: T0.3, T0.5, (T0.6, T0.7 after T0.4)
W3: T0.9 + All module domain tasks (T1.1-T1.4, T2.1-T2.4, T3.1-T3.4, T4.1-T4.4, T5.1-T5.4, T6.1-T6.4) [parallel]
W4: Module services (T1.5-T1.7, T2.5-T2.6, T3.5-T3.7, T4.5-T4.9, T5.5, T6.5) [parallel by module]
W5: Module handlers (T1.8, T2.7, T3.8, T4.10, T5.6, T6.6) [parallel]
W6: BDD + Tests + API contracts (all parallel)
W7: T0.9 (router wiring, after all handlers), T7.1 (API merge)
W8: T8.1, T8.2 (legal compliance)
```

## 3. Subagent Assignments Summary

| Subagent | Tasks |
|----------|-------|
| **domain-modeler** | T0.4, T0.5, T1.1-T1.4, T2.1-T2.4, T3.1-T3.4, T4.1-T4.4, T5.1-T5.4, T6.1-T6.4 (19 tasks) |
| **rust-developer** | T0.1-T0.3, T0.6-T0.9, T1.5-T1.8, T1.10, T2.5-T2.7, T2.9, T3.5-T3.8, T3.10, T4.5-T4.10, T4.12, T5.5, T5.6, T5.8, T6.5, T6.6, T6.8 (33 tasks) |
| **bdd-scenario-writer** | T1.9, T2.8, T3.9, T4.11, T5.7, T6.7 (6 tasks) |
| **api-contract-designer** | T1.13, T2.12, T3.13, T4.16, T5.11, T6.11, T7.1 (7 tasks) |
| **test-engineer** | T1.11, T1.12, T2.10, T2.11, T3.11, T3.12, T4.13, T4.14, T4.15, T5.9, T5.10, T6.9, T6.10 (13 tasks) |
| **legal-compliance-checker** | T8.1, T8.2 (2 tasks) |

**Total: 80 tasks across 6 subagents**

## 4. Execution Strategy

1. **Wave 1-2 (Foundation)**: Serial execution. Everything depends on shared types and infrastructure.
2. **Wave 3 (Domain modeling)**: All 6 modules in parallel. Each module's domain tasks are serial within the module.
3. **Wave 4 (Services)**: Parallel by module. Debt module (T4.5-T4.9) is the critical path — most complex algorithm.
4. **Wave 5 (Handlers)**: Parallel by module.
5. **Wave 6 (Tests + BDD + API)**: Parallel across modules. Property-based tests for debt module are the highest-value tests.
6. **Wave 7 (Integration)**: Router wiring, API merge, end-to-end smoke test.
7. **Wave 8 (Legal compliance)**: Audit all artifacts before VALIDATION phase.

Each wave requires HITL gate approval before proceeding to the next wave.

---

*End of PLAN.*
