Feature: Liquidación Calculation and Lifecycle
  As a consorcio administrator
  I want to generate accurate liquidación documents per unit per period
  So that each owner receives a legally valid statement of their financial obligation

  Background:
    Given a consorcio "Torre Norte" with fiscal period "202601" in state OPEN
    And the following unidades funcionales exist:
      | unit_id    | group_A_pct | group_B_pct | group_C_pct |
      | UF-1       | 40.00       | 35.00       | 25.00       |
      | UF-2       | 35.00       | 40.00       | 40.00       |
      | UF-3       | 25.00       | 25.00       | 35.00       |
    And the following expenses are registered for period "202601":
      | expense_id | group | description              | total_cost | type      | status   |
      | EXP-001    | A     | Mantenimiento ascensor   | 1000.00    | ORDINARIA | APPROVED |
      | EXP-002    | B     | Limpieza general         | 600.00     | ORDINARIA | APPROVED |
      | EXP-003    | C     | Seguro edificio          | 400.00     | ORDINARIA | APPROVED |
    And the round_off_limit for consorcio "Torre Norte" is "0.01"

  # ─── I5: total_debt = previous_balance + total_unit_expenses + compensatory_interest + punitive_interest + round_off ───
  @happy-path @legal-requirement
  Scenario: total_debt composes all components correctly (I5)
    Given the previous_balance for unit "UF-1" is "150.00"
    And the interest rate for period "202601" is annual "36.00" percent
    And compensatory interest for unit "UF-1" in period "202601" is "5.00" percent
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has:
      | previous_balance       | 150.00 |
      | total_unit_expenses    | 710.00 |
      | punitive_interest      | 4.50   |
      | compensatory_interest  | 35.50  |
      | total_debt             | 900.00 |
    And the liquidación formula holds: total_debt = previous_balance + total_unit_expenses + punitive_interest + compensatory_interest + round_off

  # ─── I6: current_balance = total_debt - payments_applied ───
  @happy-path @legal-requirement
  Scenario: current_balance subtracts payments from total_debt (I6)
    Given the previous_balance for unit "UF-1" is "200.00"
    And the interest rate for period "202601" is "0.00" percent
    And no compensatory interest is configured
    And unit "UF-1" has payments totalling "350.00" applied to period "202601"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has:
      | total_debt       | 910.00 |
      | payments_applied | 350.00 |
      | current_balance  | 560.00 |
    And current_balance = total_debt - payments_applied

  # ─── I7: Negative current_balance → credit carried forward ───
  @happy-path @legal-requirement
  Scenario: Overpayment produces a credit for the next period (I7)
    Given the previous_balance for unit "UF-2" is "100.00"
    And the interest rate for period "202601" is "0.00" percent
    And no compensatory interest is configured
    And unit "UF-2" has payments totalling "1500.00" applied to period "202601"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-2" has:
      | current_balance | -650.00 |
    And the negative current_balance of "-650.00" is flagged as credit for period "202602"
    And the previous_balance for unit "UF-2" in period "202602" will be "-650.00"

  @edge-case
  Scenario: Zero current_balance when payment exactly matches total_debt
    Given the previous_balance for unit "UF-3" is "0.00"
    And unit "UF-3" has payments totalling "500.00" applied to period "202601"
    And total_unit_expenses for UF-3 is "500.00"
    And interest rate is "0.00" percent
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-3" has:
      | current_balance | 0.00 |

  # ─── I8: Punitive interest = previous_balance × (annual_percentage / 12) IF > 0 ───
  @happy-path @legal-requirement
  Scenario Outline: Punitive interest calculated monthly on positive previous balance (I8, CCC Art. 768)
    Given the interest rate for period "202601" is annual "60.00" percent
    And the previous_balance for unit "UF-1" is "<previous_balance>"
    And no compensatory interest is configured
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has punitive_interest "<expected_interest>"

    Examples:
      | previous_balance | expected_interest |
      | 1200.00          | 60.00             |
      | 600.00           | 30.00             |
      | 0.00             | 0.00              |
      | -150.00          | 0.00              |
      | 0.01             | 0.00              |

  @edge-case
  Scenario: Zero punitive interest when previous_balance is exactly zero
    Given the interest rate for period "202601" is annual "36.00" percent
    And the previous_balance for unit "UF-1" is "0.00"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has punitive_interest "0.00"

  @edge-case
  Scenario: Zero punitive interest when previous_balance is negative (unused credit)
    Given the interest rate for period "202601" is annual "48.00" percent
    And the previous_balance for unit "UF-1" is "-300.00"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has punitive_interest "0.00"

  # ─── I9: Compensatory interest = total_unit_expenses × (percentage / 100) ───
  @happy-path @legal-requirement
  Scenario: Compensatory interest applied when configured for unit and period (I9)
    Given the previous_balance for unit "UF-2" is "0.00"
    And the interest rate for period "202601" is "0.00" percent
    And compensatory interest is configured for unit "UF-2" in period "202601" at "3.50" percent with description "Fondo de reserva"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-2" has:
      | compensatory_interest | 20.13 |
    And compensatory_interest = total_unit_expenses × 0.035

  @edge-case
  Scenario: No compensatory interest when not configured for unit+period
    Given unit "UF-3" has no compensatory interest configured for period "202601"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-3" has compensatory_interest "0.00"

  @edge-case
  Scenario Outline: Compensatory interest is zero when percentage is zero
    Given compensatory interest is configured for unit "UF-1" in period "202601" at "<percentage>" percent
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has compensatory_interest "0.00"

    Examples:
      | percentage |
      | 0.00       |
      | 0          |

  @edge-case
  Scenario Outline: Compensatory interest calculated correctly at boundary percentages
    Given the previous_balance for unit "UF-1" is "0.00"
    And the interest rate for period "202601" is "0.00" percent
    And compensatory interest is configured for unit "UF-1" in period "202601" at "<percentage>" percent
    And total_unit_expenses for UF-1 is "<expenses>"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has compensatory_interest "<expected>"

    Examples:
      | percentage | expenses | expected |
      | 100.00     | 800.00   | 800.00   |
      | 50.00      | 800.00   | 400.00   |
      | 1.00       | 800.00   | 8.00     |
      | 0.01       | 10000.00 | 1.00     |

  # ─── I10: Round-off ensures total_debt is whole cent within ±round_off_limit ───
  @happy-path @legal-requirement
  Scenario: Round-off keeps total_debt within ±round_off_limit (I10)
    Given the previous_balance for unit "UF-1" is "10.333"
    And the interest rate for period "202601" is "0.00" percent
    And no compensatory interest is configured
    And total_unit_expenses for UF-1 is "800.00"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has:
      | total_debt | 810.33 |
      | round_off  | -0.003 |
    And the round_off absolute value does not exceed "0.01"

  @edge-case
  Scenario Outline: Round-off works correctly for sub-cent raw debts
    Given the previous_balance for unit "UF-1" is "<previous>"
    And the interest rate for period "202601" is "0.00" percent
    And total_unit_expenses for UF-1 is "<expenses>"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has total_debt "<total_debt>"

    Examples:
      | previous | expenses | total_debt |
      | 100.001  | 200.001  | 300.00     |
      | 100.005  | 200.005  | 300.01     |
      | 100.004  | 200.004  | 300.01     |
      | 100.006  | 200.006  | 300.01     |
      | 100.000  | 200.000  | 300.00     |

  @edge-case
  Scenario: Round-off is zero when raw_debt is already whole cents
    Given the previous_balance for unit "UF-1" is "150.00"
    And the interest rate for period "202601" is "0.00" percent
    And total_unit_expenses for UF-1 is "650.00"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has round_off "0.00"

  # ─── I13: QR code in liquidación ───
  @legal-requirement
  Scenario: DRAFT liquidación includes QR code linking to supporting documents (I13, CABA DI-1146/24)
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has a qr_code field that is not empty
    And the QR code links to supporting expense documents for period "202601" and unit "UF-1"

  @legal-requirement
  Scenario: ISSUED liquidación retains its QR code after issuance
    Given a liquidación exists for unit "UF-1" period "202601" in status DRAFT
    And the liquidación has QR code "qr-doc-202601-uf1-v1"
    When the liquidación is issued
    Then the liquidación still has QR code "qr-doc-202601-uf1-v1"

  # ─── I16: DRAFT can be recalculated; ISSUED is immutable ───
  @happy-path @legal-requirement
  Scenario: DRAFT liquidación can be recalculated (I16)
    Given a liquidación exists for unit "UF-1" period "202601" in status DRAFT
    When I recalculate liquidaciones for period "202601" with updated data
    Then the liquidación for unit "UF-1" is updated with the new values
    And the liquidación version is incremented

  @legal-requirement
  Scenario: ISSUED liquidación cannot be modified (I16)
    Given a liquidación exists for unit "UF-1" period "202601" in status ISSUED
    When I attempt to recalculate liquidaciones for period "202601"
    Then the recalculation is rejected for unit "UF-1"
    And the error message indicates "Liquidación already issued and immutable"

  @legal-requirement
  Scenario: ISSUED liquidación cannot be modified via any mutation
    Given a liquidación exists for unit "UF-1" period "202601" in status ISSUED
    When I attempt to modify any field of the liquidación
    Then the operation is rejected
    And the liquidación retains its original values unchanged

  # ─── Status transitions ───
  @happy-path
  Scenario: Liquidación progresses through normal lifecycle DRAFT → ISSUED → SETTLED
    Given a liquidación exists for unit "UF-1" period "202601" in status DRAFT
    And the liquidación has total_debt "800.00" and current_balance "800.00"
    When the administrator issues the liquidación
    Then the liquidación status is ISSUED
    And issued_at is set to the current timestamp
    When unit "UF-1" makes full payment covering "800.00"
    Then the liquidación status transitions to SETTLED

  @edge-case
  Scenario: Liquidación in DRAFT can be cancelled
    Given a liquidación exists for unit "UF-1" period "202601" in status DRAFT
    When the administrator cancels the liquidación
    Then the liquidación status is CANCELLED

  @edge-case
  Scenario: ISSUED liquidación can be cancelled (overridden by new calculation or error)
    Given a liquidación exists for unit "UF-1" period "202601" in status ISSUED
    When the administrator cancels the liquidación due to calculation error
    Then the liquidación status is CANCELLED
    And the cancellation is logged as an immutable event

  @edge-case
  Scenario: CANCELLED liquidación cannot be re-issued directly
    Given a liquidación exists for unit "UF-1" period "202601" in status CANCELLED
    When I attempt to issue the liquidación
    Then the operation is rejected
    And the error message indicates "Cannot issue a cancelled liquidación"

  @edge-case
  Scenario: SETTLED liquidación is terminal and cannot transition further
    Given a liquidación exists for unit "UF-1" period "202601" in status SETTLED
    When I attempt to cancel the liquidación
    Then the operation is rejected
    And the error message indicates "Settled liquidación cannot be modified"

  # ─── I17: Previous balance cascade ───
  @legal-requirement
  Scenario: Current balance of period N becomes previous balance of period N+1 (I17)
    Given period "202601" liquidaciones are ISSUED with current balances:
      | unit_id | current_balance |
      | UF-1    | 500.00          |
      | UF-2    | -50.00          |
      | UF-3    | 200.00          |
    When I calculate liquidaciones for period "202602"
    Then the previous_balance in period "202602" liquidaciones is:
      | unit_id | previous_balance |
      | UF-1    | 500.00           |
      | UF-2    | -50.00           |
      | UF-3    | 200.00           |

  @legal-requirement
  Scenario: Multi-period cascade maintains chain integrity (I17)
    Given period "202601" has been calculated and issued
    And unit "UF-1" has total_debt "800.00" with payment "300.00", current_balance "500.00"
    And period "202602" carries forward previous_balance "500.00", adds new expenses "600.00", no payments
    And period "202603" carries forward the resulting current_balance from "202602"
    When I calculate the cascade from "202601" through "202603"
    Then the current_balance for unit "UF-1" in period "202603" is "1100.00"
    And the chain is cryptographically verified via hash links

  # ─── I18: Fallback when no liquidación for period N ───
  @legal-requirement
  Scenario: If no liquidación for period N, use latest available previous_balance (I18)
    Given period "202601" liquidaciones are ISSUED for all units with current balances:
      | unit_id | current_balance |
      | UF-1    | 500.00          |
      | UF-2    | -50.00          |
      | UF-3    | 200.00          |
    And no liquidación exists for period "202602" (calculation was skipped)
    When I calculate liquidaciones for period "202603"
    Then the previous_balance for period "202603" units uses the latest available current_balance from:
      | unit_id | previous_balance_source | expected_previous_balance |
      | UF-1    | 202601                  | 500.00                    |
      | UF-2    | 202601                  | -50.00                    |
      | UF-3    | 202601                  | 200.00                    |

  @edge-case
  Scenario: First period has previous_balance of zero for all units
    Given no prior liquidaciones exist for any period
    When I calculate liquidaciones for period "202601"
    Then every unit has previous_balance "0.00"

  # ─── Idempotent recalculation ───
  @happy-path @performance
  Scenario: Recalculation with same data produces identical output (idempotency)
    Given I have calculated liquidaciones for period "202601" once
    When I recalculate liquidaciones for period "202601" with the exact same inputs
    Then every liquidación has the same values as the first calculation:
      | field                 |
      | total_unit_expenses   |
      | punitive_interest     |
      | compensatory_interest |
      | round_off             |
      | total_debt            |
      | current_balance       |
    And the hash of each liquidación matches the original

  @edge-case
  Scenario: Idempotent recalculation with multiple retries produces consistent results
    Given I have calculated liquidaciones for period "202601"
    When I recalculate liquidaciones for period "202601" 5 times with identical data
    Then all 5 results for unit "UF-1" total_debt are identical
    And all 5 results for unit "UF-2" total_debt are identical
    And all 5 results for unit "UF-3" total_debt are identical

  # ─── Interest table configuration ───
  @happy-path
  Scenario: Interest table rate applies monthly to calculate punitive interest
    Given the InterestTable for consorcio "Torre Norte" has:
      | period_code | annual_percentage |
      | 202601      | 36.00             |
      | 202602      | 48.00             |
    And unit "UF-1" has previous_balance "1200.00" for period "202601"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has punitive_interest "36.00"
    And the monthly_rate is calculated as 36.00 / 12 = 3.00%

  @edge-case
  Scenario: Updating interest rate for a period recalculates liquidaciones in DRAFT
    Given the InterestTable has annual_percentage "24.00" for period "202601"
    And liquidaciones for period "202601" are in DRAFT with punitive_interest calculated at 24%
    When the interest rate for period "202601" is updated to "36.00"
    And I recalculate liquidaciones for period "202601"
    Then punitive interest is recalculated using the new rate of "36.00" percent

  @edge-case
  Scenario: Zero annual interest rate produces zero punitive interest
    Given the InterestTable for period "202601" has annual_percentage "0.00"
    And unit "UF-1" has previous_balance "5000.00"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has punitive_interest "0.00"

  # ─── Compensatory interest configuration ───
  @happy-path
  Scenario: Compensatory interest can be configured per unit per period independently
    Given compensatory interest is configured:
      | unit_id | period_code | percentage | description          |
      | UF-1    | 202601      | 5.00       | Fondo de reserva     |
      | UF-2    | 202601      | 0.00       | No compensation      |
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has compensatory_interest greater than "0.00"
    And the liquidación for unit "UF-2" has compensatory_interest "0.00"
    And the liquidación for unit "UF-3" has compensatory_interest "0.00"

  @edge-case
  Scenario: Compensatory interest with description and comments is stored
    Given compensatory interest is configured for unit "UF-1" in period "202601" with:
      | percentage  | 3.00                                |
      | description | Fondo de reserva                    |
      | comments    | Aprobado en asamblea del 2026-01-15 |
    When I retrieve the compensatory interest configuration
    Then it contains the exact description and comments

  # ─── Multi-period cascade with full integrity ───
  @happy-path @performance
  Scenario: Three-period cascade with mixed payment behavior
    Given period "202601" has previous_balance "0.00" for all units
    And period "202601" expenses total "2000.00"
    And interest rate is "36.00" percent for all periods
    And unit "UF-1" pays "600.00" in period "202601", "700.00" in period "202602", "0.00" in "202603"
    When I calculate and cascade for periods "202601", "202602", "202603"
    Then the cascade trace for unit "UF-1" shows:
      | period | previous_balance | total_unit_expenses | punitive_interest | payments_applied | current_balance |
      | 202601 | 0.00             | 800.00              | 0.00              | 600.00           | 200.00          |
      | 202602 | 200.00           | 800.00              | 6.00              | 700.00           | 306.00          |
      | 202603 | 306.00           | 800.00              | 9.18              | 0.00             | 1115.18         |

  @happy-path
  Scenario: Round-off does not accumulate errors across multi-period cascade
    Given period "202601" has previous_balance "0.00" for all units
    And unit "UF-1" consistently has total_unit_expenses "800.333" each period
    And interest rate is "0.00" percent
    And no payments are made
    When I calculate and cascade for 12 consecutive periods
    Then the cumulative round_off across all periods does not exceed "0.12"

  @edge-case
  Scenario: Payment applied reduces current_balance correctly
    Given the liquidación for unit "UF-1" period "202601" has:
      | total_debt       | 800.00 |
      | payments_applied | 500.00 |
      | current_balance  | 300.00 |
    When an additional payment of "200.00" is applied to the same unit+period
    Then the liquidación is recalculated (if DRAFT) with:
      | payments_applied | 700.00 |
      | current_balance  | 100.00 |

  @edge-case
  Scenario: Multiple partial payments are aggregated into payments_applied
    Given unit "UF-1" has payments for period "202601":
      | payment_id | amount |
      | PAY-001    | 100.00 |
      | PAY-002    | 150.00 |
      | PAY-003    | 75.00  |
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has payments_applied "325.00"
