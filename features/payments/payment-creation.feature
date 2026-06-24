Feature: Payment Creation
  As a consorcio administrator
  I want to register payments from unit owners
  So that their debt is reduced for the corresponding period

  Background:
    Given a consorcio "Consorcio Ejemplo" exists with CUIT 30-12345678-9
    And a period "202601" is OPEN for consorcio "Consorcio Ejemplo"
    And a unit "UF-1A" exists in consorcio "Consorcio Ejemplo" with percentage 25.00%
    And the current date is 2026-06-15

  # --- I1: Payment amount MUST be > 0.00 ---

  @happy-path
  Scenario: Register a transfer payment with positive amount
    When I register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 15000.00   |
      | method       | TRANSFER   |
      | payment_date | 2026-06-15 |
    Then a Payment is created with status ACTIVE
    And the payment amount is 15000.00
    And the payment version is 1
    And a Recibo B is auto-generated and linked to the payment

  @edge-case @I1
  Scenario: Reject payment with zero amount
    When I attempt to register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 0.00       |
      | method       | TRANSFER   |
      | payment_date | 2026-06-15 |
    Then the payment is rejected
    And the error code is "INVALID_AMOUNT"
    And the error message is "Payment amount must be greater than 0.00"

  @edge-case @I1
  Scenario: Reject payment with negative amount
    When I attempt to register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | -5000.00   |
      | method       | TRANSFER   |
      | payment_date | 2026-06-15 |
    Then the payment is rejected
    And the error code is "INVALID_AMOUNT"
    And the error message is "Payment amount must be greater than 0.00"

  @happy-path @I1
  Scenario Outline: Register payment with valid positive amounts
    When I register a payment with:
      | field        | value        |
      | unit         | UF-1A        |
      | period       | 202601       |
      | amount       | <amount>     |
      | method       | TRANSFER     |
      | payment_date | 2026-06-15   |
    Then a Payment is created with status ACTIVE
    And the payment amount is <amount>

    Examples:
      | amount     |
      | 0.01       |
      | 100.50     |
      | 99999.99   |

  # --- I3 & I10: Payment must reference valid unit in same consorcio ---

  @edge-case @I3 @I10
  Scenario: Reject payment for unit that does not exist
    When I attempt to register a payment with:
      | field        | value      |
      | unit         | UF-999     |
      | period       | 202601     |
      | amount       | 5000.00    |
      | method       | CASH       |
      | payment_date | 2026-06-15 |
    Then the payment is rejected
    And the error code is "UNIT_NOT_FOUND"
    And the error message is "Unit UF-999 does not exist in consorcio Consorcio Ejemplo"

  @edge-case @I3 @I10
  Scenario: Reject payment for unit belonging to a different consorcio
    Given a consorcio "Consorcio Otro" exists with CUIT 30-98765432-0
    And a unit "UF-2B" exists in consorcio "Consorcio Otro" with percentage 50.00%
    When I attempt to register a payment for unit "UF-2B" in consorcio "Consorcio Ejemplo" with:
      | field        | value      |
      | amount       | 5000.00    |
      | period       | 202601     |
      | method       | CASH       |
      | payment_date | 2026-06-15 |
    Then the payment is rejected
    And the error code is "UNIT_NOT_IN_CONSORCIO"

  # --- I4: NO_VOUCHER flag when CASH + has_voucher = false ---

  @happy-path @I4
  Scenario: Register a cash payment with voucher
    When I register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 8000.00    |
      | method       | CASH       |
      | has_voucher  | true       |
      | voucher_ref  | REC-001    |
      | payment_date | 2026-06-15 |
    Then a Payment is created with status ACTIVE
    And the payment has_voucher is true
    And the payment voucher_ref is "REC-001"
    And no warning flag is set

  @legal-requirement @I4
  Scenario: Register cash payment without voucher sets NO_VOUCHER warning
    When I register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 5000.00    |
      | method       | CASH       |
      | has_voucher  | false      |
      | voucher_ref  |            |
      | payment_date | 2026-06-15 |
    Then a Payment is created with status ACTIVE
    And the payment has_voucher is false
    And the payment has a NO_VOUCHER warning flag
    And the payment voucher_ref is empty

  @happy-path @I4
  Scenario: Register transfer payment without voucher is valid
    When I register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 12000.00   |
      | method       | TRANSFER   |
      | has_voucher  | false      |
      | payment_date | 2026-06-15 |
    Then a Payment is created with status ACTIVE
    And the payment has_voucher is false
    And no NO_VOUCHER warning flag is set

  @happy-path @I4
  Scenario Outline: NO_VOUCHER flag only applies to CASH method
    When I register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 5000.00    |
      | method       | <method>   |
      | has_voucher  | false      |
      | payment_date | 2026-06-15 |
    Then a Payment is created with status ACTIVE
    And the NO_VOUCHER flag is <flag_state>

    Examples:
      | method       | flag_state |
      | TRANSFER     | absent     |
      | DEPOSIT      | absent     |
      | MERCADOPAGO  | absent     |
      | OTHER        | absent     |
      | CASH         | present    |

  # --- I9: payment_date cannot be in the future ---

  @edge-case @I9
  Scenario: Reject payment with future date
    When I attempt to register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 5000.00    |
      | method       | CASH       |
      | payment_date | 2026-06-16 |
    Then the payment is rejected
    And the error code is "FUTURE_DATE"
    And the error message is "Payment date cannot be in the future"

  @happy-path @I9
  Scenario Outline: Accept payment with past or present date
    When I register a payment with:
      | field        | value        |
      | unit         | UF-1A        |
      | period       | 202601       |
      | amount       | 5000.00      |
      | method       | TRANSFER     |
      | payment_date | <date>       |
    Then a Payment is created with status ACTIVE
    And the payment_date is <date>

    Examples:
      | date        |
      | 2026-06-15  |
      | 2026-06-01  |
      | 2025-12-31  |
      | 2026-01-01  |

  # --- I7: Payment creation auto-generates Recibo B or C ---

  @happy-path @I7
  Scenario: Auto-generate Recibo B for consorcio with IVA Responsable Inscripto
    Given the consorcio "Consorcio Ejemplo" IVA condition is RESPONSABLE_INSCRIPTO
    When I register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 10000.00   |
      | method       | TRANSFER   |
      | payment_date | 2026-06-15 |
    Then a Payment is created with status ACTIVE
    And a Recibo B is auto-generated with:
      | field          | value              |
      | type           | B                  |
      | consorcio_cuit | 30-12345678-9      |
      | amount         | 10000.00           |
      | payment_ref    | <payment_id>       |
    And the Recibo B is linked to the payment

  @happy-path @I7
  Scenario: Auto-generate Recibo C for consorcio exento
    Given the consorcio "Consorcio Ejemplo" IVA condition is EXENTO
    When I register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 10000.00   |
      | method       | CASH       |
      | has_voucher  | true       |
      | payment_date | 2026-06-15 |
    Then a Payment is created with status ACTIVE
    And a Recibo C is auto-generated with:
      | field          | value              |
      | type           | C                  |
      | consorcio_cuit | 30-12345678-9      |
      | amount         | 10000.00           |
      | payment_ref    | <payment_id>       |
    And the Recibo C is linked to the payment

  @happy-path @I7
  Scenario: Generated recibo has sequential numbering
    Given the consorcio "Consorcio Ejemplo" IVA condition is RESPONSABLE_INSCRIPTO
    And the last Recibo B number for consorcio "Consorcio Ejemplo" is "00000042"
    When I register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 10000.00   |
      | method       | TRANSFER   |
      | payment_date | 2026-06-15 |
    Then the auto-generated Recibo B has number "00000043"

  @edge-case @I7
  Scenario: Recibo generation fails if consorcio has no IVA condition configured
    Given the consorcio "Consorcio Ejemplo" IVA condition is not configured
    When I attempt to register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 10000.00   |
      | method       | TRANSFER   |
      | payment_date | 2026-06-15 |
    Then the payment is rejected
    And the error code is "CONSORCIO_IVA_NOT_CONFIGURED"

  # --- PaymentMethod coverage ---

  @happy-path
  Scenario Outline: Register payment with each valid method
    When I register a payment with:
      | field        | value        |
      | unit         | UF-1A        |
      | period       | 202601       |
      | amount       | 5000.00      |
      | method       | <method>     |
      | payment_date | 2026-06-15   |
    Then a Payment is created with status ACTIVE
    And the payment method is <method>

    Examples:
      | method       |
      | CASH         |
      | TRANSFER     |
      | DEPOSIT      |
      | MERCADOPAGO  |
      | OTHER        |

  @edge-case
  Scenario: Reject payment with invalid method
    When I attempt to register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 5000.00    |
      | method       | CHEQUE     |
      | payment_date | 2026-06-15 |
    Then the payment is rejected
    And the error code is "INVALID_PAYMENT_METHOD"

  @boundary
  Scenario: Accept payment with maximum reasonable amount
    When I register a payment with:
      | field        | value              |
      | unit         | UF-1A              |
      | period       | 202601             |
      | amount       | 99999999.99        |
      | method       | TRANSFER           |
      | payment_date | 2026-06-15         |
    Then the payment is registered successfully
    And the payment amount is 99999999.99

  @boundary
  Scenario: Accept payment with minimum positive amount
    When I register a payment with:
      | field        | value      |
      | unit         | UF-1A      |
      | period       | 202601     |
      | amount       | 0.01       |
      | method       | TRANSFER   |
      | payment_date | 2026-06-15 |
    Then the payment is registered successfully
    And the payment amount is 0.01
