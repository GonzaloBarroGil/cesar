Feature: Consorcio Management
  As an administrator of horizontal properties
  I want to register and manage consorcios
  So that each consorcio is properly configured as a persona jurídica under CCC Art. 2044

  Background:
    Given a valid CUIT "30-71111111-7" that passes mod-11 checksum

  # ─── CUIT Validation (I2) ────────────────────────────────────────────

  @happy-path @legal-requirement
  Scenario: Register consorcio with valid CUIT
    When a new consorcio is created with:
      | cuit               | 30-71111111-7                         |
      | razon_social       | Consorcio Edificio Las Palmas          |
      | domicilio          | Av. Santa Fe 2840, CABA                |
      | admin_matricula    | MAT-001-12345                          |
      | fiscal_year_start  | 1                                      |
      | late_interest_rate | 48.00                                  |
      | round_off_limit    | 0.50                                   |
    Then the consorcio is created successfully
    And the status is ACTIVE
    And the cuit is stored as "30-71111111-7"

  @edge-case @legal-requirement
  Scenario: CUIT mod-11 checksum failure on invalid check digit
    When a new consorcio is created with:
      | cuit               | 30-71111111-8                         |
      | razon_social       | Consorcio Edificio Las Palmas          |
      | domicilio          | Av. Santa Fe 2840, CABA                |
      | fiscal_year_start  | 1                                      |
    Then the creation fails
    And the error message contains "CUIT checksum validation failed"
    And the error code is "INVALID_CUIT"

  @edge-case @legal-requirement
  Scenario Outline: CUIT mod-11 validation with edge cases
    Given a CUIT value "<cuit>"
    When CUIT validation is attempted
    Then the result is "<validity>"
    And if invalid, the error is "<error>"

    Examples:
      | cuit            | validity | error                           |
      | 30-71111111-7   | valid    | (none)                          |
      | 00-00000000-0   | valid    | (none)                          |
      | 33-69321111-9   | valid    | (none)                          |
      | 30-71111111-8   | invalid  | checksum mismatch               |
      | 30-71111111-0   | invalid  | checksum mismatch               |
      | 12-34567890-0   | invalid  | checksum mismatch               |
      | 30-7111111      | invalid  | must be exactly 11 digits       |
      | 30-71111111-A   | invalid  | non-numeric characters          |
      | ABC-DEFGHIJ-K   | invalid  | non-numeric characters          |
      |                 | invalid  | empty value                     |

  # ─── RazonSocial Validation ──────────────────────────────────────────

  @happy-path
  Scenario: RazonSocial with valid length
    When a new consorcio is created with razon_social "Consorcio Edificio Los Pinos"
    Then the consorcio is created successfully

  @edge-case
  Scenario: RazonSocial at maximum length (200 characters)
    When a new consorcio is created with razon_social containing exactly 200 characters
    Then the consorcio is created successfully

  @edge-case
  Scenario: RazonSocial exceeds maximum length (201 characters)
    When a new consorcio is created with razon_social containing 201 characters
    Then the creation fails
    And the error message contains "RazonSocial cannot exceed 200 characters"
    And the error code is "FIELD_TOO_LONG"

  @edge-case
  Scenario: RazonSocial is empty
    When a new consorcio is created with razon_social ""
    Then the creation fails
    And the error message contains "RazonSocial cannot be empty"
    And the error code is "FIELD_REQUIRED"

  @edge-case
  Scenario: RazonSocial is whitespace only
    When a new consorcio is created with razon_social "   "
    Then the creation fails
    And the error message contains "RazonSocial cannot be empty"

  # ─── Domicilio Validation ────────────────────────────────────────────

  @happy-path
  Scenario: Domicilio with valid value
    When a new consorcio is created with domicilio "Av. Santa Fe 2840, 1° Piso, CABA"
    Then the consorcio is created successfully

  @edge-case
  Scenario: Domicilio at maximum length (300 characters)
    When a new consorcio is created with domicilio containing exactly 300 characters
    Then the consorcio is created successfully

  @edge-case
  Scenario: Domicilio exceeds maximum length (301 characters)
    When a new consorcio is created with domicilio containing 301 characters
    Then the creation fails
    And the error message contains "Domicilio cannot exceed 300 characters"
    And the error code is "FIELD_TOO_LONG"

  @edge-case
  Scenario: Domicilio is empty
    When a new consorcio is created with domicilio ""
    Then the creation fails
    And the error message contains "Domicilio cannot be empty"
    And the error code is "FIELD_REQUIRED"

  # ─── Matrícula Validation (CABA Ley 941) ─────────────────────────────

  @happy-path @legal-requirement
  Scenario: Admin matrícula in valid CABA format
    Given the consorcio has fiscal address in CABA
    When a new consorcio is created with admin_matricula "MAT-001-12345"
    Then the consorcio is created successfully

  @edge-case @legal-requirement
  Scenario Outline: Admin matrícula format validation
    Given the consorcio has fiscal address in CABA
    When a new consorcio is created with admin_matricula "<matricula>"
    Then the result is "<outcome>"

    Examples:
      | matricula          | outcome          |
      | MAT-001-12345      | accepted         |
      | MAT-999-00001      | accepted         |
      | MAT-100-99999      | accepted         |
      | MAT-00-12345       | rejected         |
      | MAT-001-1234       | rejected         |
      | MAT-001-123456     | rejected         |
      | mat-001-12345      | rejected         |
      |                    | accepted (optional field) |
      | INVALID-FORMAT     | rejected         |

  # ─── Fiscal Year Start Validation ────────────────────────────────────

  @happy-path
  Scenario: Fiscal year start with valid month
    When a new consorcio is created with fiscal_year_start 1
    Then the consorcio is created successfully
    And the fiscal_year_start is 1

  @edge-case
  Scenario Outline: Fiscal year start boundary validation
    When a new consorcio is created with fiscal_year_start "<month>"
    Then the result is "<outcome>"

    Examples:
      | month | outcome  |
      | 1     | accepted |
      | 6     | accepted |
      | 12    | accepted |
      | 0     | rejected |
      | 13    | rejected |
      | -1    | rejected |

  # ─── Late Interest Rate Validation ───────────────────────────────────

  @happy-path
  Scenario: Late interest rate with valid percentage
    When a new consorcio is created with late_interest_rate 48.00
    Then the consorcio is created successfully
    And the late_interest_rate is 48.00

  @edge-case
  Scenario Outline: Late interest rate boundary validation
    When a new consorcio is created with late_interest_rate "<rate>"
    Then the result is "<outcome>"

    Examples:
      | rate   | outcome  |
      | 0.00   | accepted |
      | 48.00  | accepted |
      | 100.00 | accepted |
      | 100.01 | rejected |
      | -0.01  | rejected |
      | 150.00 | rejected |

  # ─── Round-off Limit Validation ──────────────────────────────────────

  @happy-path
  Scenario: Round-off limit with valid value
    When a new consorcio is created with round_off_limit 0.50
    Then the consorcio is created successfully
    And the round_off_limit is 0.50

  @edge-case
  Scenario: Round-off limit with zero
    When a new consorcio is created with round_off_limit 0.00
    Then the consorcio is created successfully

  @edge-case
  Scenario: Round-off limit with negative value
    When a new consorcio is created with round_off_limit -0.01
    Then the creation fails
    And the error message contains "round_off_limit must be non-negative"

  # ─── Consorcio Status Transitions ────────────────────────────────────

  @happy-path
  Scenario: Activate an inactive consorcio
    Given an existing consorcio with status INACTIVE
    When the consorcio status is updated to ACTIVE
    Then the consorcio status is ACTIVE

  @happy-path
  Scenario: Deactivate an active consorcio
    Given an existing consorcio with status ACTIVE
    When the consorcio status is updated to INACTIVE
    Then the consorcio status is INACTIVE

  @edge-case
  Scenario: Setting status to same value is idempotent
    Given an existing consorcio with status ACTIVE
    When the consorcio status is updated to ACTIVE
    Then the consorcio status remains ACTIVE
    And no state change event is emitted

  @edge-case
  Scenario: Deactivated consorcio rejects new period creation
    Given an existing consorcio with status INACTIVE
    When attempting to open a new period for the consorcio
    Then the operation fails
    And the error message contains "consorcio is not active"
    And the error code is "CONSORCIO_INACTIVE"

  # ─── Consorcio Deletion Constraint (I7) ──────────────────────────────

  @happy-path
  Scenario: Delete consorcio with no periods
    Given a consorcio with no periods
    When the consorcio is deleted
    Then the consorcio is removed successfully

  @edge-case @legal-requirement
  Scenario: Cannot delete consorcio with periods that have liquidaciones (I7)
    Given a consorcio with an OPEN period "202601"
    And that period has issued liquidaciones
    When attempting to delete the consorcio
    Then the deletion fails
    And the error message contains "cannot delete consorcio with liquidaciones"
    And the error code is "CONSORCIO_HAS_LIQUIDACIONES"

  @edge-case @legal-requirement
  Scenario: Cannot delete consorcio with archived periods that had liquidaciones (I7)
    Given a consorcio with an ARCHIVED period "202512"
    And that period had liquidaciones before archiving
    When attempting to delete the consorcio
    Then the deletion fails
    And the error code is "CONSORCIO_HAS_LIQUIDACIONES"

  @edge-case
  Scenario: Can delete consorcio with empty periods (no liquidaciones)
    Given a consorcio with a CLOSED period "202601" that has no liquidaciones
    When the consorcio is deleted
    Then the consorcio is removed successfully

  # ─── Idempotency on Consorcio Creation ───────────────────────────────

  @happy-path
  Scenario: Idempotent consorcio creation
    Given the idempotency key "consorcio-create-001" has not been used
    When a new consorcio is created with idempotency key "consorcio-create-001"
    Then the consorcio is created successfully
    When the same consorcio creation is attempted again with idempotency key "consorcio-create-001"
    Then the response is identical to the first creation
    And no duplicate consorcio is created

  # ─── Audit Trail ─────────────────────────────────────────────────────

  @legal-requirement
  Scenario: Consorcio creation emits domain event
    Given a new consorcio is created successfully
    Then a ConsorcioCreated domain event is emitted
    And the event contains the consorcio id, cuit, razon_social
    And the event has a timestamp

  @legal-requirement
  Scenario: Consorcio status change emits domain event
    Given an existing consorcio with status ACTIVE
    When the consorcio status is updated to INACTIVE
    Then a ConsorcioStatusChanged domain event is emitted
    And the event contains the previous status ACTIVE and new status INACTIVE

  # ─── Full Registration (CCC-compliant) ───────────────────────────────

  @happy-path @legal-requirement
  Scenario: Register consorcio with full CCC Art. 2044 compliant data
    When a new consorcio is created with all fields:
      | field              | value                                 |
      | cuit               | 30-71111111-7                         |
      | razon_social       | Consorcio Edificio Las Palmas          |
      | domicilio          | Av. Santa Fe 2840, 1° Piso, CABA      |
      | admin_matricula    | MAT-001-12345                          |
      | fiscal_year_start  | 1                                      |
      | late_interest_rate | 48.00                                  |
      | round_off_limit    | 0.50                                   |
    Then the consorcio is created successfully
    And the consorcio id is a valid UUID
    And the consorcio status is ACTIVE
    And the created_at timestamp is set
    And the updated_at timestamp is set
