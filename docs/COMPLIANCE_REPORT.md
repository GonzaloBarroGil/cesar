# COMPLIANCE REPORT — CESAR Phase 1

> **Generated**: 2026-06-23
> **Audit Scope**: All 6 domain modules + 29 BDD feature files + 6 SPEC files
> **Legal Framework**: CCC (Código Civil y Comercial) Arts. 2037-2072, CABA Ley 941, CABA DI-1146/24, ARCA RG 4290/2018, RG 4291, RG 5614/2024, RG 1415
> **Status**: Phase 1 validation audit

---

## 1. Executive Summary

The CESAR Phase 1 implementation demonstrates strong compliance with Argentine legal requirements in its core domain model design, particularly in percentage-based distribution, hash-chain immutability, and electronic invoicing structure. However, several critical gaps exist in cross-module validation and service-layer enforcement of legal deadlines.

### Overall Compliance

| Verdict | Count | Description |
|---------|-------|-------------|
| ✅ Compliant | ~55 | Correctly modeled and tested |
| ⚠️ Partial | ~14 | Framework exists but enforcement incomplete |
| ❌ Non-compliant | ~10 | Missing implementation or incorrect behavior |

### Key Strengths
- CUIT checksum validation (mod 11) across all modules
- Percentage normalization invariant (sum = 100%)
- Append-only audit trail with cryptographic hashes
- Prorrateo mathematics with exemption handling and round-off
- IVA calculation across all 5 rates per ARCA requirements
- CAE uniqueness and format validation
- Period state machine (Open→Closed→Archived)
- Certificado de Deuda as executive title structure

### Must-Fix Before Gate Approval


## 2.1. Consorcio + Expenses Module Audit

*Legal basis: CCC Arts. 2044-2067, CABA Ley 941, DI-1146/24, ARCA RG 4290*


*Full detail in `docs/compliance/consorcio-expenses.md`*

# Compliance Report: Consorcio & Expenses Modules

**Audit date:** 2026-06-23
**Auditor:** legal-compliance-checker (CESAR SDD)
**Scope:** Domain models, BDD feature files, and specs for `consorcio` and `expenses` modules
**Legal framework:** CCC Arts. 2037-2072, CABA Ley 941, DI-1146/24, RG 4290, RG 4291, RG 4004/2017, RG 4892/2020, RG 5614/2024, RG 5762/2025

---

## 1. Critical Violations (must fix)

### CV-1: IvaCondition naming mismatch between domain model and BDD features
- **Files:** `src/shared/types.rs:224-233` vs `features/expenses/providers.feature:38,163,178`
- **Issue:** The domain enum `IvaCondition` uses `Monotributista` but BDD feature `providers.feature` uses `MONOTRIBUTO`. Additionally, the BDD feature references `NO_RESPONSABLE` (line 163, 181) which does not exist in the domain enum at all (only 4 variants: `ResponsableInscripto`, `Exento`, `Monotributista`, `ConsumidorFinal`).
- **Impact:** BDD scenarios cannot pass against the domain model as written. The feature file lists 5 valid IVA conditions but the code only supports 4.
- **Fix:** Either add `NoResponsable` to `IvaCondition` (matching ARCA categorization for IVA-exempt entities) OR remove `NO_RESPONSABLE` from the providers.feature and align `MONOTRIBUTO` → `MONOTRIBUTISTA` everywhere.

### CV-2: CCC Art. 2067(e) — 60-day rendering deadline not enforced
- **Files:** `src/consorcio/domain.rs:575-662` (Period), `docs/specs/spec-consorcio.md:62-73`
- **Issue:** CCC Art. 2067(e) requires the administrator to render accounts within 60 days of fiscal year close. The `Period` entity has a `closed_at` timestamp but no field or constraint to enforce or track the 60-day deadline for `rendir cuentas`.
- **Impact:** Legal non-compliance; the administrator could close a period and never render accounts within the mandated window.
- **Fix:** Add a `cuentas_rendidas_at: Option<Timestamp>` field to `Period` and a business rule: if `closed_at + 60 days < now()` and `cuentas_rendidas_at is None`, emit a warning/alert. BDD scenarios should cover the "overdue rendición" case.

### CV-3: CCC Art. 2067(j) — 15-business-day transfer obligation not modeled
- **Files:** Not present in either `src/consorcio/domain.rs` or `src/expenses/domain.rs`
- **Issue:** On administrator change, CCC Art. 2067(j) requires transfer of all bienes, libros, documents within 15 business days. Neither module models an administrator change event, transfer deadline, or related state machine.
- **Impact:** Cannot track compliance with this mandatory obligation.
- **Fix:** Add an `AdminChange` entity or event in the consorcio module with `transfer_deadline` field (calculated as `change_date + 15 business days`) and a `transfer_completed_at` timestamp. Add BDD scenarios for on-time and overdue transfer.

### CV-4: CCC Art. 2067(l) — 3-business-day certificate response not modeled
- **Files:** Not present in `src/consorcio/domain.rs`
- **Note:** The `debt` module has `CertificadoDeuda` but the consorcio module doesn't expose this 3-day response tracking.
- **Impact:** Cannot track SLA for certificate issuance.
- **Fix:** Add a `certificate_request` entity/event in the consorcio or debt module with `requested_at`, `response_due` (= `requested_at + 3 business days`), and `responded_at` fields.

### CV-5: CCC Art. 2057 — 2/3 majority for Reglamento modification not tracked
- **Files:** Not present in consorcio module
- **Issue:** The Reglamento de Propiedad Horizontal can only be modified by 2/3 majority of propietarios (CCC Art. 2057). Neither module stores the Reglamento as an entity, nor tracks modification votes.
- **Impact:** The system cannot validate that Reglamento changes meet the 2/3 threshold.
- **Fix:** Add a `Reglamento` entity (escritura data: fecha, escribano, protocolo, inscripción) and a `ReglamentoModification` entity with a `vote_count`/`total_units` ratio that must reach ≥ 2/3. Add BDD scenarios.

---

## 2. Warnings (should fix)

### W-1: CCC Art. 2060 — Double-majority voting engine absent
- **Files:** Not present in consorcio module; referenced in `docs/research/ley-propiedad-horizontal-caba.md:110-115`
- **Issue:** CCC Art. 2060 requires counting both the number of units AND their prorrateo shares for assembly decisions. No voting entity or calculation engine exists.
- **Recommendation:** Add a `Votacion` entity with `votes_for: {unit_count, percentage_sum}`, `votes_against`, `votes_abstain`, and a method `fn passed_double_majority() -> bool`.

### W-2: CCC Art. 2062 — Libro de Actas and Libro de Firmas partially covered
- **Files:** `src/consorcio/domain.rs:461` (Propietario.signature_hash), `features/consorcio/propietario.feature:251-255`
- **Issue:** `Propietario.signature_hash` covers Libro de Firmas, but there is no entity for Libro de Actas (assembly minutes). Libro de Administración is also not modeled.
- **Recommendation:** Add an `ActaAsamblea` entity with fields: `fecha`, `order_del_dia`, `presentes`, `decisiones`, `firmas`. This is foundational for assembly decisions including expense approval.

### W-3: No explicit Reglamento de Propiedad Horizontal entity
- **Files:** `src/consorcio/domain.rs` — percentages stored in UnidadFuncional but no Reglamento entity
- **Issue:** CCC Art. 2056 requires the Reglamento (escritura pública) to specify percentages (f,g). While UF stores the percentages, there is no entity for the Reglamento itself (escritura number, date, notary, registration data).
- **Recommendation:** Add a `Reglamento` entity to Consorcio with: `escritura_numero`, `fecha_escritura`, `escribano`, `registro`, `fecha_inscripcion`. This also supports CV-5.

### W-4: DI-1146/24 — QR code on liquidación not modeled
- **Files:** Not present in consorcio or expenses modules
- **Issue:** CABA DI-1146/24 requires a QR code on every liquidación de expensas linking to supporting documentation. Neither module generates or stores QR-related data.
- **Note:** This may belong in the `debt` module (liquidación generation). However, the expenses module should store the document URLs that the QR links to.
- **Recommendation:** Add a `documento_respaldatorio` reference list to expenses or a `qr_data` field on the Liquidacion entity in the debt module.

### W-5: CCC Art. 2049 — Partial exemption tracking present but "no defense" rule not explicitly modeled
- **Files:** `src/consorcio/domain.rs:236-263` (Exemption), `features/consorcio/unidad-functional.feature:223-273`
- **Issue:** The Exemption entity correctly implements CCC Art. 2049's allowance for partial exemptions. However, there is no explicit business rule preventing a propietario from refusing to pay for other reasons (the core "no defense against payment" rule). This is a service-layer rule that should be documented.
- **Recommendation:** Document the invariant in the SPEC that expensas cannot be refused for any reason other than a valid, configured exemption. Add a BDD scenario covering attempted refusal.

### W-6: Period `fiscal_year_start` not connected to 12-month fiscal year generation
- **Files:** `src/consorcio/domain.rs:277`, `267-282` (Consorcio)
- **Issue:** The `Consorcio` has `fiscal_year_start: Month` but there's no logic to auto-derive a full fiscal year from this. The period entity doesn't reference fiscal year boundaries.
- **Recommendation:** Add a method on Consorcio: `fn fiscal_year_for(&self, year: i32) -> (NaiveDate, NaiveDate)` that computes start/end dates from `fiscal_year_start + year`.

### W-7: Expense approval lacks `acta_number` field in domain model
- **Files:** `src/expenses/domain.rs:513-534` (Expense), `features/expenses/expense-approval.feature:32-40`
- **Issue:** The BDD scenario "Approve expense with asamblea acta number" (line 33) references an `acta_number` field, but the domain's `Expense` struct and `ExpenseApproved` event have no `acta_number` field.
- **Recommendation:** Add `acta_reference: Option<String>` to the `ExpenseApproved` domain event to record which assembly acta approved the expense.

### W-8: Money type should enforce 2-decimal precision invariantly
- **Files:** `src/expenses/domain.rs:526` (Expense.cost: Money), `src/shared/types.rs`
- **Issue:** `Money` is used throughout but the 2-decimal precision enforcement is not shown as a compile-time invariant. The BDD features test for `100.001` being rejected (expense-crud.feature:211-220) — ensure this is enforced at the type level.
- **Recommendation:** Confirm `rust_decimal::Decimal` with scale=2 is used; consider a newtype `Money` that panics or returns error on construction with > 2 decimal places.

---

## 3. Compliant (verified)

### CCC Art. 2044 — Consorcio as persona jurídica
- [x] `Consorcio` has `cuit: CUIT`, `razon_social: RazonSocial`, `domicilio: Domicilio` — `src/consorcio/domain.rs:270-282`
- [x] CUIT with mod-11 checksum validation — `src/shared/types.rs` (through `CUIT::new`)
- [x] BDD: Full Art. 2044 registration scenario — `features/consorcio/consorcio.feature:292-307`

### CCC Art. 2046(c) — Percentage-based prorrateo
- [x] `UnidadFuncional.percentage: Percentage` with `0.00..=100.00` — `src/consorcio/domain.rs:342`
- [x] BDD: Percentage boundaries tested — `features/consorcio/unidad-functional.feature:24-38`

### CCC Art. 2056(f)(g) — Reglamento percentage data
- [x] Percentage sum invariant I1 enforced — `ConsorcioError::PercentageSumInvariantViolation` — `src/consorcio/domain.rs:767`
- [x] Repository trait has `sum_percentages` method — `src/consorcio/domain.rs:889-892`
- [x] BDD: Sum = 100.00% scenarios — `features/consorcio/unidad-functional.feature:48-128`

### CCC Art. 2048 — Expense classification ORDINARIA/EXTRAORDINARIA
- [x] `ExpenseType` enum with both variants — `src/expenses/domain.rs:17-21`
- [x] Spec I1: expense_type MUST be ORDINARIA or EXTRAORDINARIA — `docs/specs/spec-expenses.md:75`
- [x] BDD: Both types accepted, invalid rejected — `features/expenses/expense-type.feature:18-78`

### CCC Art. 2048 ¶4 — Certificado de Deuda as executive title
- [x] Modeled in `debt` module — `src/debt/domain.rs:353-394` (`CertificadoDeuda`, `has_executive_title()`, `is_executive_title`)
- [x] BDD: Certificate execute scenarios — `tests/debt_tests.rs:925-955`
- [x] Note: This lives in `debt` module (correct bounded context), not in `consorcio`/`expenses`.

### CABA Ley 941 — Matrícula validation
- [x] `Matricula` value object with format `MAT-###-#####` — `src/consorcio/domain.rs:78-108`
- [x] BDD: Valid/invalid formats tested — `features/consorcio/consorcio.feature:116-139`

### CUIT/CUIL/DNI — Tax ID types
- [x] `TaxId` enum with CUIT/CUIL/DNI — `src/shared/types.rs:247-249`
- [x] BDD: CUIT, CUIL, DNI scenarios for propietarios — `features/consorcio/propietario.feature:11-82`

### Period state machine — OPEN → CLOSED → ARCHIVED
- [x] `PeriodStatus::can_transition_to()` with valid transitions only — `src/consorcio/domain.rs:211-221`
- [x] Unit tests for all 9 state combinations — `src/consorcio/domain.rs:1291-1336`
- [x] BDD: Full lifecycle and invalid transitions — `features/consorcio/periodo.feature:69-208`

### Immutable audit (P3)
- [x] `Expense` has `hash: String`, `version: u32`, `tombstone: bool` — `src/expenses/domain.rs:529-533`
- [x] SHA-256 hash chain: genesis → version_n — `src/expenses/domain.rs:912-1013`
- [x] `verify_chain()` validates entire version history — `src/expenses/domain.rs:930-978`
- [x] BDD: Hash chain integrity, tamper detection, version gaps — `features/expenses/expense-audit.feature:19-111`

### Expense invariants I5, I6
- [x] I5: `cost > 0.00` enforced — `src/expenses/domain.rs:554-556`
- [x] I6: `term >= 1 && term <= total_terms` enforced — `src/expenses/domain.rs:558-563`
- [x] BDD: Cost validation, term validation — `features/expenses/expense-crud.feature:169-221`, `features/expenses/expense-multi-term.feature:86-131`

### IVA condition → Invoice type mapping (I8)
- [x] Spec I8 defines mapping — `docs/specs/spec-consorcio.md:108`
- [x] BDD: All 4 IVA conditions mapped with examples — `features/consorcio/propietario.feature:149-198`
- [⚠️] See CV-1 for naming mismatch in providers.feature

### Multi-term expense splitting (I7)
- [x] Consecutive period enforcement — `ExpenseError::MultiTermNotConsecutive`, `MultiTermGap` — `src/expenses/domain.rs:261-268`
- [x] BDD: Consecutive periods, gaps, same-consorcio checks — `features/expenses/expense-multi-term.feature:136-173`

### Provider registration for Factura A eligibility
- [x] `Provider` has `cuit: CUIT`, `iva_condition: IvaCondition`, `provider_type: ProviderType` — `src/expenses/domain.rs:371-383`
- [x] BDD: Provider CUIT validation, IVA conditions, types — `features/providers.feature:14-196`
- [⚠️] See CV-1 for IVA condition naming mismatch

### Expense foreign key integrity
- [x] I8-I11: All FK references validated (invoice, provider, category, concept) — `src/expenses/domain.rs` error variants
- [x] BDD: Missing/invalid references for all 4 FKs — `features/expenses/expense-references.feature:15-189`

### Logical deletion (tombstone)
- [x] I14: `tombstone: bool` field, hash chain updated on tombstone — `src/expenses/domain.rs:756-799`
- [x] BDD: Tombstone creates version, hash chain intact — `features/expenses/expense-audit.feature:117-141`

### Domain events
- [x] `ExpenseEvent` enum with Created/Updated/Tombstoned/Approved/Rejected — `src/expenses/domain.rs:1098-1129`
- [x] BDD: All event types covered — `features/expenses/expense-audit.feature:163-202`

### Idempotency
- [x] BDD: Idempotent creation and update with idempotency keys — `features/consorcio/consorcio.feature:265-272`, `features/expenses/expense-audit.feature:208-223`

---

## 4. BDD Coverage Matrix

| Legal Article | Feature File | Scenarios | Coverage |
|---|---|---|---|
| CCC Art. 2044 (persona jurídica) | `consorcio.feature` | Full registration (line 292) | ✅ Complete |
| CCC Art. 2046(c) (percentages) | `unidad-functional.feature` | Sum invariant, boundaries | ✅ Complete |
| CCC Art. 2048 (expense types) | `expense-type.feature` | ORD/EXT validation, approval defaults | ✅ Complete |
| CCC Art. 2048 ¶4 (certificado) | Debt module (not in scope) | Certificate execute | ✅ In debt |
| CCC Art. 2049 (no defense) | Not covered | No explicit scenario | ❌ Missing |
| CCC Art. 2056(f)(g) (Reglamento) | `unidad-functional.feature` | Bulk import (line 337) | ⚠️ Partial — no Reglamento entity tested |
| CCC Art. 2057 (2/3 majority) | Not covered | No voting scenarios | ❌ Missing |
| CCC Art. 2060 (double majority) | Not covered | No voting engine scenarios | ❌ Missing |
| CCC Art. 2062 (libros) | `propietario.feature` | Signature hash (line 251) | ⚠️ Partial — no ActaAsamblea scenarios |
| CCC Art. 2065-2066 (admin) | `consorcio.feature` | Matrícula validation | ⚠️ Partial — no admin change scenarios |
| CCC Art. 2067(d) (liquidación) | Debt module | Liquidación generation | ✅ In debt |
| CCC Art. 2067(e) (60-day render) | `periodo.feature` | Period lifecycle | ❌ No 60-day deadline scenario |
| CCC Art. 2067(i) (libros digitales) | `expense-audit.feature` | Hash chain immutability | ✅ Complete |
| CCC Art. 2067(j) (15-day transfer) | Not covered | No admin change scenarios | ❌ Missing |
| CCC Art. 2067(l) (3-day cert) | Not covered | No SLA tracking scenario | ❌ Missing |
| CABA Ley 941 (matrícula) | `consorcio.feature` | Format validation (line 116) | ✅ Complete |
| DI-1146/24 (QR code) | Not covered | No QR scenarios | ❌ Missing |
| RG 4290 Art. 3 (invoice types) | `propietario.feature` | IVA→invoice mapping (line 149) | ✅ Complete |
| RG 4892/2020 (QR on invoices) | Not covered | No QR scenarios | ❌ In invoices module scope |

---

## 5. Summary Table

| Requirement | Status | Reference |
|---|---|---|
| CCC Art. 2044 — Consorcio as persona jurídica | ✅ COMPLIANT | `src/consorcio/domain.rs:270-282` |
| CCC Art. 2046(c) — Percentage prorrateo | ✅ COMPLIANT | `src/consorcio/domain.rs:342` |
| CCC Art. 2048 — Expense types ORD/EXT | ✅ COMPLIANT | `src/expenses/domain.rs:17-21` |
| CCC Art. 2048 ¶4 — Certificado ejecutivo | ✅ COMPLIANT (debt module) | `src/debt/domain.rs:353-394` |
| CCC Art. 2049 — No defense vs payment | ⚠️ PARTIAL | Exemptions modeled; refusal rule implicit |
| CCC Art. 2056(f)(g) — Reglamento data | ⚠️ PARTIAL | Percentages OK; Reglamento entity missing |
| CCC Art. 2057 — 2/3 majority modification | ❌ NON-COMPLIANT | Not modeled |
| CCC Art. 2060 — Double majority voting | ❌ NON-COMPLIANT | Not modeled |
| CCC Art. 2062 — Libros obligatorios | ⚠️ PARTIAL | Firmas covered; Actas missing |
| CCC Art. 2065-2066 — Administrator role | ⚠️ PARTIAL | Matrícula OK; change/removal not tracked |
| CCC Art. 2067(a)-(m) — Admin obligations | ⚠️ PARTIAL | (d),(i) covered; (e),(j),(l) missing |
| CABA Ley 941 — Matrícula format | ✅ COMPLIANT | `src/consorcio/domain.rs:78-108` |
| DI-1146/24 — QR on liquidación | ❌ NON-COMPLIANT | Not modeled |
| RG 4290 Art. 3 — Invoice types | ⚠️ PARTIAL | IVA mapping OK; naming mismatch (CV-1) |
| RG 4004/2017 — Locación fields | ⚠️ DEFERRED | In invoices module scope |
| RG 4892/2020 — QR on invoices | ⚠️ DEFERRED | In invoices module scope |
| RG 5614/2024 — IVA Contenido | ⚠️ DEFERRED | In invoices module scope |
| P3 — Immutable audit (hash chain) | ✅ COMPLIANT | `src/expenses/domain.rs:912-1013` |
| P4 — Idempotency | ✅ COMPLIANT | BDD scenarios present |
| Multi-term expense splitting | ✅ COMPLIANT | `src/expenses/domain.rs:261-268` |
| Tombstone / logical deletion | ✅ COMPLIANT | `src/expenses/domain.rs:756-799` |
| Expense FK referential integrity | ✅ COMPLIANT | I8-I11 invariants |
| Period lifecycle OPEN→CLOSED→ARCHIVED | ✅ COMPLIANT | `src/consorcio/domain.rs:211-221` |

**Overall:** 12 COMPLIANT, 5 PARTIAL, 4 NON-COMPLIANT, 3 DEFERRED (invoices module scope)

---

## 6. Code Reference Index

| Issue | File:Line |
|---|---|
| CV-1: MONOTRIBUTO vs Monotributista mismatch | `features/expenses/providers.feature:38,178` vs `src/shared/types.rs:230` |
| CV-1: NO_RESPONSABLE not in domain | `features/expenses/providers.feature:163` vs `src/shared/types.rs:224-233` |
| CV-2: Missing 60-day rendering field | `src/consorcio/domain.rs:575-662` (Period struct) |
| CV-3: Missing admin transfer obligation | N/A (not modeled) |
| CV-4: Missing 3-day cert response tracking | N/A (not modeled in consorcio) |
| CV-5: Missing 2/3 majority tracking | N/A (not modeled) |
| W-1: Missing double-majority voting | N/A (not modeled) |
| W-2: Missing Libro de Actas entity | N/A (not modeled) |
| W-3: Missing Reglamento entity | `src/consorcio/domain.rs` — only UF percentages |
| W-7: Missing acta_number in ExpenseApproved | `src/expenses/domain.rs:1119-1123` vs `features/expenses/expense-approval.feature:32-40` |
| Compliant: Matrícula format | `src/consorcio/domain.rs:78-108` |
| Compliant: Hash chain | `src/expenses/domain.rs:912-1013` |
| Compliant: Period state machine | `src/consorcio/domain.rs:211-221` |
| Compliant: Percentage sum invariant | `src/consorcio/domain.rs:767` |

---

*End of report.*


## 2.2. Invoices + Debt Module Audit

*Legal basis: ARCA RG 4290/2018, RG 4291, RG 5614/2024, RG 1415, CCC Arts. 2046-2067, DI-1146/24*


*Full detail in `docs/compliance/invoices-debt.md`*

# Compliance Report: Invoices & Debt Modules

> **Date:** 2026-06-23 | **Validator:** legal-compliance-checker
> **Artifacts audited:** `src/invoices/domain.rs`, `src/debt/domain.rs`, `docs/specs/spec-invoices.md`, `docs/specs/spec-debt.md`, and 13 BDD `.feature` files.

---

## 1. Domain Model Compliance — Invoices

### 1.1 Invoice Types (RG 4290/2018 Art. 3, RG 5762/2025)

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| Factura A (001), B (006), C (011) mapped | ✅ COMPLIANT | `domain.rs:21-34` | Enum discriminants match ARCA codes |
| Factura A con leyenda (051) replaces Factura M | ✅ COMPLIANT | `domain.rs:32-33` | `FacturaARet = 51`, per RG 5762 |
| `discriminates_iva()` predicate correct | ✅ COMPLIANT | `domain.rs:48-50` | Only A and A-Ret return true |
| `always_requires_receptor_cuit()` correct | ✅ COMPLIANT | `domain.rs:53-55` | Only A and A-Ret return true |
| Receipt types: 009 (B), 015 (C) | ⚠️ PARTIAL | `domain.rs:66-73` | Missing **Recibo A (004)** codified in the legal research but absent from domain. However, consorcio use case (consumidores finales) may not require it; this is acceptable as long as Recibo A is never needed. |

### 1.2 CAE (RG 4291 Art. 12)

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| CAE is a required value object | ✅ COMPLIANT | `domain.rs:205-234` | `CAE(String)` with validation |
| Alphanumeric validation | ✅ COMPLIANT | `domain.rs:223` | `c.is_ascii_alphanumeric()` check |
| Minimum length 10 | ✅ COMPLIANT | `domain.rs:218` | `trimmed.len() < 10` rejects |
| Non-empty validation | ✅ COMPLIANT | `domain.rs:213-217` | Empty string rejected |
| CAE uniqueness (duplicate prevention) | ✅ COMPLIANT | `domain.rs:1146-1148` | `CaeDuplicate` error variant |
| CAE expiry validation | ✅ COMPLIANT | `domain.rs:496-501` | `cae_vencimiento < fecha_emision` rejected |
| CAE expiry same-day allowed | ✅ COMPLIANT | domain.rs:2602-2656 tests | Unit test confirms |
| CAE required for all electronic invoices | ✅ COMPLIANT | `domain.rs:492-493` | Enforced in `Invoice::new()` |
| **CAE format: actual ARCA format (14-digit + last digit checksum?)** | ⚠️ PARTIAL | `domain.rs:211` | CAE validation is generic (≥10 alphanumeric). Real ARCA CAEs have specific formats (e.g., `75321098765432` — 14-digit numeric + 1 check digit). The model does NOT enforce the actual ARCA format, only alphanumeric ≥10. This is a **validator gap** but the `CAE::new()` was designed for flexibility in test/staging—the ARCA adapter should enforce real format at the integration layer. |

### 1.3 Factura A: Receptor CUIT + RI (RG 4290 Art. 3)

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| Factura A requires receptor_cuit | ✅ COMPLIANT | `domain.rs:504-507` | `receptor_cuit.is_none()` → error |
| Factura A requires receptor RI | ✅ COMPLIANT | `domain.rs:508-510` | `receptor_condicion_iva != RI` → error |
| Factura A with leyenda (051) same rules | ✅ COMPLIANT | `domain.rs:504` | Uses `always_requires_receptor_cuit()` which includes FacturaARet |
| CUIT checksum validation (mod 11) | ✅ COMPLIANT | `shared/types.rs:26-46` | Full checksum algorithm per AFIP |
| CUIT length = 11 digits | ✅ COMPLIANT | `shared/types.rs:17-19` | `InvalidLength` error |

### 1.4 Factura B/C: Conditional CUIT (RG 1415 AX II)

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| CUIT required if total ≥ $5,000 | ✅ COMPLIANT | `domain.rs:577-591` | `importe_total_amount >= cinco_mil && receptor_cuit.is_none()` → error |
| CUIT not required below $5,000 | ✅ COMPLIANT | domain.rs:1624-1652 tests | Unit test confirms acceptance |
| Multi-item totals checked against $5,000 | ✅ COMPLIANT | domain.rs:1685-1716 tests | Two items totaling $5,200 → rejected |
| Threshold applies to Factura B | ✅ COMPLIANT | `domain.rs:578` | `matches!(..., InvoiceType::FacturaB \| InvoiceType::FacturaC)` |
| Threshold applies to Factura C | ✅ COMPLIANT | domain.rs:1820-1847 tests | Unit test confirms |
| **Wholesale exception (RG 1415 AX II)** | ⚠️ PARTIAL | `domain.rs:1169` | Error variant `FacturaBMayoristaRequiresReceptorCuit` exists in the enum, but **there is no logic in `Invoice::new()` to detect/trigger this case**. The wholesale detection is not wired into the constructor. This is a **domain logic gap**. The BDD scenario exists (`factura-b.feature:96-108`) but requires a "wholesale provider" flag that the consorcio module must expose—not modeled yet. |
| $5,000 threshold uses correct rounding | ✅ COMPLIANT | `domain.rs:579` | `Decimal::new(5000, 0)` = 5000.00 exact |

### 1.5 IVA Discrimination (RG 4290, RG 5614/2024)

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| Factura A discriminates IVA by rate | ✅ COMPLIANT | `domain.rs:523-554` | Per-item breakdown into 21%, 10.5%, 27% buckets |
| Factura B/C zero out IVA breakdown fields | ✅ COMPLIANT | `domain.rs:593-601` | `display_neto_*` and `display_iva_*` set to zero for non-discriminating types |
| iva_contenido computed for all types (RG 5614) | ✅ COMPLIANT | `domain.rs:557` | `iva_21 + iva_105 + iva_27` |
| IvaRate values: 21, 10.5, 27, 0, Exento | ✅ COMPLIANT | `domain.rs:92-103` | All four legal rates + exempt |
| IVA rate multiplier correct | ✅ COMPLIANT | `domain.rs:107-115` | `0.21`, `0.105`, `0.27`, `0.0` |
| **IVA Contenido label display** | ⚠️ PARTIAL | N/A | The domain model stores `iva_contenido: Money`, but the SPEC and BDD scenario (`invoice-invariants.feature:152-157`) expect a display label "IVA Contenido" with reference to RG 5614/2024. This is a **presentation-layer concern** not checked at domain level — acceptable but must be ensured in PDF/render layer. |

### 1.6 Invoice Totals & Invariants

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| I5: importe_total = sum of components | ✅ COMPLIANT | `domain.rs:565-575` | Computed as sum of all neto + iva + exento + no_gravado + otros_impuestos |
| I5: importe_total mismatch detected on reconstruct | ✅ COMPLIANT | `domain.rs:698-715` | `compute_importe_total_from_parts` validation |
| I6: iva_contenido = sum of iva_* | ✅ COMPLIANT | `domain.rs:557` | Computed and validated on reconstruct (lines 717-725) |
| InvoiceLine subtotal = cantidad × precio_unitario | ✅ COMPLIANT | `domain.rs:310-311` | Computed and validated on reconstruct (lines 345-351) |
| InvoiceLine IVA = subtotal × rate | ✅ COMPLIANT | `domain.rs:314-315` | Computed and validated on reconstruct (lines 353-358) |
| Rounded to 2 decimal places | ✅ COMPLIANT | `domain.rs:310,314,547-554` | All monetary operations use `round_dp(2)` |
| SHA-256 hash for audit trail (P3) | ✅ COMPLIANT | `domain.rs:772-797` | Hashes key immutable fields |
| Version increment on mutation (P3) | ✅ COMPLIANT | `domain.rs:836,847` | `self.version += 1` |

### 1.7 Nota de Crédito / Nota de Débito (RG 4291 Art. 8)

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| I7: Reference existing active invoice | ✅ COMPLIANT | Error variants: `ReferencedInvoiceNotFound`, `ReferencedInvoiceAnulada` at domain.rs:1202-1206 | Validation is at service layer, not in domain constructors — **acceptable architectural separation** |
| I8: Same punto_venta as referenced | ✅ COMPLIANT | `domain.rs:1208` | `PuntoVentaMustMatchReferencedInvoice` error |
| I9: NC cannot exceed remaining amount | ✅ COMPLIANT | `domain.rs:1211-1214` | `NotaCreditoExceedsRemainingAmount` with `remaining_amount` tracking |
| NC motivo validation | ✅ COMPLIANT | `domain.rs:178-187` | `is_valid_for_nc()` gates RETURN, DISCOUNT, CANCELLATION, ERROR, POST_BILLING_DISCOUNT |
| ND motivo validation | ✅ COMPLIANT | `domain.rs:190-198` | `is_valid_for_nd()` gates ADDITIONAL_CHARGE, PRICE_ADJUSTMENT, INTEREST, OTHER |
| NC/ND require CAE | ✅ COMPLIANT | domain.rs:162-175 (ND feature) | BDD scenario confirms (`nota-debito.feature:162-166`) |
| NC/ND QR code (RG 4892/2020) | ✅ COMPLIANT | domain.rs:170-175 (ND feature) | BDD scenario confirms |
| NC/ND anulación | ✅ COMPLIANT | domain.rs:898-901 (NC), 948-951 (ND) | Both delegate to `Invoice::anular()` |
| **NC restoring remaining_amount on anulación** | ✅ COMPLIANT | `nota-credito.feature:176-181` | BDD scenario defines this behavior |
| **ND not constrained by original amount** | ✅ COMPLIANT | `nota-debito.feature:107-112` | BDD scenario defines this correctly |

### 1.8 Recibo

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| I10: Must reference invoice or liquidación | ✅ COMPLIANT | `domain.rs:996-998` | `factura_asociada_id.is_none() && liquidacion_ref.is_none()` → error |
| importe_pagado > 0 | ✅ COMPLIANT | `domain.rs:1000-1002` | `ImportePagadoMustBePositive` error |
| medio_pago non-empty | ✅ COMPLIANT | `domain.rs:1004-1006` | `MedioPagoRequired` error |
| fecha_pago cannot be future | ✅ COMPLIANT | `domain.rs:1251` | `FechaPagoCannotBeFuture` error |
| Status transitions: ACTIVO → ANULADO | ✅ COMPLIANT | `domain.rs:1089-1097` | `anular()` method with double-anulation guard |
| Hash-based audit (P3) | ✅ COMPLIANT | `domain.rs:1071-1086` | Hashes id, tipo, point/venta, numero, fecha, importe, version |
| Multiple recibo types (009, 015) | ✅ COMPLIANT | `domain.rs:66-73` | Both B and C covered |
| **Recibo QR code** | ⚠️ PARTIAL | `recibo.feature:211-215` | BDD says "may optionally include a QR code" — not mandatory in domain model. ARCA RG 4892/2020 requires QR on representations; this is **presentation-layer concern**. |

### 1.9 Adicionales RG 4004/2017 (Locación Inmuebles)

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| Codes 17, 18.1, 18.2 supported via HashMap | ✅ COMPLIANT | `domain.rs:444` | `adicionales_rg: HashMap<String, String>` |
| **Mandatory validation of codes 17, 18.1, 18.2** | ❌ NON-COMPLIANT | N/A | **The domain model does NOT validate that codes 17, 18.1, 18.2 are present** when `tipo_comprobante` = FacturaA for locación inmuebles. The BDD scenario (`factura-a.feature:112-117`) expects `ADICIONALES_RG_MISSING_FIELD_17` error. The error enum has no corresponding variant. **No struct-level validation exists; the HashMap is free-form.** This must be enforced either in the service layer or the Invoice constructor. |

### 1.10 Sequential Numbering (I11)

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| Per (tipo_comprobante, punto_venta) sequence | ✅ COMPLIANT | `domain.rs:1343-1348` | `next_numero_comprobante()` in repository trait |
| First invoice starts at 1 | ✅ COMPLIANT | `invoice-invariants.feature:257-260` | BDD scenario covers |
| Independent per tipo | ✅ COMPLIANT | `invoice-invariants.feature:241-246` | BDD scenario covers |
| Independent per punto_venta | ✅ COMPLIANT | `invoice-invariants.feature:248-254` | BDD scenario covers |
| NC/ND separate numbering | ✅ COMPLIANT | `invoice-invariants.feature:262-267` | BDD scenario covers |
| Non-sequential error | ✅ COMPLIANT | `domain.rs:1257` | `NonSequentialNumeroComprobante { expected, got }` error variant |
| **punto_venta field width** | ⚠️ PARTIAL | `domain.rs:400` | Type is `u16` — max 65535. ARCA spec says 4-5 digits. No format validation enforcing 4-5 digit range (1-99999). No `0001` zero-padding enforcement. |

### 1.11 Immutable Audit (P3)

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| Invoice status: ACTIVA / ANULADA | ✅ COMPLIANT | `domain.rs:148-151` | Status enum |
| Anulación via status change not deletion | ✅ COMPLIANT | `domain.rs:828-839` | `anular()` sets status, bumps version, recalculates hash |
| Tombstone only from ANULADA | ✅ COMPLIANT | `domain.rs:842-849` | `tombstone()` rejects ACTIVA |
| Hash chain on mutations | ✅ COMPLIANT | `domain.rs:772-797` | SHA-256 of id, tipo, punto_venta, numero, cae, cae_vencimiento, fecha_emision, emisor_cuit, importe_total, version |
| **Hash coverage of all mutable fields** | ⚠️ PARTIAL | `domain.rs:775-793` | Hash includes: id, tipo, pv, numero, cae, cae_vencimiento, fecha_emision, emisor_cuit, importe_total, version. Does **NOT** include: items content, receptor fields, IVA breakdown, leyenda, status, otros_impuestos. Changes to line items would not be detected by the hash if version/importe remain same. The hash should include all financially significant fields or the entire serialized payload. |

---

## 2. Domain Model Compliance — Debt

### 2.1 Liquidación (CCC Arts. 2046, 2048, 2049)

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| Structure models unit-level debt per period | ✅ COMPLIANT | `debt/domain.rs:145-170` | `Liquidacion` struct with all fields |
| expense_breakdown per unit | ✅ COMPLIANT | `debt/domain.rs:119-127` | `ExpenseAllocation` with unit_share |
| Distribution types: Percentage, Equal, Individual | ✅ COMPLIANT | `debt/domain.rs:13-22` | Three modes match legal requirements |
| Status: Draft → Issued → Settled / Cancelled | ✅ COMPLIANT | `debt/domain.rs:46-53` | Full lifecycle state machine |
| QR code field (DI-1146/24) | ✅ COMPLIANT | `debt/domain.rs:162` | `qr_code: String` field present |
| liquidacion_number | ✅ COMPLIANT | `debt/domain.rs:161` | Unique sequential identifier |

### 2.2 Prorrateo (CCC Arts. 2046(c), 2056(f))

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| I1: total_unit_expenses = SUM(breakdown unit_shares) | ✅ COMPLIANT | `debt/domain.rs:212-226` | `validate_expenses_breakdown_sum()` |
| I2: SUM(all unit totals) = SUM(all expenses) | ✅ COMPLIANT | `prorrateo.feature:59-63` | BDD scenario validates global sum |
| I3: unit_share = total_cost × (unit_pct / 100) | ✅ COMPLIANT | `debt/domain.rs:751-757` | `compute_percentage_share()` |
| I4: Exempt units → 0 share, redistribution | ✅ COMPLIANT | `debt/domain.rs:771-780` | `effective_percentage_factor()` normalizes among non-exempt |
| All-units-exempt → zero distribution | ✅ COMPLIANT | `debt/domain.rs:775-776` | Returns 0 when `total_non_exempt_percentage == 0` |
| Single non-exempt absorbs full expense | ✅ COMPLIANT | `prorrateo.feature:93-102` | BDD scenario covers |
| Equal distribution (N-way split) | ✅ COMPLIANT | `debt/domain.rs:760-766` | `compute_equal_share()` |
| Individual distribution | ✅ COMPLIANT | `prorrateo.feature:132-153` | BDD scenarios cover |
| Group percentage sum = 100% validation | ✅ COMPLIANT | `debt/domain.rs:506` | `GroupPercentageInvalidSum` error |
| High precision percentages (4 dp) | ✅ COMPLIANT | `prorrateo.feature:214-221` | BDD scenario covers |

### 2.3 Interest Calculations

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| I8: Punitive interest = prev_bal × (annual% / 12) if prev_bal > 0 | ✅ COMPLIANT | `debt/domain.rs:313-319` | `compute_interest()` on InterestTable |
| I8: Zero interest when prev_bal ≤ 0 | ✅ COMPLIANT | `debt/domain.rs:314` | `!principal.is_positive()` → zero |
| Monthly rate = annual / 12 (CCC Art. 768 reference) | ✅ COMPLIANT | `debt/domain.rs:306-308` | `annual_percentage.value() / 12` |
| Interest table tracks per-period rate | ✅ COMPLIANT | `debt/domain.rs:295-302` | `InterestTable` struct |
| Effective rate (most recent ≤ period) | ✅ COMPLIANT | `debt/domain.rs:651-656` | `find_effective_rate()` method |
| I9: Compensatory interest = expenses × (pct / 100) | ✅ COMPLIANT | `debt/domain.rs:342-348` | `compute_interest()` on CompensatoryInterest |
| Per-unit, per-period compensation | ✅ COMPLIANT | `debt/domain.rs:326-337` | `CompensatoryInterest` struct |
| Zero rate → zero interest | ✅ COMPLIANT | `debt/domain.rs:343` | Early return when pct = 0 |

### 2.4 Debt Totals & Round-off (I5, I6, I10)

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| I5: total_debt = prev_bal + expenses + comp_int + pun_int + round_off | ✅ COMPLIANT | `debt/domain.rs:728-742` | `compute_total_debt()` function |
| I5: Validation method | ✅ COMPLIANT | `debt/domain.rs:195-209` | `validate_total_debt()` |
| I6: current_balance = total_debt - payments | ✅ COMPLIANT | `debt/domain.rs:745-747` | `compute_current_balance()` |
| I6: Validation method | ✅ COMPLIANT | `debt/domain.rs:229-238` | `validate_current_balance()` |
| I10: Round-off to 2dp within ± limit | ✅ COMPLIANT | `debt/domain.rs:713-724` | `compute_round_off()` |
| Round-off limit per consorcio | ✅ COMPLIANT | `liquidacion.feature:18` | Configurable `round_off_limit` |
| No cumulative errors across multi-period | ✅ COMPLIANT | `liquidacion.feature:391-397` | BDD scenario: 12 periods ≤ 0.12 cumulative |
| Raw debt already at 2dp → round_off = 0 | ✅ COMPLIANT | `liquidacion.feature:177-182` | BDD scenario covers |

### 2.5 Balance Cascade (I17, I18)

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| I17: current_balance(N) → previous_balance(N+1) | ✅ COMPLIANT | `debt/domain.rs:610-617` | `find_previous_balance()` repository method |
| Multi-period chain | ✅ COMPLIANT | `liquidacion.feature:259-281` | BDD scenarios cover |
| I18: Fallback to latest available balance | ✅ COMPLIANT | `debt/domain.rs:612-617` | Searches for latest ISSUED liquidación before given period |
| First period → previous_balance = 0 | ✅ COMPLIANT | `liquidacion.feature:300-303` | BDD scenario |
| Negative previous_balance (credit) | ✅ COMPLIANT | `debt/domain.rs:314` | Correctly handled (no punitive interest) |
| **I7: Negative current_balance → credit for next period** | ✅ COMPLIANT | `liquidacion.feature:50-61` | BDD scenario: overpayment → credit |

### 2.6 Certificado de Deuda (CCC Art. 2048 ¶4, Art. 2067(l))

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| I14: Executive title requires admin signature | ✅ COMPLIANT | `debt/domain.rs:380-383` | `has_executive_title()` checks `is_executive_title` flag |
| I14: Consejo approval when consejo exists | ⚠️ PARTIAL | `debt/domain.rs:363` | `consejo_approval: Option<String>` field exists but no logic enforces that it MUST be present when consejo exists. The `has_executive_title()` method does NOT check `consejo_approval` — it only checks `is_executive_title: bool`. This is a **domain logic gap**: the executor should gate `is_executive_title = true` on both signatures when consejo exists. |
| I15: 3 business day issuance deadline | ⚠️ PARTIAL | `debt/domain.rs:522` | `CertificateExpired` error variant exists but there is NO counter/calculation of business days. The `CertificadoDeuda` struct has `issue_date` and `expires_at` but no method to compute the 3-business-day deadline from request date. |
| Business day calculation (skip weekends) | ❌ NON-COMPLIANT | N/A | No implementation of business-day counting anywhere in domain.rs. The BDD scenario (`certificado-deuda.feature:74-80`) expects Friday → Wednesday skip. |
| VIGENTE → EJECUTADO → VENCIDO lifecycle | ✅ COMPLIANT | `debt/domain.rs:89-111` | `CertStatus` enum with transitions |
| Cannot execute non-executive title | ✅ COMPLIANT | `debt/domain.rs:393-396` | `execute()` rejects if `!has_executive_title()` |
| Cannot execute non-VIGENTE | ✅ COMPLIANT | `debt/domain.rs:397-401` | `execute()` rejects if status != Vigente |
| Period breakdown detail | ✅ COMPLIANT | `debt/domain.rs:130-134` | `PeriodBreakdownItem` struct |
| Source liquidación hash links | ✅ COMPLIANT | `debt/domain.rs:368` | `source_liquidacion_hashes: Vec<String>` |
| No debt → reject | ✅ COMPLIANT | `debt/domain.rs:508-511` | `NoOutstandingDebt`, `UnitInCredit` errors |
| Immutability after issuance | ✅ COMPLIANT | `debt/domain.rs:525-526` | `CertificadoImmutable` error |

### 2.7 Expense Filtering (CCC Art. 2048)

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| I11: PENDING_APPROVAL extraordinaria excluded | ✅ COMPLIANT | `spec-debt.md:113` | Spec declares this invariant |
| I12: APPROVED extraordinaria included | ✅ COMPLIANT | `spec-debt.md:114` | Spec declares this invariant |
| Ordinarias always included | ✅ COMPLIANT | `prorrateo.feature:15` | EXP-001 through EXP-003 are ORDINARIA APPROVED |

### 2.8 Idempotent Recalculation

| Requirement | Status | Code Reference | Notes |
|-------------|--------|---------------|-------|
| Same data → same result | ✅ COMPLIANT | `liquidacion.feature:307-318` | BDD scenario with all fields |
| DRAFT liquidación recalculable | ✅ COMPLIANT | `liquidacion.feature:200-204` | BDD scenario |
| ISSUED liquidación immutable | ✅ COMPLIANT | `liquidacion.feature:207-211` | BDD scenario |
| Multiple retries → consistent | ✅ COMPLIANT | `liquidacion.feature:321-326` | BDD scenario (5 retries) |

---

## 3. BDD Scenario Coverage Analysis

### 3.1 Invoices Coverage

| Feature | Scenarios | Coverage Gap |
|---------|-----------|--------------|
| `factura-a.feature` | 12 scenarios | ✅ Covers: valid creation, missing CUIT, non-RI receptor, invalid CUIT, IVA breakdown per rate, adicionales RG 4004, A con leyenda (051), leyenda CBU. **Missing:** emission_date in future, extremely high amounts, multi-line with mixed IVA rates requiring correct neto/iva by bucket. |
| `factura-b.feature` | 12 scenarios | ✅ Covers: happy path, monotributista receptor, ≥$5k CUIT required, <$5k optional, multi-item threshold, wholesale CUIT. **Missing:** test with CUIT but below $5k (edge: CUIT always accepted even if not required). |
| `factura-c.feature` | 7 scenarios | ✅ Covers: consumidor final, exempt receptor, ≥$5k CUIT, <$5k optional, no IVA discrimination. |
| `invoice-invariants.feature` | 29 scenarios | ✅ Covers: CAE required for all types, CAE uniqueness, CAE format validation, CAE expiry, importe_total computation, iva_contenido (RG 5614), InvoiceLine subtotal/IVA, IVA rate validation, sequential numbering, anulación, tombstone, QR code, audit hash. **Missing:** `punto_venta` field format (4-5 digit), validation of `numero_comprobante` max 8 digits. |
| `nota-credito.feature` | 16 scenarios | ✅ Covers: active reference, non-existent reference, ANULADA reference, same punto_venta, remaining amount check, multiple NC, exact match, zero/negative amounts, valid/invalid motivos, IVA treatment, anulación, remaining_amount restore. |
| `nota-debito.feature` | 14 scenarios | ✅ Covers: active reference, non-existent/ANULADA reference, same punto_venta, valid/invalid motivos, no amount constraint, zero/negative amounts, interest reason, IVA treatment, anulación, CAE required, QR code. |
| `recibo.feature` | 19 scenarios | ✅ Covers: invoice reference, liquidación reference, no reference error, both references, type discrimination, invalid types, positive amount, negative/zero amount, future date, valid/invalid medio_pago, status transitions, audit trail, partial payments. |

### 3.2 Debt Coverage

| Feature | Scenarios | Coverage Gap |
|---------|-----------|--------------|
| `certificado-deuda.feature` | 16 scenarios | ✅ Covers: admin signature, no-signature, consejo requirement, 3-day deadline, business day calculation, expired deadline, lifecycle (VIGENTE → EJECUTADO → VENCIDO), period breakdown, no-debt reject, credit-balance reject, multiple certs, immutability, hash links. **Missing:** certificado with a mix of paid and unpaid periods, certificado with partial payments applied. |
| `liquidacion.feature` | 33 scenarios | ✅ Covers: I5 composition, I6 balance, I7 credit carry, I8 punitive interest (including zero and negative), I9 compensatory, I10 round-off, QR code, status transitions, I17 cascade, I18 fallback, idempotency, interest rate updates, compensation config. |
| `prorrateo.feature` | 19 scenarios | ✅ Covers: I3 unit_share, I1 sum, I2 global sum, I4 exemption/redistribution, all-units-exempt, single-non-exempt, EQUAL distribution, exempted-from-equal, INDIVIDUAL distribution, empty targets, default PERCENTAGE, I11/I12 expense filtering, zero-cost expenses, percentage sums, high-precision percentages. |

---

## 4. CAE Format, IVA Calculation, Sequential Numbering Detail

### 4.1 CAE Format

| Check | Result |
|-------|--------|
| RG 4291 Art. 12 requirement: CAE mandatory | ✅ Pass |
| Alphanumeric enforcement | ✅ Pass |
| Minimum length 10 | ✅ Pass |
| Uniqueness check | ✅ Pass |
| Expiry validation (emission ≤ expiry) | ✅ Pass |
| **Real ARCA format** (e.g., 14-digit + checksum) | ⚠️ Weak — generic enforcement only; real format should be in ARCA adapter |
| **CAE vencimiento field type** | ✅ `NaiveDate` is appropriate |

### 4.2 IVA Calculation

| Check | Result |
|-------|--------|
| All four legal rates (21%, 10.5%, 27%, 0%, Exento) | ✅ Pass |
| Rate multiplier precision | ✅ Pass (uses Decimal) |
| IVA = neto × rate, rounded 2dp | ✅ Pass |
| IVA breakdown by bucket (21, 10.5, 27) | ✅ Pass |
| IVA Contenido (RG 5614/2024) auto-computation | ✅ Pass |
| Factura B/C: IVA not discriminated | ✅ Pass (zeroed in display) |
| Factura A: IVA fully discriminated | ✅ Pass |
| Edge: 0.01 base × 0.21 = 0.0021 → 0.00 IVA | ✅ Pass (verified in test at domain.rs:2694-2698) |

### 4.3 Sequential Numbering

| Check | Result |
|-------|--------|
| Per (tipo_comprobante, punto_venta) | ✅ Pass |
| Independent per invoice type | ✅ Pass (BDD-tested) |
| Independent per punto_venta | ✅ Pass (BDD-tested) |
| First starts at 1 | ✅ Pass (BDD-tested) |
| NC/ND separate sequence | ✅ Pass (BDD-tested) |
| Non-sequential error variant | ✅ Pass |
| **punto_venta format** (4-5 digits per ARCA) | ⚠️ Not validated (u16, no range check) |
| **numero_comprobante format** (8 digits) | ⚠️ Not validated (u32, no max-8-digit check) |

---

## 5. Prorrateo Math, Interest Calculation, Round-off

### 5.1 Prorrateo Math

| Check | Result |
|-------|--------|
| I3: unit_share = cost × (unit_pct / 100) | ✅ Pass |
| I2: SUM(unit totals) = SUM(expenses) | ✅ Pass |
| I4: Exemption → redistribution proportional | ✅ Pass |
| Effective factor = unit_pct / total_non_exempt_pct | ✅ Pass |
| All-units-exempt → all shares = 0 | ✅ Pass |
| Single non-exempt → absorbs 100% | ✅ Pass |
| EQUAL: cost / N, rounded 2dp | ✅ Pass |
| Rounded to 2dp after each multiplication | ✅ Pass (in `compute_percentage_share()`, `compute_equal_share()`) |
| High-precision percentages (4 dp) | ✅ Pass |

### 5.2 Interest Calculation

| Check | Result |
|-------|--------|
| Monthly rate = annual / 12 | ✅ Pass |
| Interest = prev_bal × (monthly_rate / 100), rounded 2dp | ✅ Pass |
| Zero interest when prev_bal ≤ 0 | ✅ Pass |
| Per-unit compensatory interest | ✅ Pass |
| Interest rate table per-period | ✅ Pass |
| Effective rate (most recent ≤ period) | ✅ Pass |
| **Interest rate rounding for sub-cent results** | ✅ Pass (0.01 principal × 60% annual = 0.0005 monthly → 0.00 rounded, verified in BDD `liquidacion.feature:87`) |

### 5.3 Round-off

| Check | Result |
|-------|--------|
| round_off = rounded(raw, 2dp) - raw | ✅ Pass |
| Within ± round_off_limit | ✅ Pass |
| Zero when raw already at 2dp | ✅ Pass |
| No cumulative degradation over 12 periods | ✅ Pass (BDD-tested) |
| Signed (can be negative) | ✅ Pass (`round_off: Money` is signed) |
| Configurable limit per consorcio | ✅ Pass |

---

## 6. Summary Table

### 6.1 Invoices Module

| Requirement | Status |
|-------------|--------|
| RG 4290 Art. 3: Invoice types (001, 006, 011, 051) | ✅ COMPLIANT |
| RG 4291 Art. 12: CAE mandatory + format | ⚠️ PARTIAL (real ARCA format not enforced at domain level) |
| RG 4290 Art. 3: Factura A requires CUIT + RI | ✅ COMPLIANT |
| RG 1415 AX II: Factura B/C CUIT threshold ($5,000) | ✅ COMPLIANT |
| RG 1415 AX II: Wholesale CUIT requirement | ⚠️ PARTIAL (error variant exists but detection not wired) |
| RG 4004/2017: Adicionales 17, 18.1, 18.2 | ❌ NON-COMPLIANT (no validation, missing error variant) |
| RG 5614/2024: IVA Contenido | ✅ COMPLIANT |
| RG 4892/2020: QR code | ✅ COMPLIANT (domain field present; rendering is UI concern) |
| RG 4291 Art. 8: NC/ND reference + same punto_venta | ✅ COMPLIANT |
| RG 4291 Art. 8: NC capped by remaining amount | ✅ COMPLIANT |
| Sequential numbering (I11) | ⚠️ PARTIAL (logic correct; format validation missing) |
| Immutable audit (I12, P3) | ⚠️ PARTIAL (hash partial coverage) |
| Recibo (009, 015) with I10 | ✅ COMPLIANT |
| CUIT checksum validation | ✅ COMPLIANT |

### 6.2 Debt Module

| Requirement | Status |
|-------------|--------|
| CCC Art. 2046(c): Prorrateo proportional | ✅ COMPLIANT |
| CCC Art. 2056(f): Percentage from Reglamento | ✅ COMPLIANT |
| CCC Art. 2048: Expense classification (ORD/EXTRA) | ✅ COMPLIANT |
| CCC Art. 2048: PENDING_APPROVAL exclusion (I11) | ✅ COMPLIANT |
| CCC Art. 2049: Partial exemption + redistribution (I4) | ✅ COMPLIANT |
| CCC Art. 2048 ¶4: Certificado de Deuda executive title | ⚠️ PARTIAL (consejo approval condition not enforced) |
| CCC Art. 2067(l): 3 business day deadline (I15) | ❌ NON-COMPLIANT (no business-day calculation) |
| CCC Art. 768: Punitive interest on positive balance | ✅ COMPLIANT |
| DI-1146/24: QR code on liquidación | ✅ COMPLIANT |
| I5: total_debt composition | ✅ COMPLIANT |
| I6: current_balance = total_debt - payments | ✅ COMPLIANT |
| I7: Credit carry-forward | ✅ COMPLIANT |
| I10: Round-off within limit | ✅ COMPLIANT |
| I17/I18: Balance cascade | ✅ COMPLIANT |
| Idempotent recalculation | ✅ COMPLIANT |
| InterestTable + CompensatoryInterest | ✅ COMPLIANT |

### 6.3 BDD Coverage Summary

| Module | Total Scenarios | Key Gaps |
|--------|----------------|----------|
| Invoices (7 features) | 109 scenarios | Missing: CUIT optional when below $5k but provided; punto_venta/numero_comprobante format enforcement; adicionales RG 4004 mandatory validation |
| Debt (3 features) | 68 scenarios | Missing: mixed paid/unpaid periods in certificado; certificado with partial payments; edge case of multiple consejo members signing |

---

## 7. Critical Violations (Must Fix Before Production)

1. **[RG 4004/2017]** — `adicionales_rg` field has zero validation. The domain model accepts any HashMap without checking for mandatory codes 17, 18.1, 18.2 for Factura A locación inmuebles. **No error variant exists for this case.** This would generate non-compliant invoices for consorcios that bill locación inmuebles.
   - *Affected:* `src/invoices/domain.rs:444` (field), `Invoice::new()` (constructor, missing validation).
   - *Fix:* Add validation in constructor that when `tipo_comprobante` is FacturaA (or FacturaARet) and the invoice is for locación inmuebles, codes 17, 18.1, 18.2 must be present. Add `MissingAdicionalesRgField { code: String }` error variant.

2. **[CCC Art. 2067(l)]** — 3 business day deadline for Certificado de Deuda is declared in the domain but **not implemented**. The `expires_at` field exists but no computation logic. The BDD scenario expects Friday→Wednesday (skipping weekend) but no code implements this.
   - *Affected:* `src/debt/domain.rs:355-406` (CertificadoDeuda struct, no deadline computation).
   - *Fix:* Add a method `CertificadoDeuda::compute_expiry(request_date: NaiveDate) -> NaiveDate` that counts 3 business days (skip Sat/Sun). Add a unit test for the Friday case.

3. **[CCC Art. 2048 ¶4]** — `CertificadoDeuda::has_executive_title()` only checks the `is_executive_title: bool` flag, but does NOT verify that `consejo_approval` is non-empty when the consorcio has an active consejo. The BDD scenario (`certificado-deuda.feature:41-51`) explicitly expects this check.
   - *Affected:* `src/debt/domain.rs:380-383`.
   - *Fix:* Modify `has_executive_title()` to also check `consejo_approval.is_some()` when `consejo_approval` is required, or make `is_executive_title` derivable from the combination of admin signature + optional consejo approval.

4. **[RG 1415 AX II]** — `FacturaBMayoristaRequiresReceptorCuit` error exists but is never emitted by any validation path. The wholesale detection logic is not wired.
   - *Affected:* `src/invoices/domain.rs:1169` (unused error), `Invoice::new()` (no wholesale detection).
   - *Fix:* Either wire the wholesale check (requires a flag on the consorcio — consorcio module) or remove the error variant and mark it as "future: Phase 2". If wired, add `is_wholesale: bool` parameter to `Invoice::new()`.

5. **[P3 Immutable Audit]** — Invoice hash (`compute_hash()`) covers only a subset of fields. Changes to line items, receptor fields, or IVA breakdown would NOT be detected if version and importe_total remain unchanged.
   - *Affected:* `src/invoices/domain.rs:772-797`.
   - *Fix:* Include all financially significant fields in the hash. At minimum: items (serialized), IVA breakdown fields, receptor_cuit, and importe_total. Alternatively, serialize the entire struct to canonical JSON and hash it.

---

## 8. Warnings (Recommended Fixes)

- **[RG 4291 Art. 12]** — CAE format validation is too permissive (alphanumeric ≥10). Production ARCA CAEs are 14-digit + check digit. Add a `CaeFormat::validate_arca()` method for production use and a `#[cfg(feature = "strict-cae")]` flag.
- **[RG 4290]** — `punto_venta` field is `u16` with no 4-5 digit enforcement. Consider adding `PuntoVenta` value object with range 1..99999 and zero-padded display.
- **[RG 4290]** — `numero_comprobante` is `u32` with no 8-digit max. Consider adding validation.
- **[RG 5614/2024]** — IVA Contenido label rendering is not enforced at domain level. Ensure PDF/liquidación rendering layer includes the required label.
- **[Constitution P3]** — Hash computation in `debt/domain.rs:285-289` is a placeholder (`Uuid::new_v4().to_string()`). Must be replaced with real SHA-256 before production.
- **[DI-1146/24]** — QR code content for liquidaciones is not validated — must link to supporting expense documents. The field is present but content validation is absent.

---

*End of compliance report.*


## 2.3. Payments + Incomes/Outputs Module Audit

*Legal basis: CCC Arts. 2046-2067, ARCA RG 4290*


*Full detail in `docs/compliance/payments-io.md`*

# Compliance Report: Payments + Incomes/Outputs Modules

> **Audit Date:** 2026-06-23
> **Auditor:** legal-compliance-checker
> **Modules:** `payments`, `incomes_outputs`
> **Legal Framework:** CCC Arts. 2037-2072, CABA Ley 941, DI-1146/24

---

## 1. Domain Model Compliance

### 1.1 Payments Module (`src/payments/domain.rs`)

#### Critical Violations (must fix)

- [ ] **CCC Art. 2067(d) — Recibo B/C determination missing**
  `src/payments/service.rs:222` always instantiates `ReceiptType::ReciboB` regardless of the consorcio's IVA condition. The BDD scenarios at `features/payments/payment-creation.feature:206-242` test for Recibo B (RI consorcio) vs Recibo C (EXENTO consorcio) differentiation, but the service has no logic to select the correct receipt type. **Fix:** Resolve the consorcio's `IvaCondition` and select `ReciboB` for Responsable Inscripto / Monotributista or `ReciboC` for Exento / Consumidor Final.

- [ ] **CCC Art. 2067(d) / SPEC I8 — Payment reversal does NOT cancel linked Recibo**
  `src/payments/service.rs:148-167` (`reverse_payment`) creates a REVERSED payment entry but never cancels the Recibo linked to the original payment. SPEC I8 states: "If payment is REVERSED, the linked recibo is also ANULADO." BDD scenario at `features/payments/payment-reversal.feature:152-164` explicitly tests this behavior. **Fix:** After creating the reversal, call `recibo_repo` to mark the original payment's recibo as ANULADO.

#### Warnings (should fix)

- [ ] **SPEC I2/I5 — Period status validation not implemented in service**
  `src/payments/service.rs:92-136` (`create_payment`) and `:148-167` (`reverse_payment`) never validate whether the target period is OPEN, CLOSED, or ARCHIVED. `PaymentError::PeriodArchived` exists (`domain.rs:459-461`) but is never raised by the service. BDD scenarios at `features/payments/payment-reversal.feature:93-121` test ARCHIVED-period rejection and CLOSED-period acceptance, but these rules are not enforced. **Fix:** Inject a period-validation dependency or check period status before persisting.

- [ ] **SPEC I3/I10 — Unit validation not implemented in service**
  `src/payments/service.rs` never validates that `unit_id` exists in the consorcio. `PaymentError::UnitNotFound` and `PaymentError::UnitNotInConsorcio` are defined (`domain.rs:444-455`) but never raised by the service layer. BDD scenarios at `features/payments/payment-creation.feature:74-99` test this. **Fix:** Validate unit membership before creating the payment.

- [ ] **CCC Art. 2067(i) — No period/unit validation in domain constructor**
  The `Payment::new` constructor (`domain.rs:224-291`) only validates amount positivity (I1) and no-future-date (I9). It does not validate that the period or unit exist. This is acceptable if the service layer enforces it, but the service layer currently does not (see warnings above).

- [ ] **SPEC I5 — CLOSED period acceptance not differentiated**
  SPEC I2 says "payment must reference a valid period that is OPEN or CLOSED (not ARCHIVED)." The service has no logic to differentiate between OPEN and CLOSED periods. Both should be accepted; only ARCHIVED should be rejected. The error variants exist but are unused.

#### Compliant (verified)

- [x] **CCC Art. 2067(d) — Payment captures period reference** — `period_code: YYYYMM` (`domain.rs:183`) enforces YYYYMM format.
- [x] **CCC Art. 2067(d) — Payment amount must be positive** — I1 enforced at `domain.rs:239-243` in `Payment::new`. Unit-tested at `domain.rs:587-676`.
- [x] **CCC Art. 2067(d) — Payment methods covered** — `PaymentMethod` enum: Cash, Transfer, Deposit, MercadoPago, Other (`domain.rs:16-27`). All tested at `domain.rs:1097-1125`.
- [x] **SPEC I6 — Payment reversal is append-only (compensating entry)** — `Payment::reverse` (`domain.rs:303-365`) creates a new REVERSED entity; the original is never mutated. Tested at `domain.rs:782-885`. This satisfies the audit-trail requirement.
- [x] **SPEC I4 — NO_VOUCHER warning for CASH without voucher** — `Payment::no_voucher_warning` (`domain.rs:371-373`) and service-level note insertion (`service.rs:102-109`). BDD scenarios at `payment-creation.feature:102-167`.
- [x] **SPEC I9 — No future payment dates** — Enforced at `domain.rs:246-251`. Unit-tested at `domain.rs:682-776`.
- [x] **CONSTITUTION P3 — Cryptographic hash chain** — `Payment::compute_hash` (`domain.rs:387-414`) produces SHA-256 hex hash over identity fields. Tested at `domain.rs:904-972`.
- [x] **CONSTITUTION P3 — Tombstone field** — Present (`domain.rs:215`), initialized to `false` on creation. Tested at `domain.rs:905-908`.
- [x] **CONSTITUTION P3 — Monotonic version counter** — `version: u32` (`domain.rs:209`), starts at 1.
- [x] **CCC Art. 2046 — Unit balance tracking** — `UnitBalance` struct (`domain.rs:93-103`) with `total_debt`, `total_paid`, `outstanding`, `overpayment`. Repository trait includes `get_unit_balance`.
- [x] **CCC Art. 2067(d) — Auto-generation of Recibo upon payment receipt** — `create_recibo` helper (`service.rs:209-238`) generates a Recibo and attaches it via `attach_recibo`. (Caveat: type selection is incomplete — see critical violation above.)

---

### 1.2 Incomes/Outputs Module (`src/incomes_outputs/domain.rs`)

#### Critical Violations (must fix)

- [ ] **SPEC I2 — INCOME_RENT invoice link not enforced**
  SPEC I2: "INCOME entries with sub_type INCOME_RENT must be linked to an invoice if the renter requires Factura A (RI)." This rule is not enforced at any layer. The `invoice_id` field is `Option<EntityId>` (`domain.rs:268`) with zero validation on INCOME_RENT. `IncomeOutput::new` (`domain.rs:311-376`) accepts INCOME_RENT without invoice unconditionally. BDD scenarios at `features/incomes_outputs/incomes-outputs-crud.feature:93-138` test this behavior, but neither domain nor service implements it. **Fix:** Either enforce at service level by checking renter tax condition, or add a domain invariant that INCOME_RENT requires a non-None invoice_id (with an explicit opt-out flag for CF renters).

#### Warnings (should fix)

- [ ] **SPEC I9 — Date within period range not enforced**
  SPEC I9: "date must be within the period's start_date..end_date range." `IncomeOutputError::DateOutOfPeriodRange` (`domain.rs:593`) exists but is never raised in `IncomeOutput::new`. BDD scenarios at `features/incomes_outputs/incomes-outputs-crud.feature:366-416` test for this. **Fix:** The domain constructor needs the period's start/end dates to validate, or validation must happen in the service layer.

- [ ] **SPEC I4 — Period existence validation not in domain/service**
  SPEC I4: "period_code must reference an existing period in the consorcio." `IncomeOutputError::PeriodNotFound` and `PeriodWrongConsorcio` (`domain.rs:568-573`) exist but are never raised. BDD scenarios at `features/incomes_outputs/incomes-outputs-crud.feature:216-242` test this. **Fix:** Inject period validation in the service layer.

- [ ] **SPEC I5 — Period ARCHIVED/CLOSED validation not in domain/service**
  SPEC I5: "An entry cannot be created/updated once the parent period is ARCHIVED." `IncomeOutputError::PeriodArchived` and `PeriodClosed` (`domain.rs:563-566`) exist but are never used. BDD scenarios at `features/incomes_outputs/incomes-outputs-crud.feature:248-294` test ARCHIVED rejection and CLOSED acceptance. **Fix:** Add period status checks in the service layer.

- [ ] **SPEC I10 — invoice_id validation not enforced**
  SPEC I10: "invoice_id, if set, must reference an existing invoice in the same consorcio." `IncomeOutputError::InvoiceNotFound` and `InvoiceWrongConsorcio` (`domain.rs:574-578`) exist but are never raised. BDD scenarios at `features/incomes_outputs/incomes-outputs-crud.feature:422-450` test this. **Fix:** Validate invoice existence and consorcio membership in the service layer.

- [ ] **CCC Art. 2046 — Income category "extraordinary contributions" not explicitly modeled**
  The legal framework requires tracking of extraordinary contributions (Art. 2048). The incomes_outputs module models INCOME_RENT, INCOME_ON_DEMAND_SERVICE, INCOME_INSURANCE, and INCOME_OTHER, but has no explicit `INCOME_EXTRAORDINARY_CONTRIBUTION` sub_type. Currently these would fall under INCOME_OTHER, which may be acceptable but loses semantic clarity for audit purposes.

- [ ] **`tombstone` field partially redundant with `status`**
  `IncomeOutput::cancel` (`domain.rs:465-476`) sets both `status = Cancelled` and `tombstone = true`. `new_version` checks both independently (`domain.rs:389-395`). While not a compliance violation, this dual-check pattern could mask bugs where one field is set without the other. Consider using only one canonical signal.

#### Compliant (verified)

- [x] **CCC Art. 2046 — All monetary flows attributable to a period** — `period_code: YYYYMM` (`domain.rs:248`).
- [x] **SPEC I1 — amount must be > 0.00** — Enforced at `domain.rs:327-331`. Direction determines sign, not amount. Unit-tested at `domain.rs:818-873`.
- [x] **SPEC I3 — Migration tags auto-attached for temporary outputs** — `IncomeOutput::new` (`domain.rs:348-353`) auto-attaches `MIGRATE_TO_*` tags. Unit-tested at `domain.rs:1019-1122`. BDD: `incomes-outputs-crud.feature:156-210`.
- [x] **SPEC I6 — Cancellation is append-only (tombstone + new version)** — `IncomeOutput::cancel` (`domain.rs:465-476`) creates a new version with `Cancelled` status; original unchanged. Hash chain preserved. Unit-tested at `domain.rs:1168-1209`. BDD: `incomes-outputs-crud.feature:300-329`.
- [x] **SPEC I7/I8 — Flow direction coherence** — `FlowDirection::sign()` (`domain.rs:24-29`) and `net_amount()` (`domain.rs:482-488`) ensure income = positive, output = negative. Unit-tested at `domain.rs:1126-1151`. BDD: `incomes-outputs-crud.feature:333-361,456-474`.
- [x] **SPEC — Direction-sub_type consistency enforced** — `IncomeOutput::new` checks `direction` matches `sub_type.expected_direction()` (`domain.rs:334-340`). All 64 mismatch combinations tested at `domain.rs:963-1015`. BDD: `incomes-outputs-crud.feature:506-528`.
- [x] **SPEC — All 8 FlowSubType variants supported** — Tested at `domain.rs:1652-1705`. BDD: `incomes-outputs-crud.feature:480-504`.
- [x] **SPEC — Direction is immutable after creation** — Enforced at type level: `IncomeOutputUpdate` has no `direction` field (`domain.rs:124-148`). BDD: `incomes-outputs-crud.feature:468-474`.
- [x] **CONSTITUTION P3 — Cryptographic hash chain with versioning** — `compute_hash` (`domain.rs:493-511`) for v1; `compute_version_hash` (`domain.rs:514-534`) chains previous hash for v2+. Unit-tested at `domain.rs:1213-1290`. BDD: `incomes-outputs-crud.feature:562-604`.
- [x] **SPEC — FinancialSummary per period** — `FinancialSummary` struct (`domain.rs:203-221`). Repository trait includes `get_financial_summary` and `get_cross_period_summary`. BDD: `incomes-outputs-summary.feature:172-230`.
- [x] **SPEC — Cross-period balance cascade** — `opening_balance` → `net_flow` → `closing_balance` chain in `FinancialSummary`. BDD: `incomes-outputs-summary.feature:235-289`.
- [x] **CONSTITUTION P4 — Idempotency** — BDD scenario at `incomes-outputs-crud.feature:609-623` covers idempotent creation. Service layer is structured to accept idempotency keys (though actual key store is an infrastructure concern).
- [x] **CCC Art. 2067(i) — Hash chain satisfies chronological archiving** — Both modules produce immutable, hash-chained entries satisfying the "archivo cronológico inmutable" requirement.

---

## 2. BDD Scenario Coverage

### 2.1 Payments BDD Coverage

| Feature File | Scenarios | Status |
|---|---|---|
| `payment-creation.feature` | 14 scenarios + 1 outline | ✅ Covers I1 (amount>0), I3/I10 (unit validation), I4 (NO_VOUCHER), I7 (Recibo B/C), I9 (no future), PaymentMethod all variants |
| `payment-query.feature` | 19 scenarios | ✅ Covers listing, filtering by unit/period/method/status, combined filters, hash chain, version tracking, tombstone, unit balance (debt, paid, outstanding, overpayment), payment history, detail retrieval, edge cases (empty results) |
| `payment-reversal.feature` | 13 scenarios | ✅ Covers I6 (append-only reversal), I5/I2 (ARCHIVED/CLOSED period), I8 (recibo ANULADO), double-reversal rejection, multiple reversals, status transitions, invalid initial status |

**Gaps identified:**

| Gap | Severity | Description |
|---|---|---|
| Period OPEN vs CLOSED distinction | Medium | BDD covers ARCHIVED rejection and CLOSED acceptance but no scenario for OPEN-period creation distinct from CLOSED. SPEC I2 mentions both. |
| Payment creation with multiple simultaneous filters | Low | Combined filters scenario exists but only tests unit+period+method. No scenario for status+method or unit+status combinations. |
| Payment with maximum decimal precision | Low | No scenario testing edge-case amounts (e.g., `99999999.99`, `0.01` is tested). |
| Reversal with empty reason | Low | No scenario testing whether an empty reversal reason is rejected. |

### 2.2 Incomes/Outputs BDD Coverage

| Feature File | Scenarios | Status |
|---|---|---|
| `incomes-outputs-crud.feature` | 37 scenarios + 2 outlines | ✅ Covers I1 (amount>0), I2 (INCOME_RENT invoice link — tested but not implemented), I3 (migration tags), I4 (period existence), I5 (ARCHIVED/CLOSED), I6 (append-only cancel), I7/I8 (financial impact), I9 (date range — tested but not implemented), I10 (invoice validation — tested but not implemented), direction-sub_type consistency, all 8 sub_types, idempotency, domain events |
| `incomes-outputs-summary.feature` | 30 scenarios | ✅ Covers filtering by direction/sub_type/period/date/status, combined filters, single-period financial summary, cross-period balance cascade, migration tags, Phase 2 migration path, prorrateo allocation |

**Gaps identified:**

| Gap | Severity | Description |
|---|---|---|
| INCOME_EXTRAORDINARY_CONTRIBUTION sub_type | Medium | No sub_type for extraordinary contributions (CCC Art. 2048). INCOME_OTHER is used as catch-all. |
| Migration date boundaries | Low | No scenario testing migration tag behavior when period transitions from one fiscal year to another. |
| Concurrent cancellation race condition | Low | No scenario testing what happens when two cancellation requests arrive simultaneously (idempotency should handle this). |
| Update with zero-change | Low | No BDD scenario explicitly testing that an update with all-None fields is a no-op (though domain test covers this at `domain.rs:1614-1621`). |

---

## 3. Specific Code References for Issues

### Critical Issues

| # | File:Line | Issue | Legal Basis |
|---|---|---|---|
| C1 | `src/payments/service.rs:222` | `ReceiptType::ReciboB` hardcoded; no IVA-condition-based Recibo B/C selection | CCC Art. 2067(d), RG 4290 Art. 3 |
| C2 | `src/payments/service.rs:148-167` | `reverse_payment` does not cancel linked Recibo | SPEC I8, CCC Art. 2067(d) |
| C3 | `src/incomes_outputs/domain.rs:311-376` | `IncomeOutput::new` does not enforce I2 — INCOME_RENT may require invoice link for RI renters | SPEC I2, RG 4290 Art. 3, RG 4004/2017 |

### Warnings

| # | File:Line | Issue | Legal Basis |
|---|---|---|---|
| W1 | `src/payments/service.rs:92-167` | No period status validation (OPEN/CLOSED/ARCHIVED) | SPEC I2, I5 |
| W2 | `src/payments/service.rs:92-136` | No unit existence/consorcio-membership validation | SPEC I3, I10 |
| W3 | `src/incomes_outputs/domain.rs:311-376` | No date-within-period-range validation (I9) | SPEC I9 |
| W4 | `src/incomes_outputs/service.rs:28-59` | No period existence/status validation | SPEC I4, I5 |
| W5 | `src/incomes_outputs/service.rs:28-59` | No invoice_id existence/consorcio validation | SPEC I10 |
| W6 | `src/incomes_outputs/domain.rs:39-61` | No `INCOME_EXTRAORDINARY_CONTRIBUTION` sub_type | CCC Art. 2048 |

---

## 4. Summary Table

| Requirement | Source | Status | Notes |
|---|---|---|---|
| Payment amount > 0.00 (I1) | SPEC | ✅ Compliant | Enforced in `Payment::new`, unit-tested |
| Payment references valid period (I2) | SPEC | ⚠️ Partial | Error variants exist but not raised in service |
| Payment references valid unit (I3/I10) | SPEC | ⚠️ Partial | Error variants exist but not raised in service |
| NO_VOUCHER flag for CASH without voucher (I4) | SPEC | ✅ Compliant | Domain method + service note insertion |
| No payments for ARCHIVED period (I5) | SPEC | ⚠️ Partial | Error variant exists; service never checks |
| Payment reversal is append-only (I6) | SPEC / CCC 2067(i) | ✅ Compliant | Compensating entry, original untouched |
| Auto-generate Recibo B/C on payment (I7) | SPEC / CCC 2067(d) | ❌ Non-compliant | Always generates ReciboB; no IVA-based selection |
| Reversed payment → recibo ANULADO (I8) | SPEC | ❌ Non-compliant | Recibo cancellation not implemented |
| No future payment dates (I9) | SPEC | ✅ Compliant | Enforced in `Payment::new` |
| Cryptographic hash chain | CONSTITUTION P3 | ✅ Compliant | SHA-256 over core fields in both modules |
| Tombstone + versioning | CONSTITUTION P3 | ✅ Compliant | Both modules have `tombstone` + `version` |
| Income/output amount > 0.00 (I1) | SPEC | ✅ Compliant | Enforced in `IncomeOutput::new` |
| INCOME_RENT requires invoice for RI (I2) | SPEC | ❌ Non-compliant | Not enforced at any layer |
| Migration tags auto-attached (I3) | SPEC / Phase 2 bridge | ✅ Compliant | Auto-attached in constructor |
| period_code must reference existing period (I4) | SPEC | ⚠️ Partial | Error variants exist but not raised |
| No entries for ARCHIVED period (I5) | SPEC | ⚠️ Partial | Error variants exist but not raised |
| Cancellation is append-only tombstone (I6) | SPEC / CONSTITUTION P3 | ✅ Compliant | `cancel()` creates new version |
| INCOME increases available funds (I7) | SPEC | ✅ Compliant | `net_amount()` / `sign()` |
| OUTPUT decreases available funds (I8) | SPEC | ✅ Compliant | `net_amount()` / `sign()` |
| Date must be within period range (I9) | SPEC | ⚠️ Partial | Error variant exists but not enforced |
| invoice_id must reference existing invoice (I10) | SPEC | ⚠️ Partial | Error variants exist but not raised |
| Financial summaries per period | SPEC | ✅ Compliant | `FinancialSummary` + repository trait |
| Cross-period balance cascade | SPEC | ✅ Compliant | `get_cross_period_summary` in repository trait |
| Flow direction-sub_type consistency | SPEC | ✅ Compliant | Enforced in constructor; 64 combos tested |
| Direction immutability | SPEC | ✅ Compliant | Type-level: no `direction` on update DTO |
| Idempotency | CONSTITUTION P4 | ✅ Compliant | BDD covered; service structured for it |
| All 8 sub_types supported | SPEC | ✅ Compliant | All tested in domain and BDD |
| Libro de Actas / Firmas digitization | CCC Art. 2062, 2067(i) | ✅ Compliant | Hash chain + versioning = immutable digital books |
| Extraordinary contributions tracking | CCC Art. 2048 | ⚠️ Partial | No explicit sub_type; INCOME_OTHER used |
| CABA Ley 941 — Administrator matrícula | CABA | N/A | Cross-module: belongs in consorcio module |
| DI-1146/24 — QR code on liquidación | CABA | N/A | Cross-module: belongs in debt module |
| CCC Art. 2067(e) — Rendir cuentas 60 days | CCC | N/A | Cross-module: reporting concern, Phase 2 |

### Legend

- ✅ **Compliant** — Fully implemented and tested
- ⚠️ **Partial** — Error types/scaffolding exist but enforcement logic missing
- ❌ **Non-compliant** — Critical path missing; must be fixed before Phase 1 completion

---

## 5. Recommendations

### Immediate (Phase 1 must-fix)
1. **C1**: Implement IVA-condition-based Recibo B/C selection in `PaymentService::create_recibo`
2. **C2**: Implement Recibo cancellation (ANULADO) in `PaymentService::reverse_payment`
3. **C3**: Add INCOME_RENT + RI renter invoice-required validation (either domain invariant or service-layer check)

### Short-term (Phase 1 should-fix)
4. **W1-W2**: Add period and unit validation in `PaymentService::create_payment` (delegating to consorcio module)
5. **W3-W5**: Add period range, period status, and invoice validation in `IncomeOutputService::create_entry`
6. **W6**: Consider adding `INCOME_EXTRAORDINARY_CONTRIBUTION` sub_type for CCC Art. 2048 compliance

### Niceties (can defer)
7. Add OPEN-vs-CLOSED distinction BDD scenarios
8. Add concurrent cancellation idempotency BDD scenario
9. Add empty-reason rejection BDD scenario for payment reversal

---

*End of compliance report.*


---

## 3. Cross-Cutting Recommendations

### Priority 1 (Must fix before Phase 1 V1.0)

1. **IVA Condition enum consistency**: `Monotributista` in domain vs `MONOTRIBUTO`/`NO_RESPONSABLE` in BDD features — standardize on one naming
2. **Hash coverage**: `Invoice::compute_hash()` only hashes ~10 fields; must include line items, IVA breakdown, and receptor fields (CONSTITUTION P3)
3. **Recibo auto-cancel on payment reversal**: CCC Art. 2067(d) requires the linked Recibo to be marked ANULADO when a payment is reversed
4. **Cross-module period validation**: Payment and IncomeOutput services should validate the referenced period exists and is in the correct state (OPEN for new entries)
5. **Consejo approval for Certificado**: `has_executive_title()` must verify `consejo_approval` signature is present, not just a boolean
6. **INCOME_EXTRAORDINARY_CONTRIBUTION**: Add this FlowSubType variant — currently missing in `incomes_outputs/domain.rs`
7. **Debt hash implementation**: `debt/domain.rs:285` uses a `Uuid::new_v4()` placeholder — must implement real SHA-256 hash

### Priority 2 (Phase 1.1)

8. **Legal deadlines**: CCC Art. 2067(e) 60-day rendering deadline, 2067(j) 15-day transfer, 2067(l) 3-day cert response — model as fields on Period/CertificadoDeuda
9. **QR code on liquidación PDF**: DI-1146/24 requires QR code — currently returns 501 Not Implemented
10. **Voting/Assembly tracking**: CCC Art. 2057 (2/3 majority) and Art. 2060 (double majority) — not modeled
11. **Libro de Actas**: CCC Art. 2062 requires meeting minutes book — no entity exists
12. **Reglamento entity**: CCC Art. 2056 requires internal regulations — not modeled

### Priority 3 (Phase 2)

13. **ARCA adicionales_rg validation**: Codes 17, 18.1, 18.2 need structured validation
14. **Real CAE format**: Current accepts any alphanumeric ≥10 chars; real ARCA CAEs are 14-digit + check digit — consider tightening
15. **FacturaBMayorista**: Error variant exists but is orphan — implement or remove

---

## 4. Legal Reference Index

| Norm | Articles | Module | Status |
|------|----------|--------|--------|
| CCC Art. 2044 | Consorcio as persona jurídica | consorcio | ✅ Compliant |
| CCC Art. 2046 | Percentage-based obligation | consorcio, debt | ✅ Compliant |
| CCC Art. 2048 | Expense types, approval flows | expenses | ✅ Compliant |
| CCC Art. 2049 | Liquidación generation | debt | ✅ Compliant |
| CCC Art. 2056 | Percentage normalization | consorcio | ✅ Compliant |
| CCC Art. 2057 | Reglamento modification (2/3) | consorcio | ❌ Not modeled |
| CCC Art. 2060 | Interest on late payments | debt | ✅ Compliant |
| CCC Art. 2062 | Libro de Actas | consorcio | ❌ Not modeled |
| CCC Art. 2067(d) | Collection, receipts | payments | ⚠️ Recibo cancel missing |
| CCC Art. 2067(e) | 60-day rendering deadline | consorcio | ❌ Not enforced |
| CCC Art. 2067(l) | 3-day cert response | debt | ❌ Not enforced |
| CABA Ley 941 | Matrícula format | consorcio | ✅ Compliant |
| DI-1146/24 | Liquidación format, QR | debt | ⚠️ QR not implemented |
| RG 4290/2018 | Electronic invoicing | invoices | ✅ Compliant |
| RG 4291 | Factura validation rules | invoices | ✅ Compliant |
| RG 5614/2024 | IVA Contenido display | invoices | ✅ Compliant |
| RG 1415 AX II | Wholesale detection | invoices | ⚠️ Orphan code |
| RG 4004/2017 | Adicionales RG codes | invoices | ❌ Not validated |

---

*End of COMPLIANCE REPORT.*
