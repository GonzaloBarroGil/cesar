Feature: Expense Type Classification (CCC Art. 2048)
  As a consorcio administrator
  I want expenses to be correctly classified as ORDINARIA or EXTRAORDINARIA
  So that the system enforces proper approval and billing rules

  Background:
    Given a consorcio "CONS-001" exists with CUIT "30-12345678-9"
    And the consorcio has period "202601" with status OPEN
    And a category "Servicios Públicos" exists with id "CAT-001"
    And a concept "Luz" exists with id "CON-001" in group "SERVICIOS"
    And a provider "EDENOR S.A." exists with id "PROV-001" and CUIT "30-54678219-2"
    Given I am authenticated as user "admin" with role ADMIN

  # ──────────────────────────────────────────────
  # I1: expense_type MUST be ORDINARIA or EXTRAORDINARIA
  # ──────────────────────────────────────────────

  @legal-requirement
  Scenario: expense_type ORDINARIA is valid
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value          |
      | period_code  | 202601         |
      | category_id  | CAT-001        |
      | concept_id   | CON-001        |
      | item         | Servicio luz   |
      | cost         | 5000.00        |
      | expense_type | ORDINARIA      |
    Then the response status is 201

  @legal-requirement
  Scenario: expense_type EXTRAORDINARIA is valid
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value             |
      | period_code  | 202601            |
      | category_id  | CAT-001           |
      | concept_id   | CON-001           |
      | item         | Pintura exterior  |
      | cost         | 350000.00         |
      | expense_type | EXTRAORDINARIA    |
    Then the response status is 201

  @edge-case @legal-requirement
  Scenario: Invalid expense_type value is rejected
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value      |
      | period_code  | 202601     |
      | category_id  | CAT-001    |
      | concept_id   | CON-001    |
      | item         | Bad type   |
      | cost         | 100.00     |
      | expense_type | INVALID    |
    Then the response status is 422
    And the error message contains "expense_type" and "ORDINARIA" and "EXTRAORDINARIA"

  @edge-case @legal-requirement
  Scenario: Missing expense_type is rejected
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value      |
      | period_code  | 202601     |
      | category_id  | CAT-001    |
      | concept_id   | CON-001    |
      | item         | No type    |
      | cost         | 100.00     |
    Then the response status is 422
    And the error message contains "expense_type is required"

  @edge-case @legal-requirement
  Scenario: expense_type with wrong casing is rejected
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value       |
      | period_code  | 202601      |
      | category_id  | CAT-001     |
      | concept_id   | CON-001     |
      | item         | Mixed case  |
      | cost         | 100.00      |
      | expense_type | ordinaria   |
    Then the response status is 422
    And the error message contains "expense_type" and "ORDINARIA" and "EXTRAORDINARIA"

  # ──────────────────────────────────────────────
  # I3: Extraordinary expenses default to PENDING_APPROVAL
  # ──────────────────────────────────────────────

  @legal-requirement
  Scenario: Ordinary expense is auto-APPROVED on creation
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value              |
      | period_code  | 202601             |
      | category_id  | CAT-001            |
      | concept_id   | CON-001            |
      | item         | Sueldo encargado   |
      | cost         | 180000.00          |
      | expense_type | ORDINARIA          |
    Then the response status is 201
    And the expense has approval_status "APPROVED"

  @legal-requirement
  Scenario: Extraordinary expense is PENDING_APPROVAL on creation
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value               |
      | period_code  | 202601              |
      | category_id  | CAT-001             |
      | concept_id   | CON-001             |
      | item         | Cambio cañerías     |
      | cost         | 450000.00           |
      | expense_type | EXTRAORDINARIA      |
    Then the response status is 201
    And the expense has approval_status "PENDING"

  @legal-requirement
  Scenario: Extraordinary expense explicitly set to APPROVED on creation is respected
    Given the user has permission to approve extraordinary expenses
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field           | value               |
      | period_code     | 202601              |
      | category_id     | CAT-001             |
      | concept_id      | CON-001             |
      | item            | Cambio cañerías     |
      | cost            | 450000.00           |
      | expense_type    | EXTRAORDINARIA      |
      | approval_status | APPROVED            |
    Then the response status is 201
    And the expense has approval_status "APPROVED"

  # ──────────────────────────────────────────────
  # I4: Only APPROVED extraordinary expenses included in liquidación
  # ──────────────────────────────────────────────

  @legal-requirement
  Scenario: APPROVED extraordinary expense is included in liquidación calculation
    Given an extraordinary expense "EXP-EXT-APP" exists with:
      | field           | value          |
      | period_code     | 202601         |
      | cost            | 200000.00      |
      | approval_status | APPROVED       |
    And an ordinary expense "EXP-ORD-001" exists with cost "50000.00"
    When the liquidación for period "202601" is generated
    Then the total prorrateo includes 250000.00

  @legal-requirement
  Scenario: PENDING extraordinary expense is excluded from liquidación
    Given an extraordinary expense "EXP-EXT-PENDING" exists with:
      | field           | value          |
      | period_code     | 202601         |
      | cost            | 200000.00      |
      | approval_status | PENDING        |
    And an ordinary expense "EXP-ORD-001" exists with cost "50000.00"
    When the liquidación for period "202601" is generated
    Then the total prorrateo includes only 50000.00
    And the extraordinary expense "EXP-EXT-PENDING" is NOT included

  @legal-requirement
  Scenario: REJECTED extraordinary expense is excluded from liquidación
    Given an extraordinary expense "EXP-EXT-REJ" exists with:
      | field           | value          |
      | period_code     | 202601         |
      | cost            | 200000.00      |
      | approval_status | REJECTED       |
    And an ordinary expense "EXP-ORD-001" exists with cost "50000.00"
    When the liquidación for period "202601" is generated
    Then the total prorrateo includes only 50000.00
    And the extraordinary expense "EXP-EXT-REJ" is NOT included

  # ──────────────────────────────────────────────
  # I4: Approved expense becomes included retroactively
  # ──────────────────────────────────────────────

  @legal-requirement
  Scenario: PENDING expense approved after liquidación triggers recalculation
    Given a liquidación "LIQ-001" exists for period "202601" that excluded "EXP-EXT-PENDING"
    When the expense "EXP-EXT-PENDING" is approved
    Then the liquidación "LIQ-001" is flagged as needing recalculation
    And the domain event "ExpenseApproved" is emitted with expense_id "EXP-EXT-PENDING"
