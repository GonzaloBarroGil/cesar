# CONSTITUTION — CESAR

> **CESAR**: Consorcio Expense & Service Administration Runtime
>
> Governance document. All downstream artifacts (SPEC, PLAN, TASKS, code) must conform.
>
> **Status: APPROVED (2026-06-21)**
> **Phase: COMPLETE. Next → SPEC.**

---

## 1. Project Identity

| | |
|---|---|
| **Codename** | CESAR |
| **Domain** | Argentine Horizontal Property management (CCC Arts. 2037-2072 + CABA regulations) |
| **Target Users** | Administrators of one or multiple consorcios |
| **Deployment** | Multi-tenant SaaS or self-hosted single-tenant |
| **License** | AGPLv3 (service) + MIT (shared libraries/schemas) |
| **Ecosystem** | `../cesar-orchestration/CONSTITUTION.md` — ecosystem-level governance |

---

## 2. Domain Boundaries

The system models the **consorcio** as a *persona jurídica* (CCC Art. 2044). Legal research supporting all modules is in `docs/research/`.

### Core Modules — Phase 1

| Module | Purpose | Key Legal Basis |
|--------|---------|-----------------|
| **consorcio** | Consorcio, Unidad Funcional, Propietario, Period, Reglamento config | CCC Arts. 2044, 2046, 2056, CABA Ley 941 |
| **expenses** | Expense input, Categories, Concepts, Providers | CCC Art. 2048, DI-1146/24 |
| **invoices** | ARCA-compliant billing documents (Factura A/B/C, NC/ND, Recibos) | RG 4290, RG 4291, RG 4004, RG 5762 |
| **debt** | Prorrateo engine, interest calculation, liquidación generation | CCC Arts. 2046, 2048, 2049, 2060 |
| **payments** | Payment registration, Recibo generation | CCC Art. 2067(d) |
| **incomes-outputs** | Catch-all for incomes (rents, services, insurance) and outputs (salary_temp, investment_temp, legal_temp) | Phase 1 bridge to Phase 2 modules |

### Deferred Modules — Phase 2

| Module | Legal Dependencies |
|--------|-------------------|
| **salary** | LCT 20.744, Ley 24.241 (SIPA), SUTERH CCT 589/10, AFIP F.931 |
| **investment** | Fixed-term, money market tracking |
| **legal** | Trials, plaintiff/defendant tracking |

---

## 3. Core Principles

### P1 — Spec First
No code before a validated SPEC artifact. Every module begins with: domain model → BDD scenarios → API contract → then implementation.

### P2 — BDD/TDD Woven
Each SPEC clause maps to BDD Gherkin scenarios. Each scenario maps to integration tests. Domain services have unit tests and property-based tests. Red-Green-Refactor at all layers.

### P3 — Immutable Audit
All financial records are append-only. Every write produces an immutable event. Cryptographic hash chain on financial entities. No UPDATE/DELETE on expenses, invoices, liquidaciones, payments. Only append + version + tombstone.

### P4 — Idempotency Everywhere
Every mutation endpoint accepts an `Idempotency-Key` header. Duplicate requests return the stored result without side effects. Idempotency store: Redis with TTL.

### P5 — Strict Typing
No unvalidated data crossing module boundaries. Domain types are source-of-truth. DTOs are derived and validated at the API boundary. ARCA invoice schemas structurally validated with JSON Schema.

### P6 — Open Telemetry
Every service emits traces, metrics, and structured logs. Observability is not optional.

### P7 — Open Source First
Every dependency must have an OSS-compatible license. Proprietary gateways (payment processors, ARCA web services) behind adapters that can be swapped.

### P8 — Subagent-Ready
Each bounded context is independently testable, documentable, and assignable to a subagent. No implicit cross-module coupling.

---

## 4. Architecture Decision Log

### ADR-001: Modular Monolith → Microservices Evolution
- **Decision**: Start as single deployable with domain modules separated at package level.
- **Split trigger**: Independent scaling needs, independent team, or different release cadence.
- **Rationale**: Avoids premature distribution costs while keeping boundaries clean. CCC compliance does not demand microservices.

### ADR-002: Database per Bounded Context (Logical)
- **Decision**: Single PostgreSQL 16 instance, separate schemas per bounded context.
- **Evolution**: Physical separation if any context demands independent scaling.
- **Rationale**: Schema-level separation enforces contract-based communication from day one.

### ADR-003: Event-Driven Inter-Context Communication
- **Decision**: Intra-context: direct service calls. Inter-context: domain events via transactional outbox → message broker (NATS).
- **Rationale**: Debt calculation needs expenses + payments from separate contexts. Eventual consistency with idempotent consumers.

### ADR-004: API-First with OpenAPI 3.1
- **Decision**: Every endpoint specified in OpenAPI 3.1 before implementation. JSON Schema for ARCA document structures. Generated TypeScript SDK for BDD step definitions.
- **Rationale**: Aligns with SDD. ARCA schemas are complex and require structural validation. OpenAPI enables contract testing.

### ADR-005: BDD with Gherkin + Integration Tests
- **Decision**: `.feature` files co-located with domain modules. Step definitions use the actual API (subcutaneous testing, no browser).
- **Rationale**: CCC legal requirements are behavioral: "Given a unit with percentage X, when period Y expenses are calculated, then the unit's debt should be Z."

### ADR-006: Ecosystem Governance Layer

- **Decision**: Acknowledge the CESAR ecosystem governance layer (`../cesar-orchestration/CONSTITUTION.md`) as the authority for cross-project sequencing, contract coordination, and cross-project quality gates. This constitution retains authority for all internal architecture, technology choices, and project-internal quality gates.
- **Rationale**: The ecosystem orchestrator coordinates work across cesar and cesar-web. Cross-project dependencies (API contract changes, backend readiness before frontend integration) require a neutral higher authority. This ADR documents the authority split: ecosystem for coordination, project for implementation.
- **Date**: 2026-07-13

---

## 5. Technology Stack

### Backend

| Component | Choice | Rationale |
|-----------|--------|-----------|
| **Runtime** | Rust 1.85+ | Compile-time type safety, no nulls, no data races, zero-cost abstractions. Financial calculation correctness is paramount — Rust eliminates entire classes of bugs at compile time. |
| **Web Framework** | Axum 0.8+ | Tower-based, async, excellent ergonomics, strong ecosystem |
| **Database Driver** | sqlx 0.8+ | Compile-time query checking, async, PostgreSQL-first |
| **Serialization** | serde + schemars | JSON + JSON Schema generation for ARCA validation |
| **Async Runtime** | Tokio | Industry standard |

### Data

| Component | Choice |
|-----------|--------|
| **Primary DB** | PostgreSQL 16 (per-module schemas, JSONB for dynamic ARCA fields) |
| **Cache** | Redis (idempotency keys, rate limiting, session store) |
| **Message Broker** | NATS (lightweight, at-least-once, ideal for event-driven intra-system) |
| **Migration** | sqlx migrate |

### Testing

| Layer | Tool |
|-------|------|
| **BDD** | `cucumber` crate (Gherkin runner) or `rstest` with custom step runner |
| **Unit/Integration** | `#[test]` + `rstest` (fixtures) + `reqwest` (API integration) |
| **Property-based** | `proptest` (for financial invariants: prorrateo sums, interest calculations, rounding) |
| **Contract** | `schemars` validate responses against OpenAPI schemas |

### Observability

| Component | Choice |
|-----------|--------|
| **Tracing** | OpenTelemetry (traces, metrics, logs) |
| **Export** | OTLP → Grafana Tempo + Prometheus + Loki |
| **Instrumentation** | `tracing` + `opentelemetry-rust` |

### Infrastructure

| Component | Choice |
|-----------|--------|
| **Container** | Distroless, multi-stage builds |
| **CI/CD** | GitHub Actions |
| **Config** | `dotenvy` + `config` crate (12-factor) |

### Why Rust?

Financial correctness is the hard problem in consorcio management. Prorrateo errors, interest miscalculation, rounding mistakes, and silent overflows generate lawsuits. Rust's type system forces exhaustive handling of every edge case at compile time — no null-pointer exceptions, no unhandled errors, no data races when processing concurrent liquidaciones. The same binary runs 1 consorcio or 10,000. The OSS ecosystem (MIT/Apache licensed) covers HTTP, DB, serialization, and cryptography.

---

## 6. Development Workflow (SDD + HITL Gates)

```
◉ HITL GATE
    │
    ▼
CONSTITUTION (this doc)
    │
    ▼
◉ HITL GATE — Approved
    │
    ▼
RESEARCH — legal-compliance subagents
    │
    ▼
◉ HITL GATE — Approved
    │
    ▼
SPEC per module
    ├── spec-author → docs/specs/<module>.md
    ├── domain-modeler → src/<module>/domain.rs
    ├── bdd-scenario-writer → features/<module>/*.feature
    └── api-contract-designer → api/openapi.yaml
    │
    ▼
◉ HITL GATE — Approved per module
    │
    ▼
PLAN
    ├── Task decomposition
    ├── Dependency graph
    └── Subagent assignment
    │
    ▼
◉ HITL GATE — Approved
    │
    ▼
TASKS (per task, subagent executes)
    ├── 1. Write failing BDD scenario
    ├── 2. Write failing TDD unit test
    ├── 3. Implement → green
    ├── 4. Refactor
    ├── 5. Integration test passes
    └── 6. Submit for validation
    │
    ▼
◉ HITL GATE — Approved per task group
    │
    ▼
VALIDATION
    ├── BDD scenario acceptance (all .features pass)
    ├── API contract compliance
    ├── Property-based testing for financial invariants
    ├── legal-compliance-checker report
    └── Load test (N units × M periods)
```

**Rule**: Every HITL gate is mandatory. No skipping, no fast-tracking. The gate must be explicitly acknowledged before proceeding.

---

## 7. Quality Gates

| Gate | Criteria |
|------|----------|
| **G1 — Type Safety** | Zero `unsafe` blocks without `// SAFETY:` comment + justification. Zero `any`-equivalent types crossing module boundaries. |
| **G2 — Test Coverage** | 100% of CCC-mandated business rules covered by BDD scenarios. 90%+ line coverage on domain services. Critical financial paths (prorrateo, interest, rounding) have property-based tests. |
| **G3 — Audit Trail** | Every financial write produces an immutable event. Cryptographic hash chain on expense, liquidación, and payment entities. |
| **G4 — Idempotency** | All mutation endpoints require `Idempotency-Key`. Duplicate requests return stored result without side effects. |
| **G5 — API Spec** | Every endpoint has a published OpenAPI spec. Production responses pass structural schema validation. |
| **G6 — Documentation** | Each module has a `SPEC.md`. Each aggregate root has documented invariants. Decision log is up to date. |
| **G7 — Open Source** | Dependency tree contains zero proprietary licenses. AGPLv3 + MIT dual licensing for all project code. |

---

## 8. Git Rules

| Operation | HITL-Only | AI-Allowed |
|---|---|---|
| `git status`, `git log`, `git diff`, `git show` | — | ✓ |
| `git commit`, `git reset`, `git revert`, `git rebase`, `git merge`, `git cherry-pick` | ✓ | ✗ |
| `git push`, `git fetch`, `git pull`, `git remote` | ✓ | ✗ |
| `git branch`, `git tag` | ✓ | ✗ |

---

## 9. Subagents

Defined in `.opencode/agents/`. Each owns a specific responsibility in the SDD pipeline:

| Agent | Role | Input | Output |
|-------|------|-------|--------|
| **constitution-architect** | Defines CONSTITUTION + ADRs | Problem + research | `docs/CONSTITUTION.md` |
| **spec-author** | Writes per-module SPEC | CONSTITUTION + legal research | `docs/specs/<module>.md` |
| **domain-modeler** | Rust domain types | SPEC + legal research | `src/<module>/domain.rs` |
| **bdd-scenario-writer** | Gherkin .feature files | SPEC + domain model | `features/<module>/*.feature` |
| **api-contract-designer** | OpenAPI 3.1 contracts | SPEC + domain model | `api/openapi.yaml` |
| **rust-developer** | Implementation in Rust/Axum | SPEC + domain + API | `src/<module>/*.rs` |
| **test-engineer** | Unit, integration, BDD, property tests | SPEC + BDD + code | Tests alongside source |
| **legal-compliance-checker** | Validates artifacts against Argentine law | Any artifact + research | Compliance report |

---

## 10. Ecosystem Governance

This project is part of the CESAR ecosystem, governed by `../cesar-orchestration/CONSTITUTION.md`.

### Authority

This constitution governs **how** cesar is built. The ecosystem constitution governs **what** gets built and **when** relative to cesar-web.

On matters of:
- **Sequencing** (which module/feature is worked on next): ecosystem constitution is authority
- **Contract changes** (modifications to `api/openapi.yaml`): ecosystem constitution is authority
- **Cross-project quality gates**: ecosystem constitution is authority
- **Internal architecture** (Rust patterns, crate structure, testing, tooling): this constitution is authority

### Ecosystem Artifacts

The orchestrator agent (defined in `../cesar-orchestration/.opencode/agents/orchestrator.md`) coordinates work across cesar and cesar-web. Project subagents (§9) receive delegated tasks from the orchestrator.

### Amendment Cascade

When the ecosystem constitution is amended, this constitution may require corresponding updates. Such amendments follow the normal amendment process via ADRs.

---

*End of CONSTITUTION.*
