Feature: Payment Reversal
  As a consorcio administrator
  I want to reverse a previously registered payment
  So that incorrect payments are corrected without losing audit trail

  Background:
    Given a consorcio "Consorcio Ejemplo" exists with CUIT 30-12345678-9
    And a period "202601" is OPEN for consorcio "Consorcio Ejemplo"
    And a unit "UF-1A" exists in consorcio "Consorcio Ejemplo" with percentage 25.00%
    And a unit "UF-1B" exists in consorcio "Consorcio Ejemplo" with percentage 25.00%
    And the current date is 2026-06-15

  # --- I6: Payment reversal creates new REVERSED entry, never updates original (append-only) ---

  @happy-path @I6 @legal-requirement
  Scenario: Reverse a payment creates a new REVERSED entry and does not modify the original
    Given an ACTIVE payment "PAY-001" exists with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 10000.00   |
      | method       | TRANSFER   |
      | status       | ACTIVE     |
      | version      | 1          |
    When I reverse payment "PAY-001" with reason "Error en monto"
    Then the original payment "PAY-001" status remains ACTIVE
    And the original payment "PAY-001" version remains 1
    And a new payment "PAY-002" is created with:
      | field        | value              |
      | unit         | UF-1A              |
      | period       | 202601             |
      | amount       | 10000.00           |
      | method       | TRANSFER           |
      | status       | REVERSED           |
      | version      | 1                  |
      | reversed_from| PAY-001            |
      | reason       | Error en monto     |
    And the new payment "PAY-002" is a separate entity from "PAY-001"

  @edge-case @I6
  Scenario: Cannot reverse an already REVERSED payment
    Given an ACTIVE payment "PAY-001" exists with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 5000.00    |
      | method       | CASH       |
      | status       | ACTIVE     |
    And payment "PAY-001" has been reversed creating "PAY-002" with status REVERSED
    When I attempt to reverse payment "PAY-002"
    Then the reversal is rejected
    And the error code is "PAYMENT_ALREADY_REVERSED"
    And the error message is "Payment PAY-002 is already in REVERSED status"

  @edge-case @I6
  Scenario: Multiple reversals each create a new entry
    Given an ACTIVE payment "PAY-001" exists with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 10000.00   |
      | method       | TRANSFER   |
      | status       | ACTIVE     |
    And an ACTIVE payment "PAY-003" exists with:
      | field        | value      |
      | unit         | UF-1B      |
      | period       | 202601     |
      | amount       | 5000.00    |
      | method       | CASH       |
      | status       | ACTIVE     |
    When I reverse payment "PAY-001" with reason "Duplicado"
    And I reverse payment "PAY-003" with reason "Error de unidad"
    Then a REVERSED payment "PAY-002" exists reversing "PAY-001"
    And a REVERSED payment "PAY-004" exists reversing "PAY-003"
    And payment "PAY-001" remains ACTIVE
    And payment "PAY-003" remains ACTIVE

  @edge-case @I6
  Scenario: Reversal amount matches original exactly
    Given an ACTIVE payment "PAY-001" exists with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 12345.67   |
      | method       | DEPOSIT    |
      | status       | ACTIVE     |
    When I reverse payment "PAY-001" with reason "Monto incorrecto"
    Then the reversal payment amount is 12345.67
    And the original payment amount is 12345.67

  # --- I5 & I2: Cannot create/reverse/modify when period is ARCHIVED ---

  @edge-case @I5 @I2
  Scenario: Cannot create payment for an ARCHIVED period
    Given a period "202512" is ARCHIVED for consorcio "Consorcio Ejemplo"
    When I attempt to register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202512     |
      | amount       | 5000.00    |
      | method       | TRANSFER   |
      | payment_date | 2025-12-15 |
    Then the payment is rejected
    And the error code is "PERIOD_ARCHIVED"
    And the error message is "Cannot register payments for an archived period"

  @edge-case @I5 @I2
  Scenario: Cannot reverse payment when parent period is ARCHIVED
    Given a period "202512" is ARCHIVED for consorcio "Consorcio Ejemplo"
    And an ACTIVE payment "PAY-010" exists with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202512     |
      | amount       | 8000.00    |
      | method       | TRANSFER   |
      | status       | ACTIVE     |
    When I attempt to reverse payment "PAY-010" with reason "Corrección"
    Then the reversal is rejected
    And the error code is "PERIOD_ARCHIVED"
    And the error message is "Cannot reverse payments for an archived period"

  @happy-path @I2
  Scenario: Create payment for a CLOSED period is allowed
    Given a period "202605" is CLOSED for consorcio "Consorcio Ejemplo"
    When I register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202605     |
      | amount       | 7000.00    |
      | method       | TRANSFER   |
      | payment_date | 2026-05-20 |
    Then a Payment is created with status ACTIVE
    And the payment period is "202605"

  @happy-path @I2
  Scenario: Reverse payment in a CLOSED period is allowed
    Given a period "202605" is CLOSED for consorcio "Consorcio Ejemplo"
    And an ACTIVE payment "PAY-011" exists with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202605     |
      | amount       | 7000.00    |
      | method       | TRANSFER   |
      | status       | ACTIVE     |
    When I reverse payment "PAY-011" with reason "Ajuste"
    Then a REVERSED payment is created
    And payment "PAY-011" remains ACTIVE

  # --- I8: If payment is REVERSED, linked recibo is ANULADO ---

  @legal-requirement @I8
  Scenario: Reversing a payment anuls the linked recibo
    Given an ACTIVE payment "PAY-020" exists with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 15000.00   |
      | method       | TRANSFER   |
      | status       | ACTIVE     |
    And payment "PAY-020" has a linked Recibo B "REC-00055" with status ACTIVE
    When I reverse payment "PAY-020" with reason "Pago duplicado"
    Then the Recibo B "REC-00055" status is ANULADO
    And the Recibo B "REC-00055" has an annotation "Anulado por reversión de pago PAY-020"
    And the new REVERSED payment does NOT have a recibo linked

  @edge-case @I8
  Scenario: Reversal with already-anulado recibo still succeeds
    Given an ACTIVE payment "PAY-021" exists with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 5000.00    |
      | method       | CASH       |
      | status       | ACTIVE     |
    And payment "PAY-021" has a linked Recibo C "REC-00060" with status ANULADO
    When I reverse payment "PAY-021" with reason "Pago incorrecto"
    Then a REVERSED payment is created
    And the Recibo C "REC-00060" status remains ANULADO

  # --- PaymentStatus transitions ---

  @happy-path
  Scenario: PaymentStatus transitions from ACTIVE to REVERSED only
    Given a payment "PAY-001" is created with status ACTIVE
    When I reverse payment "PAY-001"
    Then a new payment is created with status REVERSED
    And there is no way to transition a payment directly from REVERSED back to ACTIVE
    And the only valid status transition is ACTIVE → REVERSED (via new entry)

  @edge-case
  Scenario: Newly created payment always starts as ACTIVE
    When I register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 10000.00   |
      | method       | TRANSFER   |
      | payment_date | 2026-06-15 |
    Then the payment status is ACTIVE
    And the payment status is not REVERSED

  @edge-case
  Scenario: Cannot directly set payment status to REVERSED during creation
    When I attempt to register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 10000.00   |
      | method       | TRANSFER   |
      | status       | REVERSED   |
      | payment_date | 2026-06-15 |
    Then the payment is rejected
    And the error code is "INVALID_INITIAL_STATUS"

  @validation
  Scenario: Reject reversal with empty reason
    Given an existing ACTIVE payment "PAY-REV-EMPTY-001"
    When I attempt to reverse the payment with reason ""
    Then the reversal is rejected
    And the error message contains "reason must not be empty"
