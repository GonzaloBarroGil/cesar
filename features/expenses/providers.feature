Feature: Providers
  As a consorcio administrator
  I want to manage provider records with CUIT validation
  So that expenses are correctly attributed to suppliers for ARCA compliance

  Background:
    Given a consorcio "CONS-001" exists with CUIT "30-12345678-9"
    Given I am authenticated as user "admin" with role ADMIN

  # ──────────────────────────────────────────────
  # Provider creation
  # ──────────────────────────────────────────────

  @happy-path
  Scenario: Create provider with valid CUIT and full data
    When I POST /api/v1/providers with:
      | field          | value                   |
      | cuit           | 30-54678219-2           |
      | name           | EDENOR S.A.             |
      | iva_condition  | RESPONSABLE_INSCRIPTO   |
      | type           | COMPANY                 |
      | contact_email  | facturas@edenor.com.ar  |
      | contact_phone  | 011-4346-5000           |
    Then the response status is 201
    And the provider has:
      | field         | value                 |
      | cuit          | 30-54678219-2         |
      | name          | EDENOR S.A.           |
      | iva_condition | RESPONSABLE_INSCRIPTO |
      | type          | COMPANY               |

  @happy-path
  Scenario: Create individual provider
    When I POST /api/v1/providers with:
      | field          | value                  |
      | cuit           | 20-12345678-3          |
      | name           | Juan Pérez             |
      | iva_condition  | MONOTRIBUTISTA            |
      | type           | INDIVIDUAL             |
      | contact_phone  | 11-5555-0123           |
    Then the response status is 201
    And the provider has:
      | field | value        |
      | type  | INDIVIDUAL   |

  @happy-path
  Scenario: Create provider with minimal required data
    When I POST /api/v1/providers with:
      | field          | value                   |
      | cuit           | 30-99987654-1           |
      | name           | Servicios S.A.          |
      | iva_condition  | RESPONSABLE_INSCRIPTO   |
      | type           | COMPANY                 |
    Then the response status is 201

  @happy-path
  Scenario: List all providers
    Given 3 providers exist
    When I GET /api/v1/providers
    Then the response status is 200
    And the response contains 3 providers

  # ──────────────────────────────────────────────
  # CUIT validation
  # ──────────────────────────────────────────────

  @edge-case @legal-requirement
  Scenario: CUIT with invalid checksum digit is rejected
    When I POST /api/v1/providers with:
      | field          | value                   |
      | cuit           | 30-54678219-9           |
      | name           | Invalid CUIT S.A.       |
      | iva_condition  | RESPONSABLE_INSCRIPTO   |
      | type           | COMPANY                 |
    Then the response status is 422
    And the error message is "CUIT 30-54678219-9 has invalid checksum digit"

  @edge-case @legal-requirement
  Scenario Outline: CUIT with wrong format is rejected
    When I POST /api/v1/providers with:
      | field          | value                   |
      | cuit           | <cuit>                  |
      | name           | Bad Format S.A.         |
      | iva_condition  | RESPONSABLE_INSCRIPTO   |
      | type           | COMPANY                 |
    Then the response status is 422
    And the error message contains "CUIT must be in format XX-XXXXXXXX-X"

    Examples:
      | cuit             |
      | 30-54678219      |
      | 30546782192      |
      | 30-54678219-2A   |
      | 3-54678219-2     |
      | 30_54678219_2    |
      | ABC-DEFGHIJ-K    |
      |                  |

  @edge-case
  Scenario: Duplicate CUIT is rejected
    Given a provider exists with CUIT "30-54678219-2"
    When I POST /api/v1/providers with:
      | field          | value                   |
      | cuit           | 30-54678219-2           |
      | name           | Duplicate Provider      |
      | iva_condition  | RESPONSABLE_INSCRIPTO   |
      | type           | COMPANY                 |
    Then the response status is 409
    And the error message is "Provider with CUIT 30-54678219-2 already exists"

  # ──────────────────────────────────────────────
  # Required field validation
  # ──────────────────────────────────────────────

  @edge-case
  Scenario Outline: Required field missing is rejected
    When I POST /api/v1/providers with:
      | field          | value                   |
      | cuit           | <cuit>                  |
      | name           | <name>                  |
      | iva_condition  | <iva>                   |
      | type           | <type>                  |
    Then the response status is 422
    And the error message contains "<missing_field> is required"

    Examples:
      | cuit            | name         | iva                    | type    | missing_field  |
      |                 | Test S.A.    | RESPONSABLE_INSCRIPTO  | COMPANY | cuit           |
      | 30-12345678-1   |              | RESPONSABLE_INSCRIPTO  | COMPANY | name           |
      | 30-12345678-1   | Test S.A.    |                        | COMPANY | iva_condition  |
      | 30-12345678-1   | Test S.A.    | RESPONSABLE_INSCRIPTO  |         | type           |

  @edge-case
  Scenario: Empty name string is rejected
    When I POST /api/v1/providers with:
      | field          | value                   |
      | cuit           | 30-12345678-1           |
      | name           | ""                      |
      | iva_condition  | RESPONSABLE_INSCRIPTO   |
      | type           | COMPANY                 |
    Then the response status is 422
    And the error message contains "name cannot be empty"

  # ──────────────────────────────────────────────
  # IVA condition validation
  # ──────────────────────────────────────────────

  @edge-case @legal-requirement
  Scenario: Invalid IVA condition is rejected
    When I POST /api/v1/providers with:
      | field          | value                   |
      | cuit           | 30-12345678-1           |
      | name           | Invalid IVA S.A.        |
      | iva_condition  | INVALID_CONDITION       |
      | type           | COMPANY                 |
    Then the response status is 422
    And the error message contains "iva_condition" and valid values:
      | valid_iva_conditions       |
      | RESPONSABLE_INSCRIPTO      |
      | MONOTRIBUTISTA                |
      | EXENTO                     |
      | CONSUMIDOR_FINAL           |
      | NO_RESPONSABLE             |

  @happy-path
  Scenario Outline: Each valid IVA condition is accepted
    When I POST /api/v1/providers with:
      | field          | value                |
      | cuit           | <cuit>               |
      | name           | <name>               |
      | iva_condition  | <iva_condition>      |
      | type           | COMPANY              |
    Then the response status is 201

    Examples:
      | cuit           | name                 | iva_condition          |
      | 30-10000001-5  | RI S.A.              | RESPONSABLE_INSCRIPTO  |
      | 20-10000002-3  | Monotributista Uno   | MONOTRIBUTISTA            |
      | 30-10000003-1  | Exenta S.A.          | EXENTO                 |
      | 20-10000004-0  | Consumidor Final     | CONSUMIDOR_FINAL       |
      | 30-10000005-8  | No Responsable S.A.  | NO_RESPONSABLE         |

  # ──────────────────────────────────────────────
  # Provider type validation
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Invalid provider type is rejected
    When I POST /api/v1/providers with:
      | field          | value                   |
      | cuit           | 30-12345678-1           |
      | name           | Bad Type S.A.           |
      | iva_condition  | RESPONSABLE_INSCRIPTO   |
      | type           | UNKNOWN                 |
    Then the response status is 422
    And the error message contains "type" and "INDIVIDUAL" and "COMPANY"

  # ──────────────────────────────────────────────
  # Contact validation
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Invalid email format is rejected
    When I POST /api/v1/providers with:
      | field          | value                   |
      | cuit           | 30-12345678-1           |
      | name           | Bad Email S.A.          |
      | iva_condition  | RESPONSABLE_INSCRIPTO   |
      | type           | COMPANY                 |
      | contact_email  | not-an-email            |
    Then the response status is 422
    And the error message contains "contact_email is invalid"

  @edge-case
  Scenario: Invalid phone format is rejected
    When I POST /api/v1/providers with:
      | field          | value                   |
      | cuit           | 30-12345678-1           |
      | name           | Bad Phone S.A.          |
      | iva_condition  | RESPONSABLE_INSCRIPTO   |
      | type           | COMPANY                 |
      | contact_phone  | abc                     |
    Then the response status is 422
    And the error message contains "contact_phone is invalid"

  # ──────────────────────────────────────────────
  # Timestamp tracking
  # ──────────────────────────────────────────────

  @happy-path
  Scenario: Provider has created_at and updated_at timestamps
    When I POST /api/v1/providers with:
      | field          | value                   |
      | cuit           | 30-11111111-9           |
      | name           | Timestamp S.A.          |
      | iva_condition  | RESPONSABLE_INSCRIPTO   |
      | type           | COMPANY                 |
    Then the response status is 201
    And the provider has a "created_at" timestamp
    And the provider has an "updated_at" timestamp
    And created_at equals updated_at

  @happy-path
  Scenario: Updating provider updates the updated_at timestamp
    Given a provider "PROV-001" exists with created_at "2026-01-01T10:00:00Z"
    When I update provider "PROV-001" changing contact_phone to "011-9999-8888"
    Then the provider's updated_at is after its created_at

  # ──────────────────────────────────────────────
  # Provider used in expenses — cascading rules
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Cannot delete provider referenced by an expense
    Given a provider "PROV-001" exists
    And an expense references provider "PROV-001"
    When I attempt to delete provider "PROV-001"
    Then the response status is 409
    And the error message is "Cannot delete provider referenced by existing expenses"

  @edge-case
  Scenario: Provider with no expenses can be tombstoned
    Given a provider "PROV-002" exists with no expenses referencing it
    When I DELETE /api/v1/providers/PROV-002
    Then the response status is 200
    And the provider is logically deleted (tombstoned)
