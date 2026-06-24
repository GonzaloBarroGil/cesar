Feature: Factura A (Código 001)
  As a consorcio administrator
  I want to emit Factura A to registered recipients (RI → RI)
  So that IVA is properly discriminated for tax purposes

  Background:
    Given the consorcio "Torre Norte" exists with CUIT "30-71023046-9"
    And the consorcio has condicion_iva "RI" (Responsable Inscripto)
    And the consorcio has punto_venta "00004" assigned
    And the consorcio has periodo_fiscal "2025-06" in state "ABIERTO"

  # --- I1: Factura A requires receptor CUIT + RI ---

  @happy-path @legal-requirement
  Scenario: Create Factura A with valid RI recipient
    Given a receptor exists with CUIT "30-52234567-1" and condicion_iva "RI"
    When I create a Factura A with:
      | campo                    | valor                             |
      | punto_venta              | 4                                 |
      | receptor_cuit            | 30-52234567-1                     |
      | receptor_razon_social    | Comercial del Plata S.A.          |
      | receptor_domicilio       | Av. Corrientes 1500, CABA         |
      | receptor_condicion_iva   | RI                                |
      | fecha_emision            | 2025-06-15                        |
      | cae                      | 75321098765432109                  |
      | cae_vencimiento          | 2025-06-25                        |
      | items                    | [{ "descripcion": "Cuota expensas junio 2025", "cantidad": 1, "precio_unitario": 50000.00, "alicuota_iva": 21 }] |
      | otros_impuestos          | []                                |
    Then the Factura A is created successfully
    And tipo_comprobante is "001"
    And receptor_cuit equals "30-52234567-1"
    And receptor_condicion_iva equals "RI"
    And neto_gravado_21 equals 50000.00
    And iva_21 equals 10500.00
    And importe_total equals 60500.00

  @edge-case @legal-requirement
  Scenario: Factura A fails without receptor CUIT
    When I attempt to create a Factura A with:
      | campo                   | valor                             |
      | punto_venta             | 4                                 |
      | receptor_cuit           |                                   |
      | receptor_condicion_iva  | RI                                |
      | fecha_emision           | 2025-06-15                        |
      | cae                     | 75321098765432109                  |
      | cae_vencimiento         | 2025-06-25                        |
      | items                   | [{ "descripcion": "Servicio de mantenimiento", "cantidad": 1, "precio_unitario": 8000.00, "alicuota_iva": 21 }] |
    Then the creation is rejected with error "FACTURA_A_REQUIRES_RECEPTOR_CUIT"
    And the error references legal basis "RG 4290 Art. 3"

  @edge-case @legal-requirement
  Scenario: Factura A fails when receptor is not RI
    Given a receptor exists with CUIT "20-11222333-4" and condicion_iva "MONOTRIBUTISTA"
    When I attempt to create a Factura A with:
      | campo                   | valor                             |
      | punto_venta             | 4                                 |
      | receptor_cuit           | 20-11222333-4                     |
      | receptor_condicion_iva  | MONOTRIBUTISTA                       |
      | fecha_emision           | 2025-06-15                        |
      | cae                     | 75321098765432109                  |
      | cae_vencimiento         | 2025-06-25                        |
      | items                   | [{ "descripcion": "Cuota expensas", "cantidad": 1, "precio_unitario": 5000.00, "alicuota_iva": 21 }] |
    Then the creation is rejected with error "FACTURA_A_REQUIRES_RECEPTOR_RI"
    And the error references legal basis "RG 4290 Art. 3"

  # --- CUIT validation ---

  @edge-case
  Scenario: Factura A fails with invalid CUIT checksum
    When I attempt to create a Factura A with receptor_cuit "30-52234567-9"
    Then the creation is rejected with error "INVALID_CUIT_CHECKSUM"

  @edge-case
  Scenario: Factura A fails with non-numeric CUIT
    When I attempt to create a Factura A with receptor_cuit "30-ABCDEFGH-I"
    Then the creation is rejected with error "INVALID_CUIT_FORMAT"

  # --- IVA discrimination mandatory on Factura A ---

  @legal-requirement
  Scenario Outline: Factura A must discriminate IVA for each item
    Given a receptor exists with CUIT "30-52234567-1" and condicion_iva "RI"
    When I create a Factura A with items having alicuota_iva "<alicuota>"
    And precio_unitario is 10000.00
    Then the computed neto_gravado equals "<neto>"
    And the computed iva equals "<iva>"
    And iva_contenido equals "<iva>"

    Examples:
      | alicuota | neto     | iva      |
      | 21       | 10000.00 | 2100.00  |
      | 10.5     | 10000.00 | 1050.00  |
      | 27       | 10000.00 | 2700.00  |
      | 0        | 10000.00 | 0.00     |
      | EXENTO    | 10000.00 | 0.00     |

  # --- I14: Adicionales RG 4004/2017 for locación inmuebles ---

  @happy-path @legal-requirement
  Scenario: Factura A includes adicionales_rg for locación inmuebles
    Given a receptor exists with CUIT "30-52234567-1" and condicion_iva "RI"
    When I create a Factura A for locación inmuebles with adicionales_rg:
      | code  | valor                                 |
      | 17    | 2025-06-01                            |
      | 18.1  | UF 3, Piso 2, Depto A, Torre Norte    |
      | 18.2  | Av. Libertador 3500, CABA, CP 1425    |
    Then the Factura A is created successfully
    And adicionales_rg contains key "17" with value "2025-06-01"
    And adicionales_rg contains key "18.1" with value "UF 3, Piso 2, Depto A, Torre Norte"
    And adicionales_rg contains key "18.2" with value "Av. Libertador 3500, CABA, CP 1425"

  @legal-requirement
  Scenario: Factura A for locación inmuebles fails without mandatory adicionales codes
    Given a receptor exists with CUIT "30-52234567-1" and condicion_iva "RI"
    When I attempt to create a Factura A for locación inmuebles with adicionales_rg missing code "17"
    Then the creation is rejected with error "ADICIONALES_RG_MISSING_FIELD_17"
    And the error references legal basis "RG 4004/2017"

  # --- Factura A con Leyenda (051) ---

  @legal-requirement
  Scenario: Create Factura A con leyenda for fiscal inconsistencies
    Given a receptor exists with CUIT "30-52234567-1" and condicion_iva "RI"
    And the receptor has pending fiscal inconsistencies with ARCA
    When I create a Factura A con leyenda (tipo 051) with leyenda "OPERACIÓN SUJETA A RETENCIÓN"
    Then tipo_comprobante is "051"
    And leyenda equals "OPERACIÓN SUJETA A RETENCIÓN"
    And IVA is fully discriminated

  # --- Leyenda PAGO EN CBU INFORMADA ---

  @happy-path
  Scenario: Factura A includes leyenda for CBU payment instruction
    Given a receptor exists with CUIT "30-52234567-1" and condicion_iva "RI"
    When I create a Factura A with leyenda "PAGO EN CBU INFORMADA"
    Then the Factura A is created successfully
    And leyenda equals "PAGO EN CBU INFORMADA"
