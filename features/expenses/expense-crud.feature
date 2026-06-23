Feature: Expense CRUD
  As a consorcio administrator
  I want to create, read, update and logically delete expenses
  So that I can manage the consorcio's financial obligations

  Background:
    Given a consorcio "CONS-001" exists with CUIT "30-12345678-9"
    And the consorcio has period "202601" with status OPEN
    And the consorcio has period "202512" with status CLOSED
    And the consorcio has period "202411" with status ARCHIVED
    And a category "Servicios Públicos" exists with id "CAT-001"
    And a concept "Luz" exists with id "CON-001" in group "SERVICIOS"
    And a provider "EDENOR S.A." exists with id "PROV-001" and CUIT "30-54678219-2"
    Given I am authenticated as user "admin" with role ADMIN

  # ──────────────────────────────────────────────
  # Happy path: Create expense
  # ──────────────────────────────────────────────

  @happy-path
  Scenario: Create ordinary expense with full data
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field         | value               |
      | period_code   | 202601              |
      | category_id   | CAT-001             |
      | concept_id    | CON-001             |
      | item          | Factura de luz enero |
      | term          | 1                   |
      | total_terms   | 1                   |
      | provider_id   | PROV-001            |
      | cost          | 15300.50            |
      | expense_type  | ORDINARIA           |
    Then the response status is 201
    And the response body contains an "id" field
    And the expense has:
      | field           | value      |
      | expense_type    | ORDINARIA  |
      | approval_status | APPROVED   |
      | cost            | 15300.50   |
      | version         | 0          |
      | tombstone       | false      |

  @happy-path
  Scenario: Create extraordinary expense with full data
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field         | value               |
      | period_code   | 202601              |
      | category_id   | CAT-001             |
      | concept_id    | CON-001             |
      | item          | Reparación ascensor  |
      | term          | 1                   |
      | total_terms   | 1                   |
      | provider_id   | PROV-001            |
      | cost          | 250000.00           |
      | expense_type  | EXTRAORDINARIA      |
    Then the response status is 201
    And the expense has:
      | field           | value          |
      | expense_type    | EXTRAORDINARIA |
      | approval_status | PENDING        |
      | version         | 0              |

  @happy-path
  Scenario: Create expense with linked invoice
    Given an invoice "INV-001" exists in consorcio "CONS-001" from provider "PROV-001"
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field         | value               |
      | period_code   | 202601              |
      | category_id   | CAT-001             |
      | concept_id    | CON-001             |
      | item          | Limpieza mensual     |
      | term          | 1                   |
      | total_terms   | 1                   |
      | provider_id   | PROV-001            |
      | invoice_id    | INV-001             |
      | cost          | 45000.00            |
      | expense_type  | ORDINARIA           |
    Then the response status is 201
    And the expense has invoice_id "INV-001"

  @happy-path
  Scenario: List expenses filtered by period
    Given 3 expenses exist in period "202601"
    And 2 expenses exist in period "202512"
    When I GET /api/v1/consorcios/CONS-001/expenses with query period_code=202601
    Then the response status is 200
    And the response contains exactly 3 expenses

  @happy-path
  Scenario: List expenses filtered by expense_type
    Given 4 ordinary expenses exist
    And 1 extraordinary expense exists
    When I GET /api/v1/consorcios/CONS-001/expenses with query expense_type=EXTRAORDINARIA
    Then the response status is 200
    And the response contains exactly 1 expense

  @happy-path
  Scenario: Update expense in OPEN period (append-only new version)
    Given an expense "EXP-001" exists with version 0 for period "202601" with status OPEN
    When I PUT /api/v1/consorcios/CONS-001/expenses/EXP-001 with:
      | field  | value            |
      | cost   | 32000.00         |
      | item   | Updated cleaning |
    Then the response status is 200
    And the expense now has:
      | field    | value          |
      | version  | 1              |
      | cost     | 32000.00       |
      | item     | Updated cleaning |

  @happy-path
  Scenario: Tombstone expense in OPEN period (logical deletion)
    Given an expense "EXP-002" exists for period "202601" with status OPEN
    When I DELETE /api/v1/consorcios/CONS-001/expenses/EXP-002
    Then the response status is 200
    And the expense now has:
      | field     | value |
      | tombstone | true  |
    And the expense still exists in the database

  @happy-path
  Scenario: Get expense detail with version history
    Given an expense "EXP-003" exists with 3 versions (0, 1, 2)
    When I GET /api/v1/consorcios/CONS-001/expenses/EXP-003
    Then the response status is 200
    And the response contains a "versions" array with 3 entries
    And each version has a "hash" field
    And each version has a "version" field

  # ──────────────────────────────────────────────
  # I2: Immutability for CLOSED/ARCHIVED periods
  # ──────────────────────────────────────────────

  @edge-case @legal-requirement
  Scenario: Cannot update expense in CLOSED period
    Given an expense "EXP-CLS-001" exists for period "202512" with status CLOSED
    When I PUT /api/v1/consorcios/CONS-001/expenses/EXP-CLS-001 with:
      | field | value     |
      | cost  | 99999.00  |
    Then the response status is 409
    And the error message is "Cannot modify expense in CLOSED or ARCHIVED period"

  @edge-case @legal-requirement
  Scenario: Cannot delete expense in CLOSED period
    Given an expense "EXP-CLS-002" exists for period "202512" with status CLOSED
    When I DELETE /api/v1/consorcios/CONS-001/expenses/EXP-CLS-002
    Then the response status is 409
    And the error message is "Cannot modify expense in CLOSED or ARCHIVED period"

  @edge-case @legal-requirement
  Scenario: Cannot update expense in ARCHIVED period
    Given an expense "EXP-ARC-001" exists for period "202411" with status ARCHIVED
    When I PUT /api/v1/consorcios/CONS-001/expenses/EXP-ARC-001 with:
      | field | value     |
      | cost  | 1.00      |
    Then the response status is 409
    And the error message is "Cannot modify expense in CLOSED or ARCHIVED period"

  @edge-case @legal-requirement
  Scenario: Cannot delete expense in ARCHIVED period
    Given an expense "EXP-ARC-002" exists for period "202411" with status ARCHIVED
    When I DELETE /api/v1/consorcios/CONS-001/expenses/EXP-ARC-002
    Then the response status is 409
    And the error message is "Cannot modify expense in CLOSED or ARCHIVED period"

  # ──────────────────────────────────────────────
  # I5: cost MUST be > 0.00
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Cannot create expense with zero cost
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value      |
      | period_code  | 202601     |
      | category_id  | CAT-001    |
      | concept_id   | CON-001    |
      | item         | Free item  |
      | cost         | 0.00       |
      | expense_type | ORDINARIA  |
    Then the response status is 422
    And the error message is "cost must be greater than 0.00"

  @edge-case
  Scenario: Cannot create expense with negative cost
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value      |
      | period_code  | 202601     |
      | category_id  | CAT-001    |
      | concept_id   | CON-001    |
      | item         | Credit item |
      | cost         | -100.00    |
      | expense_type | ORDINARIA  |
    Then the response status is 422
    And the error message is "cost must be greater than 0.00"

  @edge-case @performance
  Scenario: Create expense with very large cost (boundary)
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value            |
      | period_code  | 202601           |
      | category_id  | CAT-001          |
      | concept_id   | CON-001          |
      | item         | Major renovation |
      | cost         | 999999999.99     |
      | expense_type | EXTRAORDINARIA   |
    Then the response status is 201
    And the expense has cost "999999999.99"

  @edge-case
  Scenario: Create expense with fractional cent cost (rejected)
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value      |
      | period_code  | 202601     |
      | category_id  | CAT-001    |
      | concept_id   | CON-001    |
      | item         | Weird cost |
      | cost         | 100.001    |
      | expense_type | ORDINARIA  |
    Then the response status is 422
    And the error message contains "cost" and "decimal"

  # ──────────────────────────────────────────────
  # I12: Cannot create expense for non-existent period
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Cannot create expense for non-existent period
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value      |
      | period_code  | 209999     |
      | category_id  | CAT-001    |
      | concept_id   | CON-001    |
      | item         | Future item |
      | cost         | 100.00     |
      | expense_type | ORDINARIA  |
    Then the response status is 422
    And the error message is "Period 209999 does not exist"

  @edge-case
  Scenario: Cannot create expense for period belonging to different consorcio
    Given a consorcio "CONS-002" exists with period "202601"
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value      |
      | period_code  | 202601     |
      | category_id  | CAT-001    |
      | concept_id   | CON-001    |
      | item         | Valid item |
      | cost         | 100.00     |
      | expense_type | ORDINARIA  |
    Then the response status is 422
    And the error message is "Period 202601 does not belong to consorcio CONS-001"

  # ──────────────────────────────────────────────
  # Tombstone edge cases
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Tombstoned expense is excluded from listings by default
    Given an expense "EXP-004" exists with tombstone true
    When I GET /api/v1/consorcios/CONS-001/expenses
    Then the response status is 200
    And the response does not contain expense "EXP-004"

  @edge-case
  Scenario: Tombstoned expense is included when explicitly requested
    Given an expense "EXP-005" exists with tombstone true
    When I GET /api/v1/consorcios/CONS-001/expenses with query include_deleted=true
    Then the response status is 200
    And the response contains expense "EXP-005" with tombstone true

  @edge-case
  Scenario: Cannot tombstone an already tombstoned expense
    Given an expense "EXP-006" exists with tombstone true
    When I DELETE /api/v1/consorcios/CONS-001/expenses/EXP-006
    Then the response status is 409
    And the error message is "Expense is already deleted"

  # ──────────────────────────────────────────────
  # Update edge cases
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Cannot update a tombstoned expense
    Given an expense "EXP-007" exists with tombstone true
    When I PUT /api/v1/consorcios/CONS-001/expenses/EXP-007 with:
      | field | value    |
      | cost  | 500.00   |
    Then the response status is 409
    And the error message is "Cannot update a deleted expense"
