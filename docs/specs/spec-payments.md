# SPEC — Payments Module

> **Status: DRAFT** | **Module: payments** | **Phase 1**

## 1. Purpose

Manages payment registration from unit owners. A payment reduces the unit's debt for a given period. Supports cash (with optional voucher) and other payment methods. Auto-generates Recibos B/C for each payment. Payments are immutable after the period is archived.

## 2. Domain Model

### Payment
```
Payment
├── id: Uuid
├── consorcio_id: FK
├── unit_id: FK → UnidadFuncional
├── period_code: YYYYMM
├── payment_date: Date
├── amount: Money              # Always positive
├── method: PaymentMethod      # CASH | TRANSFER | DEPOSIT | MERCADOPAGO | OTHER
├── has_voucher: bool          # true if receipt/voucher provided
├── voucher_ref: Option<String>  # Voucher number or reference
├── recibo_id: Option<FK → Recibo>  # Auto-generated Recibo B/C
├── notes: Option<String>
├── status: PaymentStatus (ACTIVE | REVERSED)
├── hash: String
├── version: u32
├── created_at: Timestamp
├── created_by: FK → User
└── tombstone: bool
```

### PaymentMethod
```
PaymentMethod enum:
  CASH         — cash payment, may or may not have physical voucher
  TRANSFER     — bank/electronic transfer
  DEPOSIT      — bank deposit
  MERCADOPAGO  — MercadoPago (Phase 2 integration)
  OTHER        — any other method
```

### Value Objects
```
PaymentStatus enum:
  ACTIVE    — payment is valid and applied to debt
  REVERSED  — payment was reversed (creates compensating entry)
```

## 3. Invariants

| # | Invariant |
|---|-----------|
| I1 | Payment amount MUST be > 0.00 |
| I2 | Payment must reference a valid period that is OPEN or CLOSED (not ARCHIVED) |
| I3 | Payment must reference a valid unit in the same consorcio |
| I4 | When has_voucher = false AND method = CASH, a warning flag is set (NO_VOUCHER) |
| I5 | Payment cannot be created/updated once the parent period is ARCHIVED |
| I6 | Payment reversal creates a new REVERSED payment entry, never updates the original (append-only) |
| I7 | When payment is created, a Recibo B or C is auto-generated (determined by consorcio config) |
| I8 | If payment is REVERSED, the linked recibo is also ANULADO |
| I9 | payment_date cannot be in the future |
| I10 | A payment's unit must exist in the consorcio |

## 4. API Contract Summary

| Method | Path | Description |
|--------|------|-------------|
| POST | `/api/v1/consorcios/{id}/pagos` | Register payment |
| GET | `/api/v1/consorcios/{id}/pagos` | List payments (filters: unit, period, method, status) |
| GET | `/api/v1/consorcios/{id}/pagos/{pago_id}` | Get payment detail |
| POST | `/api/v1/consorcios/{id}/pagos/{pago_id}/reverse` | Reverse payment |
| GET | `/api/v1/consorcios/{id}/unidades/{uf_id}/saldos` | Get unit balance summary |
| GET | `/api/v1/consorcios/{id}/unidades/{uf_id}/saldos/history` | Get unit payment history |

## 5. Payment Application to Debt

```
When a payment is created:
  1. Validate period is not ARCHIVED
  2. Validate unit belongs to consorcio
  3. Store payment with status ACTIVE
  4. Auto-generate Recibo B or C (depending on consorcio's IVA condition vs unit owner's IVA condition)
  5. Emit PaymentCreated event
  6. Debt engine reads PaymentCreated event → includes in payments_applied on next liquidación calculation

When a payment is reversed:
  1. Original payment's status is NOT modified
  2. New payment entry created with amount = original.amount, status = REVERSED
  3. Linked recibo status → ANULADO
  4. Emit PaymentReversed event
  5. Debt engine applies reversal (subtracts from payments_applied)
```

## 6. Domain Events

```rust
enum PaymentEvent {
    PaymentCreated { payment_id, unit_id, period_code, amount, method, recibo_id },
    PaymentReversed { original_payment_id, reversal_payment_id, reason },
}
```

## 7. Dependencies

- **Depends on**: consorcio (UnidadFuncional, Period), invoices (Recibo generation)
- **Depended on by**: debt (payments_applied calculation)

## 8. BDD Scenarios Overview

- Register cash payment with voucher
- Register cash payment without voucher (NO_VOUCHER flag set)
- Register transfer payment
- Register deposit payment
- Payment amount must be positive (validation)
- Cannot pay archived period (validation)
- Auto-generate Recibo B on payment
- Auto-generate Recibo C for consorcio exento
- Payment reversal creates REVERSED entry (append-only)
- Reversed payment → recibo ANULADO
- Payment cannot have future date
- List payments filtered by unit, period, method
- Unit balance summary: total paid, outstanding
- Payment history per unit across periods
