Feature: Expense Foreign Key References
  As a consorcio administrator
  I want expense creation to validate all foreign key references
  So that data integrity is maintained across the system

  Background:
    Given a consorcio "CONS-001" exists with CUIT "30-12345678-9"
    And the consorcio has period "202601" with status OPEN
    And a category "Servicios Públicos" exists with id "CAT-001"
    And a concept "Luz" exists with id "CON-001" in group "SERVICIOS"
    And a provider "EDENOR S.A." exists with id "PROV-001" and CUIT "30-54678219-2"
    And an invoice "INV-001" exists in consorcio "CONS-001" from provider "PROV-001"
    Given I am authenticated as user "admin" with role ADMIN

  # ──────────────────────────────────────────────
  # I8: invoice_id must reference existing invoice in same consorcio
  # ──────────────────────────────────────────────

  @happy-path
  Scenario: Create expense with valid invoice_id
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value           |
      | period_code  | 202601          |
      | category_id  | CAT-001         |
      | concept_id   | CON-001         |
      | item         | Factura luz     |
      | term         | 1               |
      | total_terms  | 1               |
      | provider_id  | PROV-001        |
      | invoice_id   | INV-001         |
      | cost         | 15000.00        |
      | expense_type | ORDINARIA       |
    Then the response status is 201

  @edge-case
  Scenario: invoice_id must reference existing invoice
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value           |
      | period_code  | 202601          |
      | category_id  | CAT-001         |
      | concept_id   | CON-001         |
      | item         | Bad invoice     |
      | term         | 1               |
      | total_terms  | 1               |
      | provider_id  | PROV-001        |
      | invoice_id   | NONEXISTENT     |
      | cost         | 15000.00        |
      | expense_type | ORDINARIA       |
    Then the response status is 422
    And the error message is "Invoice NONEXISTENT not found"

  @edge-case
  Scenario: invoice_id must reference invoice in same consorcio
    Given an invoice "INV-002" exists in consorcio "CONS-002"
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value           |
      | period_code  | 202601          |
      | category_id  | CAT-001         |
      | concept_id   | CON-001         |
      | item         | Wrong consorcio |
      | term         | 1               |
      | total_terms  | 1               |
      | provider_id  | PROV-001        |
      | invoice_id   | INV-002         |
      | cost         | 15000.00        |
      | expense_type | ORDINARIA       |
    Then the response status is 422
    And the error message is "Invoice INV-002 does not belong to consorcio CONS-001"

  @edge-case
  Scenario: expense without invoice_id is valid
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value           |
      | period_code  | 202601          |
      | category_id  | CAT-001         |
      | concept_id   | CON-001         |
      | item         | No invoice yet  |
      | term         | 1               |
      | total_terms  | 1               |
      | provider_id  | PROV-001        |
      | cost         | 5000.00         |
      | expense_type | ORDINARIA       |
    Then the response status is 201

  # ──────────────────────────────────────────────
  # I9: provider_id must reference existing provider
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: provider_id must reference existing provider
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value           |
      | period_code  | 202601          |
      | category_id  | CAT-001         |
      | concept_id   | CON-001         |
      | item         | No provider     |
      | term         | 1               |
      | total_terms  | 1               |
      | provider_id  | NONEXISTENT     |
      | cost         | 10000.00        |
      | expense_type | ORDINARIA       |
    Then the response status is 422
    And the error message is "Provider NONEXISTENT not found"

  @edge-case
  Scenario: provider_id is required
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value           |
      | period_code  | 202601          |
      | category_id  | CAT-001         |
      | concept_id   | CON-001         |
      | item         | Missing provider|
      | term         | 1               |
      | total_terms  | 1               |
      | cost         | 10000.00        |
      | expense_type | ORDINARIA       |
    Then the response status is 422
    And the error message contains "provider_id is required"

  # ──────────────────────────────────────────────
  # I10: category_id must reference existing category
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: category_id must reference existing category
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value           |
      | period_code  | 202601          |
      | category_id  | NONEXISTENT     |
      | concept_id   | CON-001         |
      | item         | Bad category    |
      | term         | 1               |
      | total_terms  | 1               |
      | provider_id  | PROV-001        |
      | cost         | 10000.00        |
      | expense_type | ORDINARIA       |
    Then the response status is 422
    And the error message is "Category NONEXISTENT not found"

  @edge-case
  Scenario: category_id is required
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value           |
      | period_code  | 202601          |
      | concept_id   | CON-001         |
      | item         | Missing category|
      | term         | 1               |
      | total_terms  | 1               |
      | provider_id  | PROV-001        |
      | cost         | 10000.00        |
      | expense_type | ORDINARIA       |
    Then the response status is 422
    And the error message contains "category_id is required"

  # ──────────────────────────────────────────────
  # I11: concept_id must reference existing concept
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: concept_id must reference existing concept
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value           |
      | period_code  | 202601          |
      | category_id  | CAT-001         |
      | concept_id   | NONEXISTENT     |
      | item         | Bad concept     |
      | term         | 1               |
      | total_terms  | 1               |
      | provider_id  | PROV-001        |
      | cost         | 10000.00        |
      | expense_type | ORDINARIA       |
    Then the response status is 422
    And the error message is "Concept NONEXISTENT not found"

  @edge-case
  Scenario: concept_id is required
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value           |
      | period_code  | 202601          |
      | category_id  | CAT-001         |
      | item         | Missing concept |
      | term         | 1               |
      | total_terms  | 1               |
      | provider_id  | PROV-001        |
      | cost         | 10000.00        |
      | expense_type | ORDINARIA       |
    Then the response status is 422
    And the error message contains "concept_id is required"

  # ──────────────────────────────────────────────
  # Cross-consorcio isolation
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Cannot reference category from different consorcio scope
    Given a category "CAT-002" exists but is scoped to consorcio "CONS-002"
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value          |
      | period_code  | 202601         |
      | category_id  | CAT-002        |
      | concept_id   | CON-001        |
      | item         | Wrong category |
      | term         | 1              |
      | total_terms  | 1              |
      | provider_id  | PROV-001       |
      | cost         | 10000.00       |
      | expense_type | ORDINARIA      |
    Then the response status is 422
    And the error message contains "Category CAT-002 does not exist in consorcio CONS-001"
