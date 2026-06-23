Feature: Prorrateo Calculation
  As a consorcio administrator
  I want expenses to be distributed across units according to their percentage participation
  So that each unit pays its fair share as mandated by CCC Art. 2046(c) and 2056(f)

  Background:
    Given a consorcio "Torre Norte" with fiscal period "202601" in state OPEN
    And the following unidades funcionales exist:
      | unit_id    | group_A_pct | group_B_pct | group_C_pct |
      | UF-1       | 40.00       | 35.00       | 25.00       |
      | UF-2       | 35.00       | 40.00       | 40.00       |
      | UF-3       | 25.00       | 25.00       | 35.00       |
    And the following expenses are registered for period "202601":
      | expense_id | group | description         | total_cost | type      | status   |
      | EXP-001    | A     | Mantenimiento ascensor | 1000.00   | ORDINARIA | APPROVED |
      | EXP-002    | B     | Limpieza general    | 600.00    | ORDINARIA | APPROVED |
      | EXP-003    | C     | Seguro edificio     | 400.00    | ORDINARIA | APPROVED |
      | EXP-004    | A     | Pintura hall A      | 300.00    | EXTRAORDINARIA | APPROVED |
      | EXP-005    | B     | Reparación bomba    | 500.00    | EXTRAORDINARIA | PENDING_APPROVAL |

  # ─── I3: unit_share = expense.total_cost × (unit.percentage_in_group / 100) ───
  @happy-path @legal-requirement
  Scenario: Unit share is proportional to percentage in a group (I3, CCC Art. 2056(f))
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" contains an ExpenseAllocation for "EXP-001" with:
      | unit_share | 400.00 |
    And the liquidación for unit "UF-2" contains an ExpenseAllocation for "EXP-001" with:
      | unit_share | 350.00 |
    And the liquidación for unit "UF-3" contains an ExpenseAllocation for "EXP-001" with:
      | unit_share | 250.00 |

  @happy-path @legal-requirement
  Scenario Outline: Unit share calculation across all groups verifies I3 formula
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "<unit_id>" has ExpenseAllocation for expense "<expense_id>" with unit_share "<expected_share>"

    Examples:
      | unit_id | expense_id | expected_share |
      | UF-1    | EXP-002    | 210.00         |
      | UF-2    | EXP-002    | 240.00         |
      | UF-3    | EXP-002    | 150.00         |
      | UF-1    | EXP-003    | 100.00         |
      | UF-2    | EXP-003    | 160.00         |
      | UF-3    | EXP-003    | 140.00         |

  # ─── I1: total_unit_expenses = SUM(expenses_breakdown[].unit_share) ───
  @happy-path @legal-requirement
  Scenario: Total unit expenses equals sum of all individual unit shares (I1)
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has total_unit_expenses equal to the sum of:
      | expense_id | unit_share |
      | EXP-001    | 400.00     |
      | EXP-002    | 210.00     |
      | EXP-003    | 100.00     |
      | EXP-004    | 120.00     |
    And total_unit_expenses for UF-1 is "830.00"

  # ─── I2: SUM(all unit total_unit_expenses) = SUM(all expenses) ───
  @happy-path @legal-requirement
  Scenario: Global sum of unit expenses equals total approved expenses for period (I2, CCC Art. 2046(c))
    Given only approved expenses for period "202601" total "2300.00"
    When I calculate liquidaciones for period "202601"
    Then the sum of total_unit_expenses across UF-1, UF-2, and UF-3 equals "2300.00"

  # ─── I4: Exemption → percentage_in_group = 0, remaining redistributed ───
  @happy-path @legal-requirement
  Scenario: Unit exempt from a group pays zero and remaining units absorb proportionally (I4, CCC Art. 2049)
    Given unit "UF-1" is exempt from expense group "A"
    And the total cost of approved Group A expenses for period "202601" is "1300.00"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has an ExpenseAllocation for "EXP-001" with:
      | unit_percentage_applied | 0.00 |
      | unit_share              | 0.00 |
    And the liquidación for unit "UF-1" has an ExpenseAllocation for "EXP-004" with:
      | unit_percentage_applied | 0.00 |
      | unit_share              | 0.00 |
    And the liquidación for unit "UF-2" has an ExpenseAllocation for "EXP-001" with:
      | unit_share | 583.33 |
    And the liquidación for unit "UF-3" has an ExpenseAllocation for "EXP-001" with:
      | unit_share | 416.67 |
    And the combined Group A unit_shares for UF-2 total "758.33"
    And the combined Group A unit_shares for UF-3 total "541.67"
    And the sum of Group A unit_shares across UF-2 and UF-3 equals "1300.00"

  @edge-case
  Scenario: All units exempt from a group results in zero distribution for that group
    Given all units "UF-1", "UF-2", and "UF-3" are exempt from expense group "C"
    When I calculate liquidaciones for period "202601"
    Then for every unit the ExpenseAllocation for expense "EXP-003" has:
      | unit_share | 0.00 |

  @edge-case
  Scenario: Only one non-exempt unit absorbs the full group expense
    Given unit "UF-2" and "UF-3" are exempt from expense group "A"
    And unit "UF-1" is not exempt from group "A"
    When I calculate liquidaciones for period "202601"
    Then the liquidación for unit "UF-1" has an ExpenseAllocation for "EXP-001" with:
      | unit_share | 1000.00 |
    And the liquidación for unit "UF-2" has an ExpenseAllocation for "EXP-001" with:
      | unit_share | 0.00 |
    And the liquidación for unit "UF-3" has an ExpenseAllocation for "EXP-001" with:
      | unit_share | 0.00 |

  # ─── Distribution Types ───
  @happy-path @legal-requirement
  Scenario: EQUAL distribution splits expense evenly across non-exempt units
    Given expense "EXP-006" of type ORDINARIA APPROVED with cost "900.00" in group "A"
      | distribution_type | EQUAL |
    And unit "UF-1" is not exempt from group "A"
    And unit "UF-2" is not exempt from group "A"
    And unit "UF-3" is not exempt from group "A"
    When I calculate liquidaciones for period "202601"
    Then the ExpenseAllocation for expense "EXP-006" across all units has:
      | unit_id | unit_share |
      | UF-1    | 300.00     |
      | UF-2    | 300.00     |
      | UF-3    | 300.00     |

  @edge-case
  Scenario: EQUAL distribution with one exempt unit skips the exempt unit
    Given expense "EXP-007" of type ORDINARIA APPROVED with cost "600.00" in group "B"
      | distribution_type | EQUAL |
    And unit "UF-1" is exempt from group "B"
    When I calculate liquidaciones for period "202601"
    Then the ExpenseAllocation for expense "EXP-007" across all units has:
      | unit_id | unit_share |
      | UF-1    | 0.00       |
      | UF-2    | 300.00     |
      | UF-3    | 300.00     |

  @happy-path
  Scenario: INDIVIDUAL distribution charges only specified unit(s)
    Given expense "EXP-008" of type ORDINARIA APPROVED with cost "150.00" in group "A"
      | distribution_type | INDIVIDUAL |
      | target_unit_ids   | UF-2       |
    When I calculate liquidaciones for period "202601"
    Then the ExpenseAllocation for expense "EXP-008" across all units has:
      | unit_id | unit_share |
      | UF-1    | 0.00       |
      | UF-2    | 150.00     |
      | UF-3    | 0.00       |

  @edge-case
  Scenario: INDIVIDUAL distribution with no target units results in zero for all
    Given expense "EXP-009" of type ORDINARIA APPROVED with cost "200.00" in group "C"
      | distribution_type | INDIVIDUAL |
      | target_unit_ids   |            |
    When I calculate liquidaciones for period "202601"
    Then the ExpenseAllocation for expense "EXP-009" across all units has:
      | unit_id | unit_share |
      | UF-1    | 0.00       |
      | UF-2    | 0.00       |
      | UF-3    | 0.00       |

  @edge-case
  Scenario: PERCENTAGE distribution is the default when no distribution_type specified
    Given expense "EXP-010" of type ORDINARIA APPROVED with cost "500.00" in group "A"
      | distribution_type |            |
    When I calculate liquidaciones for period "202601"
    Then unit "UF-1" share for "EXP-010" is "200.00"
    And unit "UF-2" share for "EXP-010" is "175.00"
    And unit "UF-3" share for "EXP-010" is "125.00"

  # ─── Extraordinary expense filtering ───
  @legal-requirement
  Scenario: PENDING_APPROVAL extraordinary expense excluded (I11, CCC Art. 2048)
    When I calculate liquidaciones for period "202601"
    Then no liquidación contains an ExpenseAllocation for expense "EXP-005"

  @legal-requirement
  Scenario: APPROVED extraordinary expense included (I12, CCC Art. 2048)
    When I calculate liquidaciones for period "202601"
    Then expense "EXP-004" appears in ExpenseAllocation for all units with positive shares

  @edge-case
  Scenario: Only ORDINARIA expenses (no extraordinarias at all)
    Given expense "EXP-004" and "EXP-005" do not exist for period "202601"
    When I calculate liquidaciones for period "202601"
    Then the sum of all unit_shares across all liquidaciones equals "2000.00"

  @edge-case
  Scenario: Zero-cost expense produces zero unit shares
    Given expense "EXP-011" of type ORDINARIA APPROVED with cost "0.00" in group "A"
    When I calculate liquidaciones for period "202601"
    Then the ExpenseAllocation for expense "EXP-011" across all units has:
      | unit_id | unit_share |
      | UF-1    | 0.00       |
      | UF-2    | 0.00       |
      | UF-3    | 0.00       |

  # ─── Percentage sum invariant across groups ───
  @edge-case
  Scenario: Unit percentage configuration validates 100% only within each group
    Given the following unidades funcionales exist:
      | unit_id    | group_A_pct | group_B_pct | group_C_pct |
      | UF-1       | 60.00       | 30.00       | 30.00       |
      | UF-2       | 40.00       | 70.00       | 70.00       |
    When I validate the unit percentage configuration
    Then group "A" percentages sum to "100.00"
    And group "B" percentages sum to "100.00"
    And group "C" percentages sum to "100.00"

  @edge-case
  Scenario: Invalid percentage sum per group is rejected
    Given the following unidades funcionales exist:
      | unit_id    | group_A_pct | group_B_pct |
      | UF-1       | 60.00       | 30.00       |
      | UF-2       | 30.00       | 50.00       |
    When I validate the unit percentage configuration
    Then group "A" validation fails because sum is "90.00" not "100.00"
    And group "B" validation fails because sum is "80.00" not "100.00"

  # ─── Percentage precision ───
  @edge-case
  Scenario: High-precision percentages (4 decimal places) are supported
    Given unit "UF-1" has group "A" percentage "33.3333"
    And unit "UF-2" has group "A" percentage "33.3333"
    And unit "UF-3" has group "A" percentage "33.3334"
    And expense "EXP-012" of type ORDINARIA APPROVED with cost "1000.00" in group "A"
    When I calculate liquidaciones for period "202601"
    Then the sum of Group A unit_shares across all units equals "1000.00"
