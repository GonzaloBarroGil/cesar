Feature: Nota de Crédito
  As a consorcio administrator
  I want to issue Nota de Crédito against existing invoices
  So that I can properly document returns, discounts, cancellations, corrections, and post-billing adjustments

  Background:
    Given the consorcio "Torre Norte" exists with CUIT "30-71023046-9"
    And the consorcio has condicion_iva "RI" (Responsable Inscripto)
    And the consorcio has punto_venta "00004" assigned
    And a receptor exists with CUIT "30-52234567-1" and condicion_iva "RI"

  # --- I7: NotaCredito must reference existing active invoice ---

  @happy-path @legal-requirement
  Scenario: Issue NotaCredito referencing an active Factura A
    Given an existing active Factura A with:
      | campo               | valor                |
      | numero_comprobante  | 1                    |
      | punto_venta         | 4                    |
      | tipo_comprobante    | 001                  |
      | importe_total       | 60500.00             |
      | status              | ACTIVA               |
    When I issue a NotaCredito with:
      | campo                              | valor            |
      | comprobante_asociado_tipo          | 001              |
      | comprobante_asociado_punto_venta   | 4                |
      | comprobante_asociado_numero        | 1                |
      | motivo                            | RETURN           |
      | cae                               | NC-75321098765432 |
      | cae_vencimiento                   | 2025-06-25       |
      | items                             | [{ "descripcion": "Devolución parcial", "cantidad": 1, "precio_unitario": 10000.00, "alicuota_iva": 21 }] |
    Then the NotaCredito is created successfully
    And comprobante_asociado_tipo equals "001"
    And comprobante_asociado_punto_venta equals 4
    And comprobante_asociado_numero equals 1

  @edge-case @legal-requirement
  Scenario: NotaCredito fails when referenced invoice does not exist
    When I attempt to issue a NotaCredito referencing a non-existent invoice:
      | comprobante_asociado_tipo         | 001  |
      | comprobante_asociado_punto_venta  | 4    |
      | comprobante_asociado_numero       | 9999 |
    Then the operation is rejected with error "REFERENCED_INVOICE_NOT_FOUND"
    And the error references legal basis "RG 4291 Art. 8"

  @edge-case @legal-requirement
  Scenario: NotaCredito fails when referenced invoice is ANULADA
    Given an existing Factura A in status "ANULADA" with numero_comprobante 2
    When I attempt to issue a NotaCredito referencing that invoice
    Then the operation is rejected with error "REFERENCED_INVOICE_ANULADA"
    And the error references legal basis "RG 4291 Art. 8"

  # --- I8: NotaCredito must be from same punto_venta ---

  @edge-case @legal-requirement
  Scenario: NotaCredito fails when punto_venta differs from referenced invoice
    Given an existing active Factura A with:
      | campo               | valor |
      | numero_comprobante  | 3     |
      | punto_venta         | 4     |
    When I attempt to issue a NotaCredito with:
      | comprobante_asociado_punto_venta  | 4    |
      | comprobante_asociado_numero       | 3    |
      And the NotaCredito's own punto_venta is 5
    Then the operation is rejected with error "PUNTO_VENTA_MUST_MATCH_REFERENCED_INVOICE"
    And the error references legal basis "RG 4291 Art. 8"

  @happy-path @legal-requirement
  Scenario: NotaCredito succeeds when punto_venta matches
    Given an existing active Factura A with punto_venta 4
    When I issue a NotaCredito from punto_venta 4 referencing that invoice
    Then the NotaCredito is created successfully

  # --- I9: NotaCredito cannot exceed remaining amount ---

  @edge-case @legal-requirement
  Scenario: NotaCredito total cannot exceed original invoice remaining amount
    Given an existing active Factura A with:
      | importe_total       | 60500.00  |
      | remaining_amount    | 60500.00  |
    When I attempt to issue a NotaCredito with importe_total 70000.00
    Then the operation is rejected with error "NOTA_CREDITO_EXCEEDS_REMAINING_AMOUNT"
    And the error details show remaining_amount = 60500.00 and attempted = 70000.00

  @edge-case @legal-requirement
  Scenario: Multiple NotaCreditos reduce remaining amount cumulatively
    Given an existing active Factura A with importe_total 60500.00
    And an existing NotaCredito against it with importe_total 10000.00
    When I attempt to issue another NotaCredito with importe_total 55500.00
    Then the operation is rejected with error "NOTA_CREDITO_EXCEEDS_REMAINING_AMOUNT"
    And the error details show remaining_amount = 50500.00

  @happy-path
  Scenario: Multiple NotaCreditos within remaining amount succeed
    Given an existing active Factura A with importe_total 60500.00
    When I issue a NotaCredito with importe_total 25000.00
    Then the NotaCredito is created successfully
    When I issue another NotaCredito with importe_total 35000.00
    Then the second NotaCredito is created successfully
    When I issue a third NotaCredito with importe_total 500.00
    Then the third NotaCredito is created successfully

  @edge-case
  Scenario: NotaCredito can cancel exactly the remaining amount
    Given an existing active Factura A with importe_total 60500.00 and remaining_amount 60500.00
    When I issue a NotaCredito with importe_total 60500.00
    Then the NotaCredito is created successfully
    And the original invoice remaining_amount becomes 0.00

  @edge-case
  Scenario: NotaCredito for zero amount is invalid
    When I attempt to issue a NotaCredito with importe_total 0.00
    Then the operation is rejected with error "IMPORTE_TOTAL_MUST_BE_POSITIVE"

  @edge-case
  Scenario: NotaCredito for negative amount is invalid
    When I attempt to issue a NotaCredito with importe_total -500.00
    Then the operation is rejected with error "IMPORTE_TOTAL_MUST_BE_POSITIVE"

  # --- AdjustmentReason classification for NotaCredito ---

  @happy-path
  Scenario Outline: NotaCredito with valid adjustment reasons
    Given an existing active Factura A with importe_total 60500.00
    When I issue a NotaCredito with motivo "<motivo>"
    Then the NotaCredito is created successfully
    And motivo equals "<motivo>"

    Examples:
      | motivo                    |
      | RETURN                    |
      | DISCOUNT                  |
      | CANCELLATION              |
      | ERROR                     |
      | POST_BILLING_DISCOUNT     |

  @edge-case
  Scenario Outline: NotaCredito rejects invalid adjustment reasons
    Given an existing active Factura A with importe_total 60500.00
    When I attempt to issue a NotaCredito with motivo "<motivo>"
    Then the operation is rejected with error "INVALID_ADJUSTMENT_REASON_FOR_NC"

    Examples:
      | motivo                  |
      | ADDITIONAL_CHARGE       |
      | PRICE_ADJUSTMENT        |
      | INTEREST                |
      | OTHER                   |
      | INVALID_REASON          |

  # --- NotaCredito inherits IVA treatment ---

  @legal-requirement
  Scenario: NotaCredito to Factura A must discriminate IVA
    Given an existing active Factura A (tipo 001) with IVA discriminated
    When I issue a NotaCredito with items having alicuota_iva 21
    Then the NotaCredito discriminates IVA
    And neto_gravado_21 reflects the line net amounts
    And iva_21 reflects the computed IVA

  @happy-path
  Scenario: NotaCredito to Factura B does not discriminate IVA
    Given an existing active Factura B (tipo 006) for consumidor final
    When I issue a NotaCredito against it
    Then the NotaCredito does not output per-rate IVA breakdown

  # --- NotaCredito lifecycle (ACTIVA → ANULADA) ---

  @legal-requirement
  Scenario: NotaCredito can be anulado like any invoice
    Given an existing NotaCredito in status "ACTIVA"
    When I anular the NotaCredito
    Then the status changes to "ANULADA"
    And the original invoice's remaining_amount is restored by the NC's importe_total

  @edge-case
  Scenario: Anulado NotaCredito restores remaining amount to original invoice
    Given an existing active Factura A with importe_total 60500.00 and remaining_amount 60500.00
    And an existing NotaCredito against it with importe_total 10000.00 (remaining_amount now 50500.00)
    When I anular the NotaCredito
    Then the Factura A remaining_amount returns to 60500.00

  @legal-requirement
  Scenario: NotaCredito anulación emits domain event
    Given an existing NotaCredito in status "ACTIVA"
    When I anular the NotaCredito
    Then a domain event InvoiceAnulado is emitted with the NotaCredito's id
