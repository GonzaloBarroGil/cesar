Feature: Recibo
  As a consorcio administrator
  I want to issue Recibos against invoices or liquidaciones
  So that I can document payment receipts compliant with ARCA regulations

  Background:
    Given the consorcio "Torre Norte" exists with CUIT "30-71023046-9"
    And the consorcio has condicion_iva "RI" (Responsable Inscripto)
    And the consorcio has punto_venta "00004" assigned
    And a receptor exists with CUIT "30-52234567-1" and condicion_iva "RI"

  # --- I10: Recibo must reference existing invoice or liquidación ---

  @happy-path @legal-requirement
  Scenario: Create Recibo B referencing an existing Factura A
    Given an existing active Factura A with:
      | campo               | valor                |
      | numero_comprobante  | 1                    |
      | punto_venta         | 4                    |
      | tipo_comprobante    | 001                  |
      | importe_total       | 60500.00             |
    When I create a Recibo B (tipo 009) with:
      | campo                    | valor             |
      | punto_venta              | 4                 |
      | fecha_emision            | 2025-06-18        |
      | fecha_pago               | 2025-06-18        |
      | importe_pagado           | 60500.00          |
      | medio_pago               | TRANSFERENCIA     |
      | factura_asociada_id      | [invoice_id]      |
    Then the Recibo is created successfully
    And tipo_comprobante is "009"
    And importe_pagado equals 60500.00
    And status is "ACTIVO"

  @happy-path
  Scenario: Create Recibo C referencing an existing liquidación
    Given an existing liquidación with id "liq-202506-001" and importe_total 45000.00
    When I create a Recibo C (tipo 015) with:
      | campo                    | valor                  |
      | punto_venta              | 4                      |
      | fecha_emision            | 2025-06-18             |
      | fecha_pago               | 2025-06-18             |
      | importe_pagado           | 45000.00               |
      | medio_pago               | EFECTIVO               |
      | liquidacion_ref          | liq-202506-001         |
    Then the Recibo is created successfully
    And tipo_comprobante is "015"
    And liquidacion_ref equals "liq-202506-001"

  @edge-case @legal-requirement
  Scenario: Recibo fails when no invoice or liquidación is referenced
    When I attempt to create a Recibo without factura_asociada_id and without liquidacion_ref
    Then the operation is rejected with error "RECIBO_REQUIRES_REFERENCE"
    And the error details mention "must reference an existing invoice or liquidación"

  @edge-case @legal-requirement
  Scenario: Recibo fails when referenced invoice does not exist
    When I attempt to create a Recibo with factura_asociada_id pointing to non-existent invoice
    Then the operation is rejected with error "REFERENCED_INVOICE_NOT_FOUND"

  @edge-case @legal-requirement
  Scenario: Recibo fails when referenced liquidación does not exist
    When I attempt to create a Recibo with liquidacion_ref pointing to non-existent liquidación
    Then the operation is rejected with error "REFERENCED_LIQUIDACION_NOT_FOUND"

  # --- Recibo B (009) and Recibo C (015) ---

  @happy-path
  Scenario Outline: Recibo type discrimination
    Given an existing active Factura A with importe_total 60500.00
    When I create a Recibo with tipo_comprobante "<tipo>" and receptor_condicion_iva "<condicion>"
    Then the Recibo is created successfully

    Examples:
      | tipo | condicion    |
      | 009  | RI           |
      | 009  | MONOTRIBUTISTA  |
      | 009  | EXENTO       |
      | 015  | CF           |
      | 015  | EXENTO       |

  @edge-case
  Scenario Outline: Invalid recibo types are rejected
    Given an existing active Factura A
    When I attempt to create a Recibo with tipo_comprobante "<tipo>"
    Then the operation is rejected with error "INVALID_RECIBO_TYPE"

    Examples:
      | tipo |
      | 001  |
      | 006  |
      | 011  |
      | 000  |
      | 999  |

  # --- Payment amount validation ---

  @edge-case
  Scenario: Recibo importe_pagado must be positive
    When I attempt to create a Recibo with importe_pagado 0.00
    Then the operation is rejected with error "IMPORTE_PAGADO_MUST_BE_POSITIVE"

  @edge-case
  Scenario: Recibo importe_pagado must not be negative
    When I attempt to create a Recibo with importe_pagado -1000.00
    Then the operation is rejected with error "IMPORTE_PAGADO_MUST_BE_POSITIVE"

  # --- Payment date validation ---

  @edge-case
  Scenario: Recibo fecha_pago cannot be in the future
    When I attempt to create a Recibo with fecha_pago "2099-12-31" and fecha_emision "2025-06-15"
    Then the operation is rejected with error "FECHA_PAGO_CANNOT_BE_FUTURE"

  @edge-case
  Scenario: Recibo fecha_pago same as fecha_emision is valid
    When I create a Recibo with fecha_pago "2025-06-15" and fecha_emision "2025-06-15"
    Then the Recibo is created successfully

  # --- Medio de pago ---

  @happy-path
  Scenario Outline: Recibo with valid medio_pago values
    Given an existing active Factura A with importe_total 5000.00
    When I create a Recibo with medio_pago "<medio>"
    Then the Recibo is created successfully
    And medio_pago equals "<medio>"

    Examples:
      | medio          |
      | EFECTIVO       |
      | TRANSFERENCIA  |
      | DEPOSITO       |

  @edge-case
  Scenario: Recibo with empty medio_pago is rejected
    Given an existing active Factura A
    When I attempt to create a Recibo with medio_pago ""
    Then the operation is rejected with error "MEDIO_PAGO_REQUIRED"

  # --- Recibo status transitions ---

  @legal-requirement
  Scenario: Recibo status transitions from ACTIVO to ANULADO
    Given an existing Recibo in status "ACTIVO"
    When I anular the Recibo
    Then the status changes to "ANULADO"
    And a domain event ReciboCreated is superseded by an anulación event

  @legal-requirement
  Scenario: Recibo anulación does not delete the record
    Given an existing Recibo in status "ACTIVO"
    When I anular the Recibo
    Then the Recibo still exists in the database
    And all original fields are preserved
    And the hash is preserved

  @edge-case
  Scenario: Anulado Recibo cannot be anulado again
    Given an existing Recibo in status "ANULADO"
    When I attempt to anular the Recibo
    Then the operation is rejected with error "RECIBO_ALREADY_ANULADO"

  @edge-case
  Scenario: Anulado Recibo cannot be modified
    Given an existing Recibo in status "ANULADO"
    When I attempt to modify any field of the Recibo
    Then the operation is rejected with error "CANNOT_MODIFY_ANULADO_RECIBO"

  # --- Audit trail (P3) ---

  @legal-requirement
  Scenario: Recibo creation produces immutable event with hash
    When I create a Recibo
    Then a ReciboCreated domain event is emitted with recibo_id, invoice_id, and importe_pagado
    And the Recibo has a non-empty hash field
    And the Recibo version is 1
    And tombstone is false

  @legal-requirement
  Scenario: Recibo anulación appends new version
    Given an existing Recibo with version 1
    When I anular the Recibo
    Then version is incremented to 2
    And a new hash is computed for version 2

  # --- Multiple Recibos for same invoice ---

  @happy-path
  Scenario: Multiple partial payments via Recibos on same invoice
    Given an existing active Factura A with importe_total 60500.00
    When I create a Recibo with importe_pagado 30000.00 referencing the Factura A
    Then the Recibo is created successfully
    When I create another Recibo with importe_pagado 30000.00 referencing the same Factura A
    Then the second Recibo is created successfully
    And a third Recibo with importe_pagado 500.00 is also created successfully

  @happy-path
  Scenario: Recibo can reference both invoice and liquidación
    Given an existing active Factura A with importe_total 60500.00
    And an existing liquidación with id "liq-202506-001"
    When I create a Recibo with:
      | factura_asociada_id  | [invoice_id]         |
      | liquidacion_ref       | liq-202506-001       |
      | importe_pagado        | 60500.00             |
    Then the Recibo is created successfully
    And it references both the invoice and the liquidación

  # --- Recibo QR code ---

  @legal-requirement
  Scenario: Recibo includes QR code where applicable
    Given an existing active Factura A
    When I create a Recibo referencing it
    Then the Recibo may optionally include a QR code for the payment confirmation
