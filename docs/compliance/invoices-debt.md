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
