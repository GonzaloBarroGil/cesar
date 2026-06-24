# SPEC — Invoices Module

> **Status: DRAFT** | **Module: invoices** | **Phase 1**

## 1. Purpose

Manages ARCA-compliant billing documents: Factura A (001), Factura B (006), Factura C (011), Factura A con leyenda (051), Nota de Crédito, Nota de Débito, and Recibos. All data structures conform to RG 4290/2018, RG 4291/2018, RG 4004/2017, RG 4892/2020, RG 5614/2024, and RG 5762/2025.

## 2. Domain Model

### InvoiceType
```
InvoiceType enum:
  001 — FACTURA_A      (RI → RI, discriminates IVA)
  006 — FACTURA_B      (RI/Mono/Exento → CF/Exento/Mono, no discriminates)
  011 — FACTURA_C      (Any → CF/Exento, no discriminates)
  051 — FACTURA_A_RET  (RI with fiscal inconsistencies → RI, discriminates, leyenda "OPERACIÓN SUJETA A RETENCIÓN")
```

### Invoice
```
Invoice
├── id: Uuid
├── consorcio_id: FK
├── tipo_comprobante: InvoiceType
├── punto_venta: u16         # 4-5 digits
├── numero_comprobante: u32   # 8-digit sequential
├── cae: CAE                  # Código de Autorización Electrónico (RG 4291 Art. 12)
├── cae_vencimiento: Date     # CAE expiry
├── fecha_emision: Date
├── fecha_vencimiento: Option<Date>
├── emisor_cuit: CUIT
├── emisor_razon_social: String
├── emisor_domicilio: String
├── emisor_condicion_iva: IvaCondition
├── emisor_iibb: Option<String>       # Ingresos Brutos number
├── emisor_inicio_actividades: Date
├── receptor_cuit: Option<CUIT>
├── receptor_razon_social: Option<String>
├── receptor_domicilio: Option<String>
├── receptor_condicion_iva: IvaCondition
├── items: Vec<InvoiceLine>
├── neto_gravado_21: Money
├── iva_21: Money
├── neto_gravado_105: Money
├── iva_105: Money
├── neto_gravado_27: Money
├── iva_27: Money
├── neto_exento: Money
├── neto_no_gravado: Money
├── otros_impuestos: Vec<TaxLine>
├── importe_total: Money
├── iva_contenido: Money               # RG 5614/2024
├── qr_code: String                    # RG 4892/2020
├── adicionales_rg: Map<String,String>  # RG 4004 fields (17, 18.1, 18.2)
├── leyenda: Option<String>            # "OPERACIÓN SUJETA A RETENCIÓN" | "PAGO EN CBU INFORMADA"
├── status: InvoiceStatus (ACTIVA | ANULADA)
├── hash: String
├── version: u32
├── created_at: Timestamp
├── created_by: FK → User
└── tombstone: bool
```

### InvoiceLine
```
InvoiceLine
├── id: Uuid
├── invoice_id: FK
├── orden: u16
├── descripcion: String
├── cantidad: Decimal
├── unidad_medida: String         # "unidades", "kg", "litros", "horas"
├── precio_unitario: Money        # Net of IVA
├── subtotal: Money               # cantidad × precio_unitario
├── alicuota_iva: IvaRate         # 21 | 10.5 | 27 | 0 | EXENTO
└── importe_iva: Money
```

### NotaCredito / NotaDebito
```
NotaCredito (same as Invoice, plus:)
├── comprobante_asociado_tipo: InvoiceType
├── comprobante_asociado_punto_venta: u16
├── comprobante_asociado_numero: u32
└── motivo: AdjustmentReason  # RETURN | DISCOUNT | CANCELLATION | ERROR | POST_BILLING_DISCOUNT

NotaDebito (same as Invoice, plus:)
├── comprobante_asociado_tipo: InvoiceType
├── comprobante_asociado_punto_venta: u16
├── comprobante_asociado_numero: u32
└── motivo: AdjustmentReason  # ADDITIONAL_CHARGE | PRICE_ADJUSTMENT | INTEREST | OTHER
```

### Recibo
```
Recibo
├── id: Uuid
├── consorcio_id: FK
├── tipo_comprobante: ReceiptType  # 009 (RECIBO_B) | 015 (RECIBO_C)
├── punto_venta: u16
├── numero_comprobante: u32
├── fecha_emision: Date
├── fecha_pago: Date
├── importe_pagado: Money
├── medio_pago: String             # "EFECTIVO", "TRANSFERENCIA", "DEPOSITO"
├── factura_asociada_id: FK → Invoice   # Which invoice this recibo pays
├── liquidacion_ref: Option<FK → Liquidacion>
├── status: ReciboStatus (ACTIVO | ANULADO)
├── hash: String
├── version: u32
├── created_at: Timestamp
└── tombstone: bool
```

### Value Objects
```
CAE      — String, alphanumeric, CAE or CAEA format
TaxLine  — { concepto: String, importe: Money }
IvaRate  — enum { VEINTIUNO(21), DIEZ_COMA_CINCO(10.5), VEINTISIETE(27), CERO(0), EXENTO }
```

## 3. Invariants

| # | Invariant | Legal Basis |
|---|-----------|-------------|
| I1 | Factura A (001) requires receptor_cuit populated and receptor_condicion_iva = RI | RG 4290 Art. 3 |
| I2 | Factura B/C: receptor_cuit is conditional (required if >= $5,000 or wholesale) | RG 1415 AX II |
| I3 | CAE is required for all electronic invoices | RG 4291 Art. 12 |
| I4 | CAE must be unique across the system | — |
| I5 | importe_total = sum of neto_gravado_* + sum of iva_* + neto_exento + neto_no_gravado + sum of otros_impuestos | — |
| I6 | iva_contenido = sum of all iva_* fields | RG 5614/2024 |
| I7 | NotaCredito/Debito must reference an existing, active invoice | RG 4291 Art. 8 |
| I8 | NotaCredito/Debito must be emitted from the same punto_venta as the referenced invoice | RG 4291 Art. 8 |
| I9 | NotaCredito can cancel at most the remaining amount of the original invoice | — |
| I10 | Recibo must reference an existing invoice or liquidación | — |
| I11 | Invoice (001/006/011/051) numero_comprobante must be sequential per punto_venta per tipo_comprobante | — |
| I12 | Anulación is via status change, not deletion | P3 |
| I13 | QR code must be generated for every invoice (representation) | RG 4892/2020 |
| I14 | For locación inmuebles: adicionales_rg must include codes 17, 18.1, 18.2 | RG 4004/2017 |

## 4. API Contract Summary

| Method | Path | Description |
|--------|------|-------------|
| POST | `/api/v1/consorcios/{id}/invoices` | Create invoice (001/006/011/051) |
| GET | `/api/v1/consorcios/{id}/invoices` | List invoices (filters: tipo, status, date range) |
| GET | `/api/v1/consorcios/{id}/invoices/{invoice_id}` | Get invoice detail |
| PUT | `/api/v1/consorcios/{id}/invoices/{invoice_id}` | Update invoice (appends new version) |
| DELETE | `/api/v1/consorcios/{id}/invoices/{invoice_id}` | Tombstone invoice |
| POST | `/api/v1/consorcios/{id}/invoices/{invoice_id}/nota-credito` | Issue Nota de Crédito |
| POST | `/api/v1/consorcios/{id}/invoices/{invoice_id}/nota-debito` | Issue Nota de Débito |
| POST | `/api/v1/consorcios/{id}/recibos` | Create Recibo |
| GET | `/api/v1/consorcios/{id}/recibos` | List Recibos |
| POST | `/api/v1/invoices/cae-validate` | Validate CAE against ARCA (adapter call) |

## 5. Domain Events

```rust
enum InvoiceEvent {
    InvoiceCreated { invoice_id, tipo, cae, importe_total },
    InvoiceAnulado { invoice_id },
    NotaCreditoIssued { nc_id, original_invoice_id, importe },
    NotaDebitoIssued { nd_id, original_invoice_id, importe },
    ReciboCreated { recibo_id, invoice_id, importe_pagado },
}
```

## 6. Dependencies

- **Depends on**: consorcio (Consorcio)
- **Depended on by**: expenses (invoice_id link), debt (liquidación references), incomes-outputs

## 7. BDD Scenarios Overview

- Create Factura A (full ARCA fields, receptor RI, CAE present)
- Create Factura B for consumidor final (no IVA discrimination)
- Create Factura C for consorcio exento
- Receptor CUIT required for ≥ $5,000 in Factura B
- CAE uniqueness validation
- QC code auto-generation
- IVA Contenido auto-calculation (RG 5614)
- Nota Crédito referencing original with same punto_venta
- Nota Débito for additional charges
- NC cannot exceed remaining amount
- Recibo linked to invoice/liquidación
- Sequential numbering per punto_venta
- Status change (ACTIVA → ANULADA) preserves history

### 7. Presentation Requirements

- **RG 5614/2024 — IVA Contenido label:** The PDF representation and any digital
  rendering of the invoice MUST include a visible label `"IVA Contenido"` with
  the computed `iva_contenido` amount, referencing RG 5614/2024. This is a
  presentation-layer requirement; the domain model already computes and stores
  `iva_contenido` on every invoice.

- **RG 4892/2020 — QR code:** All invoice representations must include a QR code
  linking to the invoice's ARCA web verification page.
