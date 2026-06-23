Feature: Payment Query and History
  As a consorcio administrator
  I want to list, filter, and view payment history and unit balances
  So that I can track what each unit has paid and what remains outstanding

  Background:
    Given a consorcio "Consorcio Ejemplo" exists with CUIT 30-12345678-9
    And a period "202601" is OPEN for consorcio "Consorcio Ejemplo"
    And a period "202602" is OPEN for consorcio "Consorcio Ejemplo"
    And a unit "UF-1A" exists in consorcio "Consorcio Ejemplo" with percentage 25.00%
    And a unit "UF-1B" exists in consorcio "Consorcio Ejemplo" with percentage 25.00%
    And a unit "UF-1C" exists in consorcio "Consorcio Ejemplo" with percentage 50.00%
    And the current date is 2026-06-15

  # --- Payment filter by unit, period, method, status ---

  @happy-path
  Scenario: List all payments for a consorcio
    Given the following payments exist in consorcio "Consorcio Ejemplo":
      | payment_id | unit   | period | amount  | method    | status   |
      | PAY-001    | UF-1A  | 202601 | 10000.00| TRANSFER  | ACTIVE   |
      | PAY-002    | UF-1B  | 202601 | 8000.00 | CASH      | ACTIVE   |
      | PAY-003    | UF-1A  | 202602 | 5000.00 | TRANSFER  | ACTIVE   |
    When I list all payments for consorcio "Consorcio Ejemplo"
    Then the result contains 3 payments
    And the result includes PAY-001, PAY-002, and PAY-003

  @happy-path
  Scenario: Filter payments by unit
    Given the following payments exist in consorcio "Consorcio Ejemplo":
      | payment_id | unit   | period | amount  | method    | status   |
      | PAY-001    | UF-1A  | 202601 | 10000.00| TRANSFER  | ACTIVE   |
      | PAY-002    | UF-1B  | 202601 | 8000.00 | CASH      | ACTIVE   |
      | PAY-003    | UF-1A  | 202602 | 5000.00 | TRANSFER  | ACTIVE   |
    When I list payments for consorcio "Consorcio Ejemplo" filtered by unit "UF-1A"
    Then the result contains 2 payments
    And the result includes PAY-001 and PAY-003
    And the result does not include PAY-002

  @happy-path
  Scenario: Filter payments by period
    Given the following payments exist in consorcio "Consorcio Ejemplo":
      | payment_id | unit   | period | amount  | method    | status   |
      | PAY-001    | UF-1A  | 202601 | 10000.00| TRANSFER  | ACTIVE   |
      | PAY-002    | UF-1B  | 202601 | 8000.00 | CASH      | ACTIVE   |
      | PAY-003    | UF-1A  | 202602 | 5000.00 | TRANSFER  | ACTIVE   |
    When I list payments for consorcio "Consorcio Ejemplo" filtered by period "202601"
    Then the result contains 2 payments
    And the result includes PAY-001 and PAY-002

  @happy-path
  Scenario: Filter payments by method
    Given the following payments exist in consorcio "Consorcio Ejemplo":
      | payment_id | unit   | period | amount  | method    | status   |
      | PAY-001    | UF-1A  | 202601 | 10000.00| TRANSFER  | ACTIVE   |
      | PAY-002    | UF-1B  | 202601 | 8000.00 | CASH      | ACTIVE   |
      | PAY-003    | UF-1A  | 202602 | 5000.00 | TRANSFER  | ACTIVE   |
    When I list payments for consorcio "Consorcio Ejemplo" filtered by method "TRANSFER"
    Then the result contains 2 payments
    And the result includes PAY-001 and PAY-003

  @happy-path
  Scenario: Filter payments by status
    Given the following payments exist in consorcio "Consorcio Ejemplo":
      | payment_id | unit   | period | amount  | method    | status    |
      | PAY-001    | UF-1A  | 202601 | 10000.00| TRANSFER  | ACTIVE    |
      | PAY-002    | UF-1B  | 202601 | 8000.00 | CASH      | ACTIVE    |
      | PAY-002-R  | UF-1B  | 202601 | 8000.00 | CASH      | REVERSED  |
    When I list payments for consorcio "Consorcio Ejemplo" filtered by status "ACTIVE"
    Then the result contains 2 payments
    And the result includes PAY-001 and PAY-002
    And the result does not include PAY-002-R

  @happy-path
  Scenario: Combined filters: unit + period + method
    Given the following payments exist in consorcio "Consorcio Ejemplo":
      | payment_id | unit   | period | amount  | method    | status   |
      | PAY-001    | UF-1A  | 202601 | 10000.00| TRANSFER  | ACTIVE   |
      | PAY-002    | UF-1A  | 202601 | 5000.00 | CASH      | ACTIVE   |
      | PAY-003    | UF-1A  | 202602 | 3000.00 | TRANSFER  | ACTIVE   |
      | PAY-004    | UF-1B  | 202601 | 7000.00 | TRANSFER  | ACTIVE   |
    When I list payments for consorcio "Consorcio Ejemplo" filtered by:
      | filter | value    |
      | unit   | UF-1A    |
      | period | 202601   |
      | method | TRANSFER |
    Then the result contains 1 payment
    And the result includes PAY-001

  @edge-case
  Scenario: Filter by non-existent unit returns empty result
    When I list payments for consorcio "Consorcio Ejemplo" filtered by unit "UF-999"
    Then the result is empty

  @edge-case
  Scenario: Filter by non-existent period returns empty result
    When I list payments for consorcio "Consorcio Ejemplo" filtered by period "209999"
    Then the result is empty

  # --- Hash chain and version tracking (P3: Immutable Audit + P5: Strict Typing) ---

  @legal-requirement @performance
  Scenario: Each payment has a cryptographic hash computed at creation
    When I register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 10000.00   |
      | method       | TRANSFER   |
      | payment_date | 2026-06-15 |
    Then the payment has a non-empty hash field
    And the hash is a valid SHA-256 hex string

  @legal-requirement
  Scenario: Payment version starts at 1 and increments on any state-related change
    Given a payment "PAY-001" is created with version 1
    When I reverse payment "PAY-001"
    Then the original payment "PAY-001" version remains 1
    And the new reversal payment has version 1
    And no existing payment's version field is modified

  @legal-requirement
  Scenario: Tombstone flag is false for active payments
    When I register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 10000.00   |
      | method       | TRANSFER   |
      | payment_date | 2026-06-15 |
    Then the payment tombstone is false

  @legal-requirement
  Scenario: Hash is consistent for identical payment data
    Given I register a payment "PAY-A" with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 10000.00   |
      | method       | TRANSFER   |
      | payment_date | 2026-06-15 |
    And I register another payment "PAY-B" with identical data
    Then the hash of PAY-A is different from the hash of PAY-B
    And both hashes are valid SHA-256

  # --- Unit balance summary: total paid vs outstanding ---

  @happy-path
  Scenario: Unit balance summary shows total paid
    Given the unit "UF-1A" has the following debt:
      | period | total_debt |
      | 202601 | 15000.00   |
    And the following ACTIVE payments exist for unit "UF-1A":
      | payment_id | period | amount  |
      | PAY-001    | 202601 | 10000.00|
      | PAY-002    | 202601 | 3000.00 |
    When I request the balance summary for unit "UF-1A" in consorcio "Consorcio Ejemplo"
    Then the balance shows:
      | field         | value    |
      | total_debt    | 15000.00 |
      | total_paid    | 13000.00 |
      | outstanding   | 2000.00  |

  @happy-path
  Scenario: Unit balance summary excludes REVERSED payments
    Given the unit "UF-1A" has the following debt:
      | period | total_debt |
      | 202601 | 15000.00   |
    And the following payments exist for unit "UF-1A":
      | payment_id | period | amount  | status   |
      | PAY-001    | 202601 | 10000.00| ACTIVE   |
      | PAY-002    | 202601 | 5000.00 | ACTIVE   |
      | PAY-003    | 202601 | 5000.00 | REVERSED |
    When I request the balance summary for unit "UF-1A" in consorcio "Consorcio Ejemplo"
    Then the balance shows:
      | field         | value    |
      | total_debt    | 15000.00 |
      | total_paid    | 15000.00 |
      | outstanding   | 0.00     |

  @happy-path
  Scenario: Unit balance summary across multiple periods
    Given the unit "UF-1A" has the following debt:
      | period | total_debt |
      | 202601 | 15000.00   |
      | 202602 | 15000.00   |
    And the following ACTIVE payments exist for unit "UF-1A":
      | payment_id | period | amount  |
      | PAY-001    | 202601 | 10000.00|
      | PAY-002    | 202602 | 5000.00 |
    When I request the balance summary for unit "UF-1A" in consorcio "Consorcio Ejemplo"
    Then the balance shows:
      | field         | value    |
      | total_debt    | 30000.00 |
      | total_paid    | 15000.00 |
      | outstanding   | 15000.00 |

  @edge-case
  Scenario: Unit balance when no payments have been made
    Given the unit "UF-1C" has the following debt:
      | period | total_debt |
      | 202601 | 20000.00   |
    And no payments exist for unit "UF-1C"
    When I request the balance summary for unit "UF-1C" in consorcio "Consorcio Ejemplo"
    Then the balance shows:
      | field         | value    |
      | total_debt    | 20000.00 |
      | total_paid    | 0.00     |
      | outstanding   | 20000.00 |

  @edge-case
  Scenario: Unit balance with overpayment
    Given the unit "UF-1A" has the following debt:
      | period | total_debt |
      | 202601 | 15000.00   |
    And the following ACTIVE payments exist for unit "UF-1A":
      | payment_id | period | amount  |
      | PAY-001    | 202601 | 20000.00|
    When I request the balance summary for unit "UF-1A" in consorcio "Consorcio Ejemplo"
    Then the balance shows:
      | field         | value    |
      | total_debt    | 15000.00 |
      | total_paid    | 20000.00 |
      | outstanding   | -5000.00 |
      | overpayment   | 5000.00  |

  # --- Payment history across periods ---

  @happy-path
  Scenario: Payment history shows all payments for a unit across periods
    Given the following payments exist for unit "UF-1A":
      | payment_id | period | amount  | method    | status   | payment_date |
      | PAY-001    | 202512 | 10000.00| TRANSFER  | ACTIVE   | 2025-12-10   |
      | PAY-002    | 202601 | 15000.00| CASH      | ACTIVE   | 2026-01-05   |
      | PAY-003    | 202604 | 15000.00| TRANSFER  | ACTIVE   | 2026-04-10   |
    When I request the payment history for unit "UF-1A" in consorcio "Consorcio Ejemplo"
    Then the history contains 3 entries
    And the entries are ordered by payment_date descending
    And the first entry has payment_date "2026-04-10"

  @happy-path
  Scenario: Payment history includes REVERSED payments with reversal annotation
    Given the following payments exist for unit "UF-1A":
      | payment_id | period | amount  | method    | status   | payment_date | reversed_from |
      | PAY-001    | 202601 | 10000.00| TRANSFER  | ACTIVE   | 2026-01-05   |               |
      | PAY-001-R  | 202601 | 10000.00| TRANSFER  | REVERSED | 2026-01-10   | PAY-001       |
    When I request the payment history for unit "UF-1A" in consorcio "Consorcio Ejemplo"
    Then the history contains 2 entries
    And the entry for PAY-001 shows status ACTIVE
    And the entry for PAY-001-R shows status REVERSED
    And the entry for PAY-001-R references reversal of PAY-001

  @edge-case
  Scenario: Payment history for a unit with no payments returns empty
    When I request the payment history for unit "UF-1C" in consorcio "Consorcio Ejemplo"
    Then the history is empty

  @happy-path
  Scenario: Payment history filtered by period range
    Given the following payments exist for unit "UF-1A":
      | payment_id | period | amount  | method    | status   | payment_date |
      | PAY-001    | 202512 | 10000.00| TRANSFER  | ACTIVE   | 2025-12-10   |
      | PAY-002    | 202601 | 15000.00| CASH      | ACTIVE   | 2026-01-05   |
      | PAY-003    | 202604 | 15000.00| TRANSFER  | ACTIVE   | 2026-04-10   |
      | PAY-004    | 202606 | 15000.00| DEPOSIT   | ACTIVE   | 2026-06-01   |
    When I request the payment history for unit "UF-1A" filtered by:
      | filter      | value    |
      | period_from | 202601   |
      | period_to   | 202604   |
    Then the history contains 2 entries
    And the result includes PAY-002 and PAY-003

  # --- Payment detail with full fields ---

  @happy-path
  Scenario: Get payment detail with all fields
    Given a payment "PAY-001" exists with:
      | field        | value              |
      | unit         | UF-1A              |
      | period       | 202601             |
      | amount       | 10000.00           |
      | method       | TRANSFER           |
      | has_voucher  | true               |
      | voucher_ref  | COMP-12345         |
      | notes        | Pago expensas enero|
      | status       | ACTIVE             |
      | payment_date | 2026-01-15         |
    When I retrieve the payment detail for "PAY-001"
    Then the payment detail includes:
      | field        | value              |
      | unit         | UF-1A              |
      | period       | 202601             |
      | amount       | 10000.00           |
      | method       | TRANSFER           |
      | has_voucher  | true               |
      | voucher_ref  | COMP-12345         |
      | notes        | Pago expensas enero|
      | status       | ACTIVE             |
      | payment_date | 2026-01-15         |
    And the payment has a linked recibo

  @edge-case
  Scenario: Retrieve non-existent payment returns not found
    When I attempt to retrieve payment detail for "NONEXISTENT-ID"
    Then the result is not found
    And the error code is "PAYMENT_NOT_FOUND"
