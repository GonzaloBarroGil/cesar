# SPEC — Debt Module

> **Status: DRAFT** | **Module: debt** | **Phase 1**

## 1. Purpose

The core financial engine. Calculates liquidación de expensas for each unit per period: applies prorrateo (unit percentage × total expenses), punitive interest on previous balances, compensatory interest per unit, round-off, and subtracts payments to produce current balance. Generates legally-compliant liquidación documents with QR codes and Certificado de Deuda as executive title.

## 2. Domain Model

### Liquidacion
```
Liquidacion
├── id: Uuid
├── consorcio_id: FK
├── period_code: YYYYMM
├── unit_id: FK → UnidadFuncional
├── previous_balance: Money             # Balance carried from prior period
├── expenses_breakdown: Vec<ExpenseAllocation>  # Per-expense distribution
├── total_unit_expenses: Money          # Sum of all unit_shares for this period
├── compensatory_interest: Money        # From compensation table
├── punitive_interest: Money            # On previous_balance, from interest table
├── round_off: Money                    # ± small amount for rounding (signed)
├── total_debt: Money                   # previous_balance + expenses + interests + round_off
├── payments_applied: Money             # Sum of payments for this period+unit
├── current_balance: Money              # total_debt - payments_applied
├── liquidacion_number: String          # Unique sequential identifier
├── qr_code: String                     # DI-1146/24 — links to supporting docs
├── status: LiquidacionStatus           # DRAFT | ISSUED | SETTLED | CANCELLED
├── hash: String
├── version: u32
├── generated_at: Timestamp
├── issued_at: Option<Timestamp>
├── created_at: Timestamp
└── tombstone: bool
```

### ExpenseAllocation
```
ExpenseAllocation — part of expenses_breakdown JSONB
├── expense_id: FK
├── expense_group: String    # "A", "B", "C"... distribution group
├── description: String
├── total_cost: Money        # Full expense cost for this term
├── distribution_type: DistributionType  # PERCENTAGE | EQUAL | INDIVIDUAL
├── unit_percentage_applied: Percentage  # This unit's % for this group
├── unit_share: Money        # total_cost × (unit_percentage / 100)
```

### DistributionType
```
DistributionType enum:
  PERCENTAGE  — distributed by unit's prorrateo percentage (default)
  EQUAL       — split equally across all non-exempt units
  INDIVIDUAL  — charged to specific unit(s) only
```

### InterestTable (Punitive)
```
InterestTable
├── id: Uuid
├── consorcio_id: FK
├── period_code: YYYYMM       # From which period this rate applies
├── annual_percentage: Percentage
├── created_at: Timestamp
└── created_by: FK
```

### CompensatoryInterest (per-unit, per-period)
```
CompensatoryInterest
├── id: Uuid
├── consorcio_id: FK
├── period_code: YYYYMM
├── unit_id: FK → UnidadFuncional
├── percentage: Percentage
├── description: String
├── comments: Option<String>
├── created_at: Timestamp
└── created_by: FK
```

### CertificadoDeuda
```
CertificadoDeuda
├── id: Uuid
├── consorcio_id: FK
├── unit_id: FK
├── total_debt: Money
├── period_breakdown: Vec<{ period_code, amount }>
├── issue_date: Date
├── expires_at: Date             # 3 business days from request
├── administrator_signature: String  # Digital signature hash
├── consejo_approval: Option<String> # If consejo exists
├── status: CertStatus (VIGENTE | VENCIDO | EJECUTADO)
└── is_executive_title: bool     # CCC Art. 2048 ¶4
```

## 3. Invariants

| # | Invariant | Legal Basis |
|---|-----------|-------------|
| I1 | total_unit_expenses = SUM(expenses_breakdown[].unit_share) | — |
| I2 | SUM(all unit total_unit_expenses for a period) = SUM(all expenses for that period) | CCC Art. 2046(c) |
| I3 | per-unit unit_share = expense.total_cost × (unit.percentage_in_group / 100) | CCC Art. 2056(f) |
| I4 | Unit exempt from a group → its percentage_in_group = 0 for that group; remaining units' shares redistributed proportionally | CCC Art. 2049 (partial exemption) |
| I5 | total_debt = previous_balance + total_unit_expenses + compensatory_interest + punitive_interest + round_off | — |
| I6 | current_balance = total_debt - payments_applied | — |
| I7 | current_balance < 0 → it's a credit carried to next period as negative previous_balance | — |
| I8 | Punitive interest = previous_balance × (annual_percentage / 12) IF previous_balance > 0, ELSE 0 | CCC Art. 768 (bank rate) |
| I9 | Compensatory interest = total_unit_expenses × (percentage / 100) IF configured for this unit+period | — |
| I10 | Round-off ensures total_debt is a whole cent amount (2 decimal places) within ±round_off_limit | — |
| I11 | Extraordinary expense with PENDING_APPROVAL is excluded from liquidación | CCC Art. 2048 |
| I12 | Extraordinary expense with APPROVED is included | CCC Art. 2048 |
| I13 | Liquidación must include QR code linking to supporting documents for that period | CABA DI-1146/24 |
| I14 | Certificado de Deuda is an executive title only when signed by administrator (and consejo if exists) | CCC Art. 2048 ¶4 |
| I15 | Certificado must be issued within 3 business days of request | CCC Art. 2067(l) |
| I16 | Liquidación in DRAFT status can be recalculated; ISSUED is immutable | — |
| I17 | Previous balance MUST cascade: current_balance of period N becomes previous_balance of period N+1 | — |
| I18 | If no liquidación exists for period N, previous_balance for period N+1 uses the latest available previous balance | — |

## 4. Prorrateo Algorithm

```
Input:
  - consorcio_id
  - period_code
  - expenses: Vec<Expense> (filtered: ORDINARIA + APPROVED EXTRAORDINARIA)
  - units: Vec<UnidadFuncional> (with percentages and exemptions)
  - previous_balances: Map<unit_id, Money> (from previous period's current_balance)
  - interest_rate: Percentage (from InterestTable for this period)
  - compensations: Map<unit_id, CompensatoryInterest> (for this period)

For each unit in units:
  1. For each expense_group (A, B, C...):
     a. If unit is exempt from this group → unit_share = 0
     b. Else → unit_share = expense.total_cost × (unit.percentage / normalized_group_percentage)
        where normalized_group_percentage = sum of percentages of non-exempt units in this group
     c. Record as ExpenseAllocation { expense_id, group, unit_share, ... }
  
  2. total_unit_expenses = SUM(all unit_shares)
  
  3. punitive_interest = IF previous_balance > 0 THEN previous_balance × (interest_rate / 12) ELSE 0
  
  4. compensatory_interest = IF compensation exists for this unit THEN total_unit_expenses × (compensation.percentage / 100) ELSE 0
  
  5. raw_debt = previous_balance + total_unit_expenses + punitive_interest + compensatory_interest
  6. round_off = round(raw_debt, 2) - raw_debt  # within ±round_off_limit
  7. total_debt = round(raw_debt + round_off, 2)
  
  8. payments_applied = SUM(payments for this unit + period_code)
  9. current_balance = total_debt - payments_applied
  
  10. Create or update Liquidacion record
```

## 5. API Contract Summary

| Method | Path | Description |
|--------|------|-------------|
| POST | `/api/v1/consorcios/{id}/liquidaciones/calculate` | Trigger prorrateo calculation for a period (idempotent) |
| GET | `/api/v1/consorcios/{id}/liquidaciones` | List liquidaciones (filters: period, unit, status) |
| GET | `/api/v1/consorcios/{id}/liquidaciones/{liquidacion_id}` | Get liquidación detail |
| GET | `/api/v1/consorcios/{id}/unidades/{uf_id}/liquidaciones/{period_code}/pdf` | Download liquidación PDF with QR |
| POST | `/api/v1/consorcios/{id}/interest-rates` | Set interest rate for period |
| PUT | `/api/v1/consorcios/{id}/interest-rates/{rate_id}` | Update interest rate |
| POST | `/api/v1/consorcios/{id}/compensations` | Set compensation for a unit+period |
| PUT | `/api/v1/consorcios/{id}/compensations/{comp_id}` | Update compensation |
| POST | `/api/v1/consorcios/{id}/certificado-deuda` | Generate certificado de deuda |
| GET | `/api/v1/consorcios/{id}/certificado-deuda/{cert_id}` | Get certificado detail |

## 6. Domain Events

```rust
enum DebtEvent {
    LiquidacionCalculated { liquidacion_id, period_code, unit_id, total_debt, current_balance },
    LiquidacionIssued { liquidacion_id },
    LiquidacionCancelled { liquidacion_id },
    CertificadoDeudaGenerated { cert_id, unit_id, total_debt },
    InterestRateSet { consorcio_id, period_code, annual_percentage },
    CompensationSet { consorcio_id, period_code, unit_id, percentage },
}
```

## 7. Dependencies

- **Depends on**: consorcio (UnidadFuncional percentages, Period), expenses (Expense list, approval status), payments (Payment list)
- **Depended on by**: payments (liquidación link), incomes-outputs (financial summaries)

## 8. BDD Scenarios Overview

- Standard prorrateo by unit percentage
- Prorrateo with partial unit exemptions (redistribution)
- Extraordinary expense excluded when PENDING_APPROVAL
- Extraordinary expense included when APPROVED
- Punitive interest on positive previous_balance
- Zero punitive interest on zero/negative previous_balance
- Compensatory interest applied per unit
- Multi-period cascade (current_balance → next previous_balance)
- Round-off within configured limit
- Payment application (partial → remaining debt)
- Overpayment → negative current_balance → credit for next period
- QR code in liquidación PDF per DI-1146/24
- Certificado de Deuda as executive title
- 3-business-day deadine tracking for certificado
- Idempotent recalculation (same period + same data → same result)
- Liquidación immutability after ISSUED
