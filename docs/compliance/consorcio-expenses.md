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
