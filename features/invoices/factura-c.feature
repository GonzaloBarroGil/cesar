Feature: Factura C (Código 011)
  As a consorcio administrator
  I want to emit Factura C to consumidor final or exempt recipients
  So that I comply with tax rules for non-registered operations

  Background:
    Given the consorcio "Torre Norte" exists with CUIT "30-71023046-9"
    And the consorcio has condicion_iva "EXENTO"
    And the consorcio has punto_venta "00004" assigned
    And the consorcio has periodo_fiscal "2025-06" in state "ABIERTO"

  @happy-path
  Scenario: Create Factura C for consumidor final
    When I create a Factura C with:
      | campo                   | valor                             |
      | punto_venta             | 4                                 |
      | receptor_cuit           |                                   |
      | receptor_condicion_iva  | CF                                |
      | fecha_emision           | 2025-06-15                        |
      | cae                     | 75321098765432116                  |
      | cae_vencimiento         | 2025-06-25                        |
      | items                   | [{ "descripcion": "Cuota expensas", "cantidad": 1, "precio_unitario": 35000.00, "alicuota_iva": EXENTO }] |
    Then the Factura C is created successfully
    And tipo_comprobante is "011"
    And receptor_condicion_iva equals "CF"

  @happy-path
  Scenario: Create Factura C for exempt receptor
    Given a receptor exists with CUIT "20-11222333-4" and condicion_iva "EXENTO"
    When I create a Factura C with:
      | campo                   | valor                             |
      | punto_venta             | 4                                 |
      | receptor_cuit           | 20-11222333-4                     |
      | receptor_condicion_iva  | EXENTO                            |
      | fecha_emision           | 2025-06-15                        |
      | cae                     | 75321098765432117                  |
      | cae_vencimiento         | 2025-06-25                        |
      | items                   | [{ "descripcion": "Servicio administrativo", "cantidad": 1, "precio_unitario": 12000.00, "alicuota_iva": EXENTO }] |
    Then the Factura C is created successfully
    And receptor_condicion_iva equals "EXENTO"

  # --- I2: receptor_cuit conditional for Factura C ---

  @edge-case @legal-requirement
  Scenario: Factura C requires receptor CUIT for amounts >= $5000
    When I attempt to create a Factura C with:
      | campo                   | valor                             |
      | punto_venta             | 4                                 |
      | receptor_cuit           |                                   |
      | receptor_condicion_iva  | CF                                |
      | fecha_emision           | 2025-06-15                        |
      | cae                     | 75321098765432118                  |
      | cae_vencimiento         | 2025-06-25                        |
      | items                   | [{ "descripcion": "Servicio", "cantidad": 1, "precio_unitario": 5000.00, "alicuota_iva": EXENTO }] |
    Then the creation is rejected with error "FACTURA_C_REQUIRES_RECEPTOR_CUIT"
    And the error references legal basis "RG 1415 AX II"

  @edge-case
  Scenario: Factura C allows missing receptor CUIT below $5000
    When I create a Factura C with:
      | campo                   | valor                             |
      | punto_venta             | 4                                 |
      | receptor_cuit           |                                   |
      | receptor_condicion_iva  | CF                                |
      | fecha_emision           | 2025-06-15                        |
      | cae                     | 75321098765432119                  |
      | cae_vencimiento         | 2025-06-25                        |
      | items                   | [{ "descripcion": "Cargo menor", "cantidad": 1, "precio_unitario": 4999.99, "alicuota_iva": EXENTO }] |
    Then the Factura C is created successfully

  # --- No IVA discrimination ---

  @legal-requirement
  Scenario: Factura C has no IVA discrimination
    When I create a Factura C with items:
      | descripcion    | cantidad | precio_unitario | alicuota_iva |
      | Servicio X     | 1        | 10000.00        | EXENTO        |
    Then the Factura C is created successfully
    And neto_gravado_21 is zero
    And iva_21 is zero
    And neto_gravado_105 is zero
    And iva_105 is zero
    And neto_gravado_27 is zero
    And iva_27 is zero
    And iva_contenido is zero
    And importe_total equals 10000.00
