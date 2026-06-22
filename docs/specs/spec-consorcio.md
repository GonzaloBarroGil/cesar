# SPEC — Consorcio Module

> **Status: DRAFT** | **Module: consorcio** | **Phase 1**

## 1. Purpose

Core configuration module. Manages consorcio registration, unidad funcional configuration (percentages, exemptions), propietario registry, period lifecycle, and Reglamento de Copropiedad data. This is the foundation all other modules depend on.

## 2. Domain Model

### Consorcio
```
Consorcio
├── id: Uuid
├── cuit: CUIT            # 11-digit tax ID with checksum validation
├── razon_social: RazonSocial  # Non-empty string ≤ 200 chars
├── domicilio: Domicilio       # Non-empty string ≤ 300 chars
├── admin_matricula: Option<Matricula>  # CABA Ley 941 number
├── fiscal_year_start: Month  # 1-12
├── late_interest_rate: Percentage  # Annual punitive rate, default Banco Nación tasa activa
├── round_off_limit: Money  # e.g., 0.50
├── status: ConsorcioStatus (ACTIVE | INACTIVE)
├── created_at: Timestamp
└── updated_at: Timestamp
```

### UnidadFuncional
```
UnidadFuncional
├── id: Uuid
├── consorcio_id: FK
├── code: UfCode       # "1A", "PB 2", etc., unique per consorcio
├── percentage: Percentage  # CCC Art. 2056(f), 2 decimal places
├── floor: Option<u16>
├── apartment: Option<String>
├── current_owner_id: FK → Propietario
├── current_tenant_id: Option<FK → Propietario>
├── expense_exemptions: Vec<Exemption>  # Per expense_group
└── status: UfStatus (ACTIVE | INACTIVE)

Exemption
├── expense_group: String   # "A", "B", "C", etc.
└── reason: String          # "Planta baja sin acceso a ascensor"
```

### Propietario
```
Propietario
├── id: Uuid
├── tax_id: TaxId          # CUIT(11) | CUIL(11) | DNI(8) enum
├── name: String           # Non-empty
├── email: String          # Valid email
├── phone: Option<String>
├── iva_condition: IvaCondition  # RI, EXENTO, MONOTRIBUTISTA, CF
├── signature_hash: Option<String>  # SHA-256 of digital sig for Libro de Firmas
├── created_at: Timestamp
└── updated_at: Timestamp
```

### Period
```
Period
├── id: Uuid
├── consorcio_id: FK
├── code: YYYYMM       # "202606", unique per consorcio
├── start_date: Date   # Period start
├── end_date: Date     # Period end
├── due_date: Date     # Payment deadline for expensas
├── status: PeriodStatus (OPEN | CLOSED | ARCHIVED)
├── closed_at: Option<Timestamp>
├── created_at: Timestamp
└── updated_at: Timestamp
```

## 3. Enums & Value Objects

```rust
// Value objects with compile-time validation
CUIT     — 11 digits, last digit is mod-11 checksum, format "##-########-#"
RazonSocial — non-empty, ≤200 chars
Matricula  — CABA format "MAT-###-#####", non-empty
Month      — u8, 1..=12
Percentage — Decimal, 0.00..=100.00, 2 decimal places
YYYYMM     — String, "YYYYMM" format validated (year 2000-2099, month 01-12)
UfCode     — non-empty, unique within consorcio
TaxId      — enum { CUIT(11 digits), CUIL(11 digits), DNI(8 digits) }
IvaCondition — enum { ResponsableInscripto, Exento, Monotributista, ConsumidorFinal }

// Status enums
ConsorcioStatus — ACTIVE | INACTIVE
UfStatus        — ACTIVE | INACTIVE
PeriodStatus    — OPEN | CLOSED | ARCHIVED
```

## 4. Invariants

| # | Invariant | Legal Basis |
|---|-----------|-------------|
| I1 | Unit percentages within a consorcio MUST sum to exactly 100.00% | CCC Art. 2056(f) |
| I2 | CUIT MUST pass mod-11 checksum validation | AFIP/ARCA |
| I3 | Period codes MUST be unique per consorcio and in YYYYMM format | — |
| I4 | A period can only transition OPEN → CLOSED → ARCHIVED (no skipping, no reversing) | — |
| I5 | An archived period cannot be modified by any module | — |
| I6 | A UF cannot be deleted if it has associated liquidaciones | — |
| I7 | A consorcio cannot be deleted if it has any period with liquidaciones | — |
| I8 | iva_condition on a propietario determines what invoice type (A/B/C) is issued | RG 4290 Art. 3 |
| I9 | Exemption expense_groups must match the groups defined at consorcio level | — |
| I10 | A UF cannot have its percentage modified if the current period has started processing | — |

## 5. API Contract Summary

| Method | Path | Description |
|--------|------|-------------|
| POST | `/api/v1/consorcios` | Register new consorcio |
| GET | `/api/v1/consorcios/{id}` | Get consorcio detail |
| PUT | `/api/v1/consorcios/{id}` | Update consorcio config |
| GET | `/api/v1/consorcios/{id}/unidades-funcionales` | List UFs |
| PUT | `/api/v1/consorcios/{id}/unidades-funcionales` | Bulk update UF config (percentages, exemptions) |
| POST | `/api/v1/consorcios/{id}/propietarios` | Register propietario |
| GET | `/api/v1/consorcios/{id}/propietarios` | List propietarios |
| GET | `/api/v1/consorcios/{id}/periodos` | List periods |
| POST | `/api/v1/consorcios/{id}/periodos` | Open new period |
| PUT | `/api/v1/consorcios/{id}/periodos/{code}/close` | Close period |
| PUT | `/api/v1/consorcios/{id}/periodos/{code}/archive` | Archive period |

## 6. Dependencies

- **Depends on**: nothing (foundation module)
- **Depended on by**: expenses, invoices, debt, payments, incomes-outputs

## 7. BDD Scenarios

- Percentage sum invariant (100.00% exactly)
- CUIT checksum validation
- Period lifecycle OPEN → CLOSED → ARCHIVED
- UF exemption configuration per expense group
- Owner registration with IVA condition
- Period cannot be archived with open liquidaciones
- UF percentage lock during active processing
