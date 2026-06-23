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
