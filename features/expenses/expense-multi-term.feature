Feature: Multi-Term Expenses
  As a consorcio administrator
  I want expenses to support payment in multiple installments across consecutive periods
  So that large extraordinary expenses are properly distributed over time

  Background:
    Given a consorcio "CONS-001" exists with CUIT "30-12345678-9"
    And the consorcio has periods: "202601", "202602", "202603", "202604", "202605", "202606" all with status OPEN
    And a category "Mantenimiento" exists with id "CAT-002"
    And a concept "Obras" exists with id "CON-003" in group "MANTENIMIENTO"
    And a provider "Construcciones SRL" exists with id "PROV-002" and CUIT "30-54321987-1"
    Given I am authenticated as user "admin" with role ADMIN

  # ──────────────────────────────────────────────
  # I6: term MUST be ≥ 1 and ≤ total_terms
  # ──────────────────────────────────────────────

  @happy-path
  Scenario: Single-term expense (total_terms = 1, term = 1)
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value           |
      | period_code  | 202601          |
      | category_id  | CAT-002         |
      | concept_id   | CON-003         |
      | item         | Arreglo menor   |
      | term         | 1               |
      | total_terms  | 1               |
      | provider_id  | PROV-002        |
      | cost         | 50000.00        |
      | expense_type | ORDINARIA       |
    Then the response status is 201
    And the expense has:
      | field       | value |
      | term        | 1     |
      | total_terms | 1     |

  @happy-path
  Scenario: First installment of multi-term expense (term = 1, total_terms = 3)
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value             |
      | period_code  | 202601            |
      | category_id  | CAT-002           |
      | concept_id   | CON-003           |
      | item         | Pintura edificio  |
      | term         | 1                 |
      | total_terms  | 3                 |
      | provider_id  | PROV-002          |
      | cost         | 900000.00         |
      | expense_type | EXTRAORDINARIA    |
    Then the response status is 201

  @happy-path
  Scenario: Second installment of multi-term expense (term = 2, total_terms = 3)
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value             |
      | period_code  | 202602            |
      | category_id  | CAT-002           |
      | concept_id   | CON-003           |
      | item         | Pintura edificio  |
      | term         | 2                 |
      | total_terms  | 3                 |
      | provider_id  | PROV-002          |
      | cost         | 300000.00         |
      | expense_type | EXTRAORDINARIA    |
    Then the response status is 201

  @happy-path
  Scenario: Final installment of multi-term expense (term = total_terms)
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value             |
      | period_code  | 202603            |
      | category_id  | CAT-002           |
      | concept_id   | CON-003           |
      | item         | Pintura edificio  |
      | term         | 3                 |
      | total_terms  | 3                 |
      | provider_id  | PROV-002          |
      | cost         | 300000.00         |
      | expense_type | EXTRAORDINARIA    |
    Then the response status is 201

  # ──────────────────────────────────────────────
  # I6 edge cases: term out of range
  # ──────────────────────────────────────────────

  @edge-case
  Scenario Outline: Term validation rejects invalid range
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value          |
      | period_code  | 202601         |
      | category_id  | CAT-002        |
      | concept_id   | CON-003        |
      | item         | Invalid term   |
      | term         | <term>         |
      | total_terms  | <total_terms>  |
      | provider_id  | PROV-002       |
      | cost         | 10000.00       |
      | expense_type | ORDINARIA      |
    Then the response status is 422
    And the error message is "term must be between 1 and <total_terms>"

    Examples:
      | term | total_terms |
      | 0    | 1           |
      | 2    | 1           |
      | 0    | 3           |
      | 4    | 3           |
      | -1   | 5           |
      | 100  | 10          |

  @edge-case
  Scenario Outline: Cannot create expense with total_terms of zero
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value          |
      | period_code  | 202601         |
      | category_id  | CAT-002        |
      | concept_id   | CON-003        |
      | item         | Zero terms     |
      | term         | <term>         |
      | total_terms  | 0              |
      | provider_id  | PROV-002       |
      | cost         | 10000.00       |
      | expense_type | ORDINARIA      |
    Then the response status is 422
    And the error message is "total_terms must be at least 1"

    Examples:
      | term |
      | 0    |
      | 1    |

  # ──────────────────────────────────────────────
  # I7: Multi-term expense split across consecutive periods
  # ──────────────────────────────────────────────

  @legal-requirement
  Scenario: Multi-term expense total cost equals sum of individual term costs
    Given a multi-term expense with total_terms "4" and total cost "400000.00"
    And the 4 individual term expenses are:
      | period_code | term | cost      |
      | 202601      | 1    | 100000.00 |
      | 202602      | 2    | 100000.00 |
      | 202603      | 3    | 100000.00 |
      | 202604      | 4    | 100000.00 |
    When I list all terms for the multi-term expense
    Then the sum of all term costs is 400000.00

  @legal-requirement
  Scenario: Multi-term expense terms must be in consecutive periods
    Given a multi-term expense exists with total_terms "3" starting at period "202601"
    And term 1 exists in period "202601"
    And term 2 exists in period "202602"
    When I attempt to create term 3 in period "202605" (non-consecutive)
    Then the response status is 422
    And the error message is "Multi-term expenses must be in consecutive periods. Expected period 202603 but got 202605."

  @legal-requirement
  Scenario: Multi-term expense periods cannot have gaps
    Given a multi-term expense exists with total_terms "5" starting at period "202601"
    And term 1 exists in period "202601"
    And term 2 exists in period "202602"
    And term 4 exists in period "202604"
    When I attempt to create term 5 in period "202605"
    Then the response status is 422
    And the error message is "Term 3 is missing. Multi-term expenses must not have gaps."

  @legal-requirement
  Scenario: All terms of multi-term expense share the same consorcio
    Given a multi-term expense exists with total_terms "2"
    And the expense group belongs to consorcio "CONS-001"
    When I attempt to create term 2 for consorcio "CONS-002"
    Then the response status is 422
    And the error message contains "same consorcio"

  @edge-case
  Scenario: Maximum total_terms boundary (many installments)
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value             |
      | period_code  | 202601            |
      | category_id  | CAT-002           |
      | concept_id   | CON-003           |
      | item         | Obra mayor 60 meses|
      | term         | 1                 |
      | total_terms  | 60                |
      | provider_id  | PROV-002          |
      | cost         | 6000000.00        |
      | expense_type | EXTRAORDINARIA    |
    Then the response status is 201

  @edge-case
  Scenario: Cannot create duplicate term number for same multi-term group
    Given a multi-term expense exists with total_terms "3"
    And term 1 already exists in the group
    When I attempt to create another term 1 in the same group
    Then the response status is 409
    And the error message is "Term 1 already exists for this multi-term expense group"

  # ──────────────────────────────────────────────
  # Multi-term: liquidación and prorrateo implications
  # ──────────────────────────────────────────────

  @legal-requirement
  Scenario: Each term of multi-term expense prorratea independently in its period
    Given a multi-term expense with total_terms "3" and total cost "300000.00" split as:
      | period_code | term | cost      |
      | 202601      | 1    | 100000.00 |
      | 202602      | 2    | 100000.00 |
      | 202603      | 3    | 100000.00 |
    When the liquidación is generated for period "202601"
    Then only 100000.00 from this multi-term expense is included in prorrateo
    And the liquidación for period "202602" includes only 100000.00
    And the liquidación for period "202603" includes only 100000.00

  @edge-case
  Scenario: PENDING term in multi-term extraordinary expense is excluded individually
    Given a multi-term EXTRAORDINARIA expense with total_terms "3"
    And term 1 is APPROVED
    And term 2 is PENDING
    And term 3 is APPROVED
    When the liquidación is generated for each period
    Then term 1 is included in its period's liquidación
    And term 2 is excluded from its period's liquidación
    And term 3 is included in its period's liquidación
