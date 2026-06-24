Feature: Factura B (Código 006)
  As a consorcio administrator
  I want to emit Factura B to consumidor final, monotributistas, and exentos
  So that I comply with ARCA billing rules for non-RI recipients

  Background:
    Given the consorcio "Torre Norte" exists with CUIT "30-71023046-9"
    And the consorcio has condicion_iva "RI" (Responsable Inscripto)
    And the consorcio has punto_venta "00004" assigned
    And the consorcio has periodo_fiscal "2025-06" in state "ABIERTO"

  # --- Happy path: consumidor final ---

  @happy-path
  Scenario: Create Factura B for consumidor final without receptor CUIT
    When I create a Factura B with:
      | campo                   | valor                             |
      | punto_venta             | 4                                 |
      | receptor_cuit           |                                   |
      | receptor_razon_social   | Consumidor Final                  |
      | receptor_domicilio      |                                   |
      | receptor_condicion_iva  | CF                                |
      | fecha_emision           | 2025-06-15                        |
      | cae                     | 75321098765432110                  |
      | cae_vencimiento         | 2025-06-25                        |
      | items                   | [{ "descripcion": "Cuota expensas junio 2025", "cantidad": 1, "precio_unitario": 35000.00, "alicuota_iva": 21 }] |
    Then the Factura B is created successfully
    And tipo_comprobante is "006"
    And receptor_cuit is empty
    And receptor_condicion_iva equals "CF"
    And importe_total equals 42350.00

  @happy-path
  Scenario: Create Factura B for monotributista receptor
    Given a receptor exists with CUIT "20-11222333-4" and condicion_iva "MONOTRIBUTISTA"
    When I create a Factura B with:
      | campo                   | valor                             |
      | punto_venta             | 4                                 |
      | receptor_cuit           | 20-11222333-4                     |
      | receptor_condicion_iva  | MONOTRIBUTISTA                       |
      | fecha_emision           | 2025-06-15                        |
      | cae                     | 75321098765432111                  |
      | cae_vencimiento         | 2025-06-25                        |
      | items                   | [{ "descripcion": "Honorarios administración", "cantidad": 1, "precio_unitario": 12000.00, "alicuota_iva": 21 }] |
    Then the Factura B is created successfully
    And receptor_cuit equals "20-11222333-4"

  # --- I2: receptor_cuit conditional: required if >= $5,000 ---

  @edge-case @legal-requirement
  Scenario: Factura B requires receptor CUIT for amounts >= $5000
    When I attempt to create a Factura B with:
      | campo                   | valor                             |
      | punto_venta             | 4                                 |
      | receptor_cuit           |                                   |
      | receptor_condicion_iva  | CF                                |
      | fecha_emision           | 2025-06-15                        |
      | cae                     | 75321098765432112                  |
      | cae_vencimiento         | 2025-06-25                        |
      | items                   | [{ "descripcion": "Servicio mayorista", "cantidad": 1, "precio_unitario": 5000.00, "alicuota_iva": 21 }] |
    Then the creation is rejected with error "FACTURA_B_REQUIRES_RECEPTOR_CUIT"
    And the error details mention "importe_total >= 5000.00"
    And the error references legal basis "RG 1415 AX II"

  @edge-case @legal-requirement
  Scenario: Factura B allows missing receptor CUIT for amounts below $5000
    When I create a Factura B with:
      | campo                   | valor                             |
      | punto_venta             | 4                                 |
      | receptor_cuit           |                                   |
      | receptor_condicion_iva  | CF                                |
      | fecha_emision           | 2025-06-15                        |
      | cae                     | 75321098765432113                  |
      | cae_vencimiento         | 2025-06-25                        |
      | items                   | [{ "descripcion": "Servicio menor", "cantidad": 1, "precio_unitario": 4999.99, "alicuota_iva": 21 }] |
    Then the Factura B is created successfully
    And receptor_cuit is empty

  @edge-case @legal-requirement
  Scenario: Factura B with multi-item total >= $5000 requires CUIT
    When I attempt to create a Factura B with:
      | campo                   | valor                             |
      | punto_venta             | 4                                 |
      | receptor_cuit           |                                   |
      | receptor_condicion_iva  | CF                                |
      | fecha_emision           | 2025-06-15                        |
      | cae                     | 75321098765432114                  |
      | cae_vencimiento         | 2025-06-25                        |
      | items                   | [{ "descripcion": "Item 1", "cantidad": 5, "precio_unitario": 800.00, "alicuota_iva": 21 }, { "descripcion": "Item 2", "cantidad": 2, "precio_unitario": 600.00, "alicuota_iva": 21 }] |
    Then the creation is rejected with error "FACTURA_B_REQUIRES_RECEPTOR_CUIT"
    And the error details mention "importe_total >= 5000.00"

  # --- I2: receptor_cuit conditional: wholesale ---

  @edge-case @legal-requirement
  Scenario: Factura B requires receptor CUIT for wholesale irrespective of amount
    Given the consorcio operates as a wholesale provider
    When I attempt to create a Factura B with:
      | campo                   | valor                             |
      | punto_venta             | 4                                 |
      | receptor_cuit           |                                   |
      | receptor_condicion_iva  | CF                                |
      | fecha_emision           | 2025-06-15                        |
      | cae                     | 75321098765432115                  |
      | cae_vencimiento         | 2025-06-25                        |
      | items                   | [{ "descripcion": "Venta mayorista", "cantidad": 10, "precio_unitario": 200.00, "alicuota_iva": 21 }] |
    Then the creation is rejected with error "FACTURA_B_MAYORISTA_REQUIRES_RECEPTOR_CUIT"
    And the error references legal basis "RG 1415 AX II"

  # --- Factura B does not discriminate IVA ---

  @legal-requirement
  Scenario: Factura B shows IVA as single line item (no per-rate breakdown)
    Given a receptor exists with CUIT "20-11222333-4" and condicion_iva "MONOTRIBUTISTA"
    When I create a Factura B with items:
      | descripcion           | cantidad | precio_unitario | alicuota_iva |
      | Servicio A            | 1        | 1000.00         | 21           |
      | Servicio B            | 1        | 500.00          | 10.5         |
    Then the Factura B is created successfully
    And neto_gravado_21 is zero
    And iva_21 is zero
    And neto_gravado_105 is zero
    And iva_105 is zero
    And importe_total equals 1660.00

  # --- Receptor condition borders ---

  @edge-case
  Scenario Outline: Factura B receptor CUIT requirement boundary
    When I attempt to create a Factura B with importe_total "<importe>" and receptor_cuit "<cuit>"
    Then the result is "<outcome>"

    Examples:
      | importe    | cuit               | outcome     |
      | 4999.99    |                    | ACCEPTED    |
      | 5000.00    |                    | REJECTED    |
      | 5000.01    |                    | REJECTED    |
      | 5000.00    | 20-11222333-4      | ACCEPTED    |
      | 100000.00  | 20-11222333-4      | ACCEPTED    |
      | 1.00       |                    | ACCEPTED    |
