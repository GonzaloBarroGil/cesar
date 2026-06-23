Feature: Nota de Débito
  As a consorcio administrator
  I want to issue Nota de Débito against existing invoices
  So that I can properly document additional charges, price adjustments, interest, and other supplementary amounts

  Background:
    Given the consorcio "Torre Norte" exists with CUIT "30-71023046-9"
    And the consorcio has condicion_iva "RI" (Responsable Inscripto)
    And the consorcio has punto_venta "00004" assigned
    And a receptor exists with CUIT "30-52234567-1" and condicion_iva "RI"

  # --- I7: NotaDebito must reference existing active invoice ---

  @happy-path @legal-requirement
  Scenario: Issue NotaDebito referencing an active Factura A
    Given an existing active Factura A with:
      | campo               | valor                |
      | numero_comprobante  | 1                    |
      | punto_venta         | 4                    |
      | tipo_comprobante    | 001                  |
      | importe_total       | 60500.00             |
      | status              | ACTIVA               |
    When I issue a NotaDebito with:
      | campo                              | valor              |
      | comprobante_asociado_tipo          | 001                |
      | comprobante_asociado_punto_venta   | 4                  |
      | comprobante_asociado_numero        | 1                  |
      | motivo                            | ADDITIONAL_CHARGE  |
      | cae                               | ND-75321098765433   |
      | cae_vencimiento                   | 2025-06-25         |
      | items                             | [{ "descripcion": "Cargo adicional por servicios extra", "cantidad": 1, "precio_unitario": 5000.00, "alicuota_iva": 21 }] |
    Then the NotaDebito is created successfully
    And comprobante_asociado_tipo equals "001"
    And comprobante_asociado_punto_venta equals 4
    And comprobante_asociado_numero equals 1

  @edge-case @legal-requirement
  Scenario: NotaDebito fails when referenced invoice does not exist
    When I attempt to issue a NotaDebito referencing a non-existent invoice:
      | comprobante_asociado_tipo         | 001  |
      | comprobante_asociado_punto_venta  | 4    |
      | comprobante_asociado_numero       | 8888 |
    Then the operation is rejected with error "REFERENCED_INVOICE_NOT_FOUND"
    And the error references legal basis "RG 4291 Art. 8"

  @edge-case @legal-requirement
  Scenario: NotaDebito fails when referenced invoice is ANULADA
    Given an existing Factura A in status "ANULADA" with numero_comprobante 5
    When I attempt to issue a NotaDebito referencing that invoice
    Then the operation is rejected with error "REFERENCED_INVOICE_ANULADA"
    And the error references legal basis "RG 4291 Art. 8"

  # --- I8: NotaDebito must be from same punto_venta ---

  @edge-case @legal-requirement
  Scenario: NotaDebito fails when punto_venta differs from referenced invoice
    Given an existing active Factura A with:
      | campo               | valor |
      | numero_comprobante  | 3     |
      | punto_venta         | 4     |
    When I attempt to issue a NotaDebito with:
      | comprobante_asociado_punto_venta  | 4    |
      | comprobante_asociado_numero       | 3    |
      And the NotaDebito's own punto_venta is 5
    Then the operation is rejected with error "PUNTO_VENTA_MUST_MATCH_REFERENCED_INVOICE"
    And the error references legal basis "RG 4291 Art. 8"

  @happy-path
  Scenario: NotaDebito succeeds when punto_venta matches
    Given an existing active Factura A with punto_venta 4
    When I issue a NotaDebito from punto_venta 4 referencing that invoice
    Then the NotaDebito is created successfully

  # --- AdjustmentReason classification for NotaDebito ---

  @happy-path
  Scenario Outline: NotaDebito with valid adjustment reasons
    Given an existing active Factura A with importe_total 60500.00
    When I issue a NotaDebito with motivo "<motivo>"
    Then the NotaDebito is created successfully
    And motivo equals "<motivo>"

    Examples:
      | motivo                  |
      | ADDITIONAL_CHARGE       |
      | PRICE_ADJUSTMENT        |
      | INTEREST                |
      | OTHER                   |

  @edge-case
  Scenario Outline: NotaDebito rejects NotaCredito reasons
    Given an existing active Factura A with importe_total 60500.00
    When I attempt to issue a NotaDebito with motivo "<motivo>"
    Then the operation is rejected with error "INVALID_ADJUSTMENT_REASON_FOR_ND"

    Examples:
      | motivo                    |
      | RETURN                    |
      | DISCOUNT                  |
      | CANCELLATION              |
      | ERROR                     |
      | POST_BILLING_DISCOUNT     |
      | INVALID_REASON            |

  # --- NotaDebito is not constrained by original invoice amount ---

  @legal-requirement
  Scenario: NotaDebito can exceed original invoice amount
    Given an existing active Factura A with importe_total 60500.00
    When I issue a NotaDebito with importe_total 100000.00
    Then the NotaDebito is created successfully
    And the original invoice amount is not a constraint

  @edge-case
  Scenario: NotaDebito for zero amount is invalid
    When I attempt to issue a NotaDebito with importe_total 0.00
    Then the operation is rejected with error "IMPORTE_TOTAL_MUST_BE_POSITIVE"

  @edge-case
  Scenario: NotaDebito for negative amount is invalid
    When I attempt to issue a NotaDebito with importe_total -500.00
    Then the operation is rejected with error "IMPORTE_TOTAL_MUST_BE_POSITIVE"

  # --- NotaDebito for interest charges ---

  @happy-path
  Scenario: NotaDebito with INTEREST reason for punitive interest
    Given an existing active Factura A with importe_total 60500.00
    And the invoice is 30 days past due with punitive interest calculated at 1275.00
    When I issue a NotaDebito with motivo "INTEREST" and importe_total 1275.00
    Then the NotaDebito is created successfully
    And motivo equals "INTEREST"
    And importe_total equals 1275.00

  # --- NotaDebito IVA treatment ---

  @legal-requirement
  Scenario: NotaDebito to Factura A must discriminate IVA
    Given an existing active Factura A (tipo 001) with IVA discriminated
    When I issue a NotaDebito with items having alicuota_iva 21
    Then the NotaDebito discriminates IVA
    And neto_gravado_21 reflects the line net amounts
    And iva_21 reflects the computed IVA

  # --- NotaDebito lifecycle ---

  @legal-requirement
  Scenario: NotaDebito can be anulado
    Given an existing NotaDebito in status "ACTIVA"
    When I anular the NotaDebito
    Then the status changes to "ANULADA"
    And a domain event InvoiceAnulado is emitted

  @edge-case
  Scenario: Anulado NotaDebito cannot be anulado again
    Given an existing NotaDebito in status "ANULADA"
    When I attempt to anular the NotaDebito
    Then the operation is rejected with error "INVOICE_ALREADY_ANULADA"

  # --- NotaDebito requires CAE ---

  @legal-requirement
  Scenario: NotaDebito requires CAE like any electronic invoice
    When I attempt to issue a NotaDebito without a CAE
    Then the operation is rejected with error "CAE_REQUIRED"
    And the error references legal basis "RG 4291 Art. 12"

  # --- NotaDebito QR code ---

  @legal-requirement
  Scenario: NotaDebito includes QR code
    Given an existing active Factura A
    When I issue a NotaDebito against it
    Then the qr_code field is not empty
    And qr_code is a valid QR representation per RG 4892/2020
