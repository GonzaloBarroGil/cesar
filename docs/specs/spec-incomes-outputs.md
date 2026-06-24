# SPEC — Incomes/Outputs Module

> **Status: DRAFT** | **Module: incomes-outputs** | **Phase 1**

## 1. Purpose

Phase 1 catch-all module for non-expense cash movements. Tracks incomes (rents from common areas, on-demand services, insurance refunds, other) and outputs (temporary salary payments, temporary investment entries, temporary legal entries, other). Designed as a bridge to Phase 2 dedicated modules (Salary, Investment, Legal). Phase 2 modules will eventually replace the temporary output sub_types.

## 2. Domain Model

### IncomeOutput
```
IncomeOutput
├── id: Uuid
├── consorcio_id: FK
├── period_code: YYYYMM
├── direction: FlowDirection    # INCOME | OUTPUT
├── sub_type: FlowSubType
├── date: Date
├── amount: Money               # Always positive; direction determines sign
├── description: String
├── invoice_id: Option<FK → Invoice>   # If income has associated ARCA invoice
├── recibo_id: Option<FK → Recibo>     # If payment receipt exists
├── tags: Vec<String>           # e.g., ["MIGRATE_TO_SALARY_MODULE"]
├── status: IncomeOutputStatus (ACTIVE | CANCELLED)
├── hash: String
├── version: u32
├── created_at: Timestamp
├── created_by: FK → User
└── tombstone: bool
```

### FlowDirection
```
FlowDirection enum:
  INCOME  — money received by the consorcio
  OUTPUT  — money paid by the consorcio
```

### FlowSubType
```
FlowSubType enum:
  // Phase 1 — permanent incomes
  INCOME_RENT                         — alquiler de espacios comunes / SUM
  INCOME_ON_DEMAND_SERVICE            — lavandería, dispensers, posters
  INCOME_INSURANCE                    — reintegros de seguro
  INCOME_EXTRAORDINARY_CONTRIBUTION   — contribuciones extraordinarias (CCC Art. 2048)
  INCOME_OTHER                        — any other income
  
  // Phase 1 — temporary outputs (to be migrated to Phase 2 modules)
  OUTPUT_SALARY_TEMP            — sueldos (→ salary module Phase 2)
  OUTPUT_INVESTMENT_TEMP        — inversiones (→ investment module Phase 2)
  OUTPUT_LEGAL_TEMP             — honorarios legales etc. (→ legal module Phase 2)
  OUTPUT_OTHER                  — any other output
```

### IncomeOutputStatus
```
IncomeOutputStatus enum:
  ACTIVE    — entry is valid
  CANCELLED — entry was cancelled (append-only, new version)
```

## 3. Invariants

| # | Invariant |
|---|-----------|
| I1 | amount MUST be > 0.00 (sign is determined by direction) |
| I2 | INCOME entries with sub_type INCOME_RENT must be linked to an invoice if the renter requires Factura A (RI) |
| I3 | OUTPUT entries tagged "MIGRATE_TO_SALARY_MODULE" etc. are flagged for Phase 2 migration |
| I4 | period_code must reference an existing period in the consorcio |
| I5 | An entry cannot be created/updated once the parent period is ARCHIVED |
| I6 | Cancellation creates a new version (append-only), never deletes |
| I7 | INCOME entries increase the consorcio's available funds in financial summaries |
| I8 | OUTPUT entries decrease the consorcio's available funds in financial summaries |
| I9 | date must be within the period's start_date..end_date range (or within reasonable window) |
| I10 | invoice_id, if set, must reference an existing invoice in the same consorcio |

## 4. API Contract Summary

| Method | Path | Description |
|--------|------|-------------|
| POST | `/api/v1/consorcios/{id}/incomes-outputs` | Register income or output |
| GET | `/api/v1/consorcios/{id}/incomes-outputs` | List entries (filters: direction, sub_type, period, date range) |
| GET | `/api/v1/consorcios/{id}/incomes-outputs/{entry_id}` | Get entry detail |
| PUT | `/api/v1/consorcios/{id}/incomes-outputs/{entry_id}` | Update entry (appends new version if period OPEN) |
| DELETE | `/api/v1/consorcios/{id}/incomes-outputs/{entry_id}` | Cancel entry (tombstone) |
| GET | `/api/v1/consorcios/{id}/incomes-outputs/summary` | Financial summary: total incomes, total outputs, net by period |

## 5. Financial Summary Calculation

```
For a given period:
  total_income = SUM(amount WHERE direction = INCOME AND status = ACTIVE)
  total_output = SUM(amount WHERE direction = OUTPUT AND status = ACTIVE)
  net_flow = total_income - total_output

For cross-period:
  opening_balance = net_flow of prior period 
  closing_balance = opening_balance + current_period_net_flow
```

## 6. Phase 2 Migration Path

When Phase 2 modules are built:
```
OUTPUT_SALARY_TEMP entries → Migrate to salary.salary_records
  - Map: period_code, date, amount → salary period, tax_period, asset
  - Tag tracking for audit trail

OUTPUT_INVESTMENT_TEMP entries → Migrate to investment.investments
  - Map: period_code, date, amount → investment period, placement_date, principal

OUTPUT_LEGAL_TEMP entries → Migrate to legal.legal_cases
  - Map: period_code, date, amount → case_id, expense_date, amount

After migration, original entries are tagged ["MIGRATED"] and excluded from summary.
```

## 7. Domain Events

```rust
enum IncomeOutputEvent {
    IncomeCreated { entry_id, direction, sub_type, period_code, amount },
    OutputCreated { entry_id, sub_type, period_code, amount },
    EntryCancelled { entry_id },
    EntryTagged { entry_id, tags },
}
```

## 8. Dependencies

- **Depends on**: consorcio (Period), invoices (optional invoice/recibo links)
- **Depended on by**: debt (optional inclusion in financial reports)

## 9. BDD Scenarios Overview

- Record rental income (INCOME_RENT)
- Record on-demand service income (INCOME_ON_DEMAND_SERVICE)
- Record insurance refund income (INCOME_INSURANCE)
- Record temporary salary output (OUTPUT_SALARY_TEMP, tagged)
- Record temporary investment output (OUTPUT_INVESTMENT_TEMP, tagged)
- Record temporary legal output (OUTPUT_LEGAL_TEMP, tagged)
- Filter by direction (INCOME vs OUTPUT)
- Filter by sub_type
- Filter by period
- Associate income with ARCA Factura A
- Associate with Recibo
- Entry immutability after period ARCHIVED
- Financial summary: total incomes, total outputs, net per period
- Cancel entry (append-only tombstone)
