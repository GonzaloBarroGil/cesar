# SPEC — Expenses Module

> **Status: DRAFT** | **Module: expenses** | **Phase 1**

## 1. Purpose

Manages consorcio expenses: CRUD for expenses, categories, concepts, and providers. Expenses are classified as ORDINARIA or EXTRAORDINARIA (CCC Art. 2048). Supports multi-term expenses (1 of N payment plans). All expenses are immutable after the period closes.

## 2. Domain Model

### Concept
```
Concept
├── id: Uuid
├── name: String          # "Luz", "Agua", "Sueldo Encargado", "Seguro Integral"
├── group: ConceptGroup   # "SERVICIOS", "MANTENIMIENTO", "PERSONAL", "IMPUESTOS", "SEGUROS", "OTROS"
```

### Category
```
Category
├── id: Uuid
├── name: String          # "Servicios Públicos", "Seguros", "Mantenimiento Edilicio"
├── default_concept_id: FK → Concept
```

### Provider
```
Provider
├── id: Uuid
├── cuit: CUIT
├── name: String
├── iva_condition: IvaCondition
├── type: ProviderType (INDIVIDUAL | COMPANY)
├── contact_email: Option<String>
├── contact_phone: Option<String>
├── created_at: Timestamp
└── updated_at: Timestamp
```

### Expense
```
Expense
├── id: Uuid
├── consorcio_id: FK
├── period_code: YYYYMM
├── category_id: FK → Category
├── concept_id: FK → Concept
├── item: String          # Product/service description
├── term: u16            # This payment's installment number
├── total_terms: u16     # Total installments (1 = single payment)
├── provider_id: FK → Provider
├── invoice_id: Option<FK → Invoice>
├── cost: Money          # Total cost of the expense (not per-term)
├── expense_type: ExpenseType (ORDINARIA | EXTRAORDINARIA)
├── approval_status: ApprovalStatus  # PENDING | APPROVED | REJECTED (for EXTRAORDINARIA)
├── hash: String         # SHA-256 of previous record + this data (immutable chain)
├── version: u32         # Monotonically increasing (0, 1, 2... for append-only)
├── created_at: Timestamp
├── created_by: FK → User
└── tombstone: bool      # true if logically deleted
```

### Money
```
Money
├── amount: Decimal       # Exact decimal, 2 decimal places
└── currency: String      # "ARS"
```

## 3. Invariants

| # | Invariant | Legal Basis |
|---|-----------|-------------|
| I1 | expense_type MUST be ORDINARIA or EXTRAORDINARIA | CCC Art. 2048 |
| I2 | An expense for a CLOSED or ARCHIVED period is immutable (no update, no delete) | P3 (Immutable Audit) |
| I3 | Extraordinary expenses default to PENDING_APPROVAL | — |
| I4 | Only APPROVED extraordinary expenses are included in liquidación | — |
| I5 | cost MUST be > 0.00 | — |
| I6 | term MUST be ≥ 1 and ≤ total_terms | — |
| I7 | When total_terms > 1, the expense is split across `total_terms` consecutive periods starting from `period_code` | — |
| I8 | An expense's invoice_id, if set, must reference an existing invoice in the same consorcio | — |
| I9 | An expense's provider_id must reference an existing provider | — |
| I10 | category_id must reference an existing category | — |
| I11 | concept_id must reference an existing concept | — |
| I12 | An expense cannot be created for a period that doesn't exist | — |
| I13 | Append-only: updating an expense creates a new version row with hash = SHA-256(prev_hash + new_data) | P3 |
| I14 | Logical deletion only (tombstone = true) | P3 |

## 4. API Contract Summary

| Method | Path | Description |
|--------|------|-------------|
| POST | `/api/v1/consorcios/{id}/expenses` | Create expense |
| GET | `/api/v1/consorcios/{id}/expenses` | List expenses (filters: period, type, concept, provider) |
| GET | `/api/v1/consorcios/{id}/expenses/{expense_id}` | Get expense detail with version history |
| PUT | `/api/v1/consorcios/{id}/expenses/{expense_id}` | Update expense (appends new version if period OPEN) |
| DELETE | `/api/v1/consorcios/{id}/expenses/{expense_id}` | Tombstone expense (if period OPEN) |
| GET | `/api/v1/categories` | List categories |
| POST | `/api/v1/categories` | Create category |
| GET | `/api/v1/concepts` | List concepts |
| POST | `/api/v1/concepts` | Create concept |
| GET | `/api/v1/providers` | List providers |
| POST | `/api/v1/providers` | Create provider |

## 5. Domain Events

```rust
enum ExpenseEvent {
    ExpenseCreated { expense_id, consorcio_id, period_code, cost, expense_type },
    ExpenseUpdated { expense_id, previous_version, new_version, diff },
    ExpenseTombstoned { expense_id, version },
    ExpenseApproved { expense_id, approved_by },      // For EXTRAORDINARIA
    ExpenseRejected { expense_id, rejected_by, reason },
}
```

## 6. Dependencies

- **Depends on**: consorcio (Consorcio, Period), invoices (Invoice)
- **Depended on by**: debt (Liquidación prorrateo)

## 7. BDD Scenarios Overview

- Record ordinary expense with full data
- Record extraordinary expense (auto PENDING_APPROVAL)
- Approve/reject extraordinary expense
- Multi-term expense: split across periods
- Expense immutability after period CLOSED
- Tombstone (logical delete) when period OPEN
- Filter expenses by period, type, concept, provider
- Create/list categories, concepts, providers
- Hash chain verification on version history
