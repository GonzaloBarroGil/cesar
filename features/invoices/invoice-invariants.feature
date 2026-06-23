Feature: Invoice Common Invariants
  As a financial auditor
  I want all invoices to enforce ARCA-mandated structural invariants
  So that every document is legally valid and computationally consistent

  Background:
    Given the consorcio "Torre Norte" exists with CUIT "30-71023046-9"
    And the consorcio has condicion_iva "RI" (Responsable Inscripto)
    And the consorcio has punto_venta "00004" assigned
    And the consorcio has periodo_fiscal "2025-06" in state "ABIERTO"
    And a receptor exists with CUIT "30-52234567-1" and condicion_iva "RI"

  # --- I3: CAE required for all electronic invoices ---

  @legal-requirement
  Scenario: Invoice cannot be created without CAE
    When I attempt to create a Factura A without a CAE value
    Then the creation is rejected with error "CAE_REQUIRED"
    And the error references legal basis "RG 4291 Art. 12"

  @legal-requirement
  Scenario Outline: Every invoice type requires CAE
    When I attempt to create a invoice of type "<tipo>" without a CAE
    Then the creation is rejected with error "CAE_REQUIRED"

    Examples:
      | tipo |
      | 001  |
      | 006  |
      | 011  |
      | 051  |

  # --- I4: CAE uniqueness ---

  @legal-requirement
  Scenario: CAE must be unique across the system
    Given an existing Factura A with CAE "75321098765432100"
    When I attempt to create another Factura A with CAE "75321098765432100"
    Then the creation is rejected with error "CAE_DUPLICATE"
    And the error details reference the existing invoice_id

  @edge-case
  Scenario: Different invoices may have different valid CAEs
    Given an existing Factura A with CAE "75321098765432100"
    When I create a Factura A with CAE "75321098765432101"
    Then the Factura A is created successfully

  # --- CAE format validation ---

  @edge-case
  Scenario: CAE must be alphanumeric
    When I attempt to create a Factura A with CAE "CAE-1234!@#$"
    Then the creation is rejected with error "INVALID_CAE_FORMAT"
    And the error details mention "CAE must be alphanumeric"

  @edge-case
  Scenario Outline: Valid CAE format examples
    When I create a Factura A with CAE "<cae>"
    Then the Factura A is created successfully

    Examples:
      | cae                     |
      | 75321098765432101        |
      | 75321098765432CAE        |
      | ABCDEFGHIJKLMNOP        |

  @edge-case
  Scenario Outline: Invalid CAE format examples
    When I attempt to create a Factura A with CAE "<cae>"
    Then the creation is rejected with error "INVALID_CAE_FORMAT"

    Examples:
      | cae              |
      | 12345            |
      | CAE-1234         |
      |                   |
      | A B C D E        |

  @edge-case
  Scenario: CAE expiry date must be after emission date
    When I attempt to create a Factura A with:
      | campo            | valor          |
      | fecha_emision    | 2025-06-20     |
      | cae              | ABC123DEF456   |
      | cae_vencimiento  | 2025-06-10     |
    Then the creation is rejected with error "CAE_ALREADY_EXPIRED"

  @edge-case
  Scenario: CAE expiry date on same day as emission is valid
    When I create a Factura A with:
      | campo            | valor          |
      | fecha_emision    | 2025-06-20     |
      | cae              | ABC123DEF456   |
      | cae_vencimiento  | 2025-06-20     |
    Then the Factura A is created successfully

  # --- I5: importe_total = sum of all components ---

  @legal-requirement
  Scenario: importe_total is auto-calculated from all components
    When I create a Factura A with:
      | campo               | valor     |
      | neto_gravado_21     | 10000.00  |
      | iva_21              | 2100.00   |
      | neto_gravado_105    | 5000.00   |
      | iva_105             | 525.00    |
      | neto_exento         | 1000.00   |
      | neto_no_gravado     | 500.00    |
      | otros_impuestos     | [{ "concepto": "IIBB CABA", "importe": 300.00 }] |
    Then importe_total equals 19425.00

  @legal-requirement
  Scenario: importe_total invariant is enforced on creation
    Given the domain validates a Factura A
    When the provided importe_total is 1000.00 but computed total is 1210.00
    Then the creation is rejected with error "IMPORTE_TOTAL_MISMATCH"
    And the error details contain the computed value 1210.00

  @legal-requirement
  Scenario: importe_total with complex multi-rate items
    Given items:
      | descripcion | cantidad | precio_unitario | alicuota_iva |
      | Item 21%    | 2        | 1000.00         | 21           |
      | Item 10.5%  | 1        | 500.00          | 10.5         |
      | Item 27%    | 1        | 800.00          | 27           |
      | Item exento | 3        | 200.00          | EXENTO        |
    When the Factura A is computed
    Then neto_gravado_21 equals 2000.00
    And iva_21 equals 420.00
    And neto_gravado_105 equals 500.00
    And iva_105 equals 52.50
    And neto_gravado_27 equals 800.00
    And iva_27 equals 216.00
    And neto_exento equals 600.00
    And importe_total equals 4588.50

  # --- I6: iva_contenido = sum of iva_* fields (RG 5614/2024) ---

  @legal-requirement
  Scenario: iva_contenido is automatically computed per RG 5614
    Given items:
      | descripcion | cantidad | precio_unitario | alicuota_iva |
      | Item A      | 1        | 10000.00        | 21           |
      | Item B      | 1        | 5000.00         | 10.5         |
      | Item C      | 1        | 3000.00         | 27           |
    When the Factura A is created
    Then iva_21 equals 2100.00
    And iva_105 equals 525.00
    And iva_27 equals 810.00
    And iva_contenido equals 3435.00

  @legal-requirement
  Scenario: iva_contenido display label per RG 5614
    Given a Factura A with items having IVA
    When the invoice is rendered
    Then the leyenda or display includes "IVA Contenido" with the computed amount
    And the label references "RG 5614/2024"

  # --- InvoiceLine subtotal = cantidad × precio_unitario ---

  @edge-case
  Scenario: InvoiceLine subtotal is computed as cantidad times precio_unitario
    Given items:
      | descripcion | cantidad | precio_unitario | alicuota_iva |
      | Item X      | 5        | 150.00          | 21           |
    When the InvoiceLine subtotal is computed
    Then subtotal equals 750.00
    And importe_iva equals 157.50

  @edge-case
  Scenario Outline: InvoiceLine subtotal with various quantities and prices
    Given an item with cantidad "<cantidad>" and precio_unitario "<precio>" and alicuota_iva 21
    When the InvoiceLine is computed
    Then subtotal equals "<subtotal>"
    And importe_iva equals "<iva>"

    Examples:
      | cantidad | precio   | subtotal    | iva       |
      | 1.5      | 100.00   | 150.00      | 31.50     |
      | 0.5      | 1000.00  | 500.00      | 105.00    |
      | 100      | 1.00     | 100.00      | 21.00     |
      | 1        | 0.01     | 0.01        | 0.00      |
      | 0        | 100.00   | 0.00        | 0.00      |

  @edge-case
  Scenario: InvoiceLine with zero quantity is valid but subtotal must be zero
    Given an item with cantidad 0 and precio_unitario 100.00
    When the InvoiceLine is created
    Then subtotal equals 0.00
    And importe_iva equals 0.00

  @edge-case
  Scenario: InvoiceLine with negative quantity is rejected
    When I attempt to create an InvoiceLine with cantidad -1
    Then the line is rejected with error "INVALID_QUANTITY"
    And the error details mention "cantidad must be non-negative"

  @edge-case
  Scenario: InvoiceLine with negative precio_unitario is rejected
    When I attempt to create an InvoiceLine with precio_unitario -100.00
    Then the line is rejected with error "INVALID_PRICE"
    And the error details mention "precio_unitario must be non-negative"

  # --- IVA Rate validation ---

  @legal-requirement
  Scenario Outline: Valid IVA rates are accepted
    When I create an InvoiceLine with alicuota_iva "<rate>"
    Then the line is created successfully

    Examples:
      | rate  |
      | 21    |
      | 10.5  |
      | 27    |
      | 0     |
      | EXENTO |

  @edge-case
  Scenario Outline: Invalid IVA rates are rejected
    When I attempt to create an InvoiceLine with alicuota_iva "<rate>"
    Then the line is rejected with error "INVALID_IVA_RATE"

    Examples:
      | rate  |
      | 15    |
      | 19    |
      | 33    |
      | -1    |
      | NONE  |

  # --- I11: Sequential numbering per punto_venta per tipo_comprobante ---

  @legal-requirement
  Scenario: Invoice numbers are sequential within tipo_comprobante and punto_venta
    Given existing Factura A with numero_comprobante 1 at punto_venta 4
    When I create a new Factura A at punto_venta 4
    Then numero_comprobante is 2

  @legal-requirement
  Scenario: Invoice numbering is independent per tipo_comprobante
    Given existing Factura A with numero_comprobante 5 at punto_venta 4
    And existing Factura B with numero_comprobante 3 at punto_venta 4
    When I create a new Factura B at punto_venta 4
    Then numero_comprobante is 4
    And the Factura A numbering is unaffected

  @legal-requirement
  Scenario: Invoice numbering is independent per punto_venta
    Given existing Factura A with numero_comprobante 10 at punto_venta 4
    And existing Factura A with numero_comprobante 5 at punto_venta 5
    When I create a new Factura A at punto_venta 5
    Then numero_comprobante is 6
    And the punto_venta 4 numbering is unaffected

  @edge-case
  Scenario: First invoice of a tipo_comprobante starts at 1
    Given no Factura A exists at punto_venta 4
    When I create the first Factura A at punto_venta 4
    Then numero_comprobante is 1

  @legal-requirement
  Scenario: NotaCredito numbering is separate from Factura numbering
    Given existing Factura A with numero_comprobante 3 at punto_venta 4
    And existing NotaCredito with numero_comprobante 2 at punto_venta 4
    When I create a new NotaCredito at punto_venta 4
    Then numero_comprobante is 3

  # --- I12: Anulación via status change, not deletion ---

  @legal-requirement
  Scenario: Invoice is anulado by status change
    Given an existing Factura A in status "ACTIVA"
    When I anular the Factura A
    Then the Factura A status changes to "ANULADA"
    And the Factura A still exists in the system
    And a domain event InvoiceAnulado is emitted

  @legal-requirement
  Scenario: Anulado invoice preserves all original data
    Given an existing Factura A in status "ACTIVA" with:
      | campo               | valor                |
      | cae                 | ORIGINAL-CAE-12345    |
      | importe_total       | 65000.00              |
      | items               | 3 items               |
    When I anular the Factura A
    Then the status is "ANULADA"
    And cae remains "ORIGINAL-CAE-12345"
    And importe_total remains 65000.00
    And all 3 items are preserved

  @legal-requirement
  Scenario: Anulado invoice cannot be anulado again
    Given an existing Factura A in status "ANULADA"
    When I attempt to anular the Factura A
    Then the operation is rejected with error "INVOICE_ALREADY_ANULADA"

  @legal-requirement
  Scenario: Anulado invoice cannot be modified
    Given an existing Factura A in status "ANULADA"
    When I attempt to update any field of the Factura A
    Then the operation is rejected with error "CANNOT_MODIFY_ANULADA_INVOICE"

  @edge-case
  Scenario: Anulado invoice cannot have NotaCredito issued against it
    Given an existing Factura A in status "ANULADA"
    When I attempt to issue a NotaCredito against it
    Then the operation is rejected with error "REFERENCED_INVOICE_ANULADA"

  @edge-case
  Scenario: Anulado invoice cannot have NotaDebito issued against it
    Given an existing Factura A in status "ANULADA"
    When I attempt to issue a NotaDebito against it
    Then the operation is rejected with error "REFERENCED_INVOICE_ANULADA"

  # --- I13: QR code generation (RG 4892/2020) ---

  @legal-requirement
  Scenario: QR code is auto-generated for every invoice
    When I create a Factura A
    Then the qr_code field is not empty
    And qr_code is a valid base64-encoded image string

  @legal-requirement
  Scenario: QR code contains ARCA verification URL
    When I create a Factura A with CAE "75321098765432109"
    Then the QR code payload includes the verification URL "https://www.afip.gob.ar/fe/qrtest"

  @legal-requirement
  Scenario: QR code contains required fields per RG 4892
    Given a Factura A with:
      | campo            | valor                |
      | cae              | 75321098765432109     |
      | fecha_emision    | 2025-06-15            |
      | importe_total    | 65000.00              |
    When the QR code is generated
    Then the QR payload includes:
      | field        | value                 |
      | ver          | 1                     |
      | fecha        | 2025-06-15            |
      | cuit         | 30-71023046-9         |
      | ptoVta       | 4                     |
      | tipoCmp      | 1                     |
      | nroCmp       | 1                     |
      | importe      | 65000.00              |
      | moneda       | ARS                   |
      | ctz          | 1.00                  |
      | tipoDocRec   | 80                    |
      | nroDocRec    | 30522345671           |
      | codAutorizacion | 75321098765432109  |

  @legal-requirement
  Scenario Outline: QR code generated for all invoice types
    When I create an invoice of type "<tipo>"
    Then the qr_code field is not empty

    Examples:
      | tipo |
      | 001  |
      | 006  |
      | 011  |
      | 051  |

  # --- Audit trail (P3) ---

  @legal-requirement
  Scenario: Invoice creation produces immutable event with hash
    When I create a Factura A
    Then an InvoiceCreated domain event is emitted
    And the event contains the invoice_id, tipo, cae, and importe_total
    And the invoice has a non-empty hash field
    And the invoice version is 1

  @legal-requirement
  Scenario: Invoice anulación appends new version without deleting
    Given an existing Factura A with version 1 and hash "abc123"
    When I anular the Factura A
    Then version is incremented to 2
    And the original hash "abc123" is preserved for version 1
    And a new hash is generated for version 2
    And a new domain event InvoiceAnulado is appended

  # --- Tombstone (P3) ---

  @legal-requirement
  Scenario: Invoice deletion is via tombstone, not hard delete
    Given an existing Factura A in status "ANULADA"
    When I tombstone the Factura A
    Then the Factura A is not removed from the database
    And the tombstone flag is set to true
    And the Factura A is excluded from all listing queries by default

  @legal-requirement
  Scenario: Active invoice cannot be tombstoned
    Given an existing Factura A in status "ACTIVA"
    When I attempt to tombstone the Factura A
    Then the operation is rejected with error "CANNOT_TOMBSTONE_ACTIVE_INVOICE"
