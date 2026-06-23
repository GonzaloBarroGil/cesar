Feature: Propietario Management
  As an administrator of a consorcio
  I want to register and manage propietarios (owners and tenants)
  So that tax IDs, IVA conditions, and contact data are correct for billing under ARCA rules

  Background:
    Given a consorcio "Consorcio Las Palmas" with CUIT "30-71111111-7" and status ACTIVE
    And the consorcio has UFs configured summing to 100.00%

  # ─── TaxId: CUIT Validation ──────────────────────────────────────────

  @happy-path
  Scenario: Register propietario with valid CUIT
    When a new propietario is registered with:
      | tax_id_type | CUIT              |
      | tax_id      | 20-12345678-3     |
      | name        | Juan Pérez        |
      | email       | juan@example.com  |
      | iva         | RESPONSABLE_INSCRIPTO |
    Then the propietario is registered successfully
    And the tax_id is stored as CUIT "20-12345678-3"

  @edge-case
  Scenario Outline: CUIT mod-11 checksum validation for propietario
    When a propietario is registered with TaxId CUIT "<cuit>"
    Then the result is "<outcome>"

    Examples:
      | cuit            | outcome |
      | 20-12345678-3   | valid   |
      | 27-00000000-8   | valid   |
      | 20-12345678-9   | invalid |
      | 20-12345678     | invalid |
      | 20-ABCDEFGH-I   | invalid |

  # ─── TaxId: CUIL Validation ──────────────────────────────────────────

  @happy-path
  Scenario: Register propietario with valid CUIL
    When a new propietario is registered with:
      | tax_id_type | CUIL              |
      | tax_id      | 20-12345678-3     |
      | name        | María García      |
      | email       | maria@example.com |
      | iva         | MONOTRIBUTISTA    |
    Then the propietario is registered successfully
    And the tax_id is stored as CUIL "20-12345678-3"

  @edge-case
  Scenario: CUIL with invalid prefix (not 20/23/24/27)
    When a propietario is registered with TaxId CUIL "99-12345678-0"
    Then the registration fails
    And the error message contains "invalid CUIL prefix"

  # ─── TaxId: DNI Validation ───────────────────────────────────────────

  @happy-path
  Scenario: Register propietario with valid DNI
    When a new propietario is registered with:
      | tax_id_type | DNI               |
      | tax_id      | 12345678          |
      | name        | Pedro López       |
      | email       | pedro@example.com |
      | iva         | CONSUMIDOR_FINAL  |
    Then the propietario is registered successfully
    And the tax_id is stored as DNI "12345678"

  @edge-case
  Scenario Outline: DNI format validation
    When a propietario is registered with TaxId DNI "<dni>"
    Then the result is "<outcome>"

    Examples:
      | dni        | outcome |
      | 12345678   | valid   |
      | 00000001   | valid   |
      | 99999999   | valid   |
      | 1234567    | invalid |
      | 123456789  | invalid |
      | ABCDEFGH   | invalid |
      |            | invalid |

  # ─── TaxId Uniqueness ────────────────────────────────────────────────

  @edge-case
  Scenario: Duplicate TaxId rejected
    Given a propietario with TaxId CUIT "20-12345678-3" already exists
    When another propietario is registered with the same TaxId CUIT "20-12345678-3"
    Then the registration fails
    And the error message contains "tax_id already registered"
    And the error code is "DUPLICATE_TAX_ID"

  @happy-path
  Scenario: Same DNI in different consorcios is allowed
    Given consorcio "Consorcio Los Pinos" has propietario with DNI "12345678"
    When a propietario with DNI "12345678" is registered in "Consorcio Las Palmas"
    Then the propietario is registered successfully

  # ─── Name Validation ─────────────────────────────────────────────────

  @happy-path
  Scenario: Valid propietario name
    When a propietario is registered with name "Juan Carlos Pérez"
    Then the propietario is registered

  @edge-case
  Scenario: Empty name rejected
    When a propietario is registered with name ""
    Then the registration fails
    And the error message contains "name cannot be empty"

  @edge-case
  Scenario: Whitespace-only name rejected
    When a propietario is registered with name "    "
    Then the registration fails

  # ─── Email Validation ────────────────────────────────────────────────

  @happy-path
  Scenario: Valid email accepted
    When a propietario is registered with email "juan.perez@example.com"
    Then the propietario is registered successfully

  @edge-case
  Scenario Outline: Email format validation
    When a propietario is registered with email "<email>"
    Then the result is "<outcome>"

    Examples:
      | email                | outcome  |
      | user@domain.com      | accepted |
      | user.name@domain.ar  | accepted |
      | user+tag@domain.org  | accepted |
      | user@sub.domain.net  | accepted |
      | notanemail           | rejected |
      | @domain.com          | rejected |
      | user@                | rejected |
      | user@.com            | rejected |
      |                      | rejected |

  @edge-case
  Scenario: Empty email when required
    When a propietario is registered with email ""
    Then the registration fails
    And the error message contains "email cannot be empty"

  # ─── IVA Condition and Invoice Type Determination (I8) ───────────────

  @happy-path @legal-requirement
  Scenario: Responsable Inscripto triggers Factura A (I8)
    Given a propietario is registered with iva_condition RESPONSABLE_INSCRIPTO
    When an invoice is issued to this propietario
    Then the invoice type is "Factura A"
    And the invoice includes IVA discriminado

  @happy-path @legal-requirement
  Scenario: Exento triggers Factura B (I8)
    Given a propietario is registered with iva_condition EXENTO
    When an invoice is issued to this propietario
    Then the invoice type is "Factura B"
    And the invoice does not include IVA discriminado
    And the invoice displays "IVA EXENTO - Art. 7 RG 4290"

  @happy-path @legal-requirement
  Scenario: Monotributista triggers Factura C (I8)
    Given a propietario is registered with iva_condition MONOTRIBUTISTA
    When an invoice is issued to this propietario
    Then the invoice type is "Factura C"
    And the invoice does not include IVA discriminado

  @happy-path @legal-requirement
  Scenario: Consumidor Final triggers Factura C (I8)
    Given a propietario is registered with iva_condition CONSUMIDOR_FINAL
    When an invoice is issued to this propietario
    Then the invoice type is "Factura C"
    And the invoice does not include IVA discriminado

  @edge-case @legal-requirement
  Scenario Outline: IVA condition to invoice type mapping (I8) per RG 4290 Art. 3
    Given a propietario with iva_condition "<iva>"
    When the invoice type for this propietario is determined
    Then the invoice type is "<invoice_type>"

    Examples:
      | iva                   | invoice_type |
      | RESPONSABLE_INSCRIPTO | Factura A    |
      | EXENTO                | Factura B    |
      | MONOTRIBUTISTA        | Factura C    |
      | CONSUMIDOR_FINAL      | Factura C    |

  @edge-case @legal-requirement
  Scenario: Change IVA condition mid-period affects next invoice only
    Given a propietario with iva_condition CONSUMIDOR_FINAL
    And a Factura C was already issued in current period
    When the propietario iva_condition is changed to RESPONSABLE_INSCRIPTO
    Then the next invoice issued is Factura A
    And previously issued Factura C remains unchanged

  # ─── Phone Validation ────────────────────────────────────────────────

  @happy-path
  Scenario: Valid phone number accepted
    When a propietario is registered with phone "+54 11 5555-1234"
    Then the propietario is registered successfully

  @happy-path
  Scenario: Phone is optional
    When a propietario is registered without a phone number
    Then the propietario is registered successfully
    And phone is None

  # ─── Full Propietario Registration ───────────────────────────────────

  @happy-path
  Scenario: Register propietario with all fields
    When a new propietario is registered with:
      | tax_id_type | CUIT                          |
      | tax_id      | 27-12345678-9                 |
      | name        | Juan Carlos Pérez González     |
      | email       | juan.perez@empresa.com.ar     |
      | phone       | +54 11 5555-1234              |
      | iva         | RESPONSABLE_INSCRIPTO         |
    Then the propietario is registered successfully
    And the propietario has a UUID id
    And the created_at timestamp is set

  # ─── Propietario Update ──────────────────────────────────────────────

  @happy-path
  Scenario: Update propietario email
    Given a propietario "Juan Pérez" with email "juan@old.com"
    When the email is updated to "juan@new.com"
    Then the propietario email is "juan@new.com"

  @happy-path
  Scenario: Update propietario IVA condition
    Given a propietario with iva_condition CONSUMIDOR_FINAL
    When the iva_condition is updated to RESPONSABLE_INSCRIPTO
    Then the propietario iva_condition is RESPONSABLE_INSCRIPTO

  @edge-case
  Scenario: Cannot change TaxId after registration
    Given a propietario with TaxId CUIT "20-12345678-3"
    When attempting to update TaxId to CUIT "27-00000000-8"
    Then the update fails
    And the error message contains "TaxId cannot be modified after registration"

  # ─── Signature Hash ──────────────────────────────────────────────────

  @happy-path
  Scenario: Store digital signature hash for Libro de Firmas
    Given a propietario "Juan Pérez"
    When a SHA-256 signature hash "e3b0c44298fc1c14..." is provided
    Then the propietario signature_hash is stored

  # ─── Propietario Listing ─────────────────────────────────────────────

  @happy-path
  Scenario: List propietarios of a consorcio
    Given the consorcio has 3 propietarios registered
    When listing all propietarios for the consorcio
    Then the response contains 3 propietarios

  @happy-path
  Scenario: Filter propietarios by IVA condition
    Given propietarios with different IVA conditions exist
    When listing propietarios filtered by RESPONSABLE_INSCRIPTO
    Then only propietarios with that IVA condition are returned
