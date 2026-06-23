Feature: Income/Output Filtering, Summaries, and Migration
  As a consorcio administrator
  I want to filter entries, view financial summaries, and track migration status
  So that I can analyze cash flows and prepare for Phase 2 module migration

  Background:
    Given a consorcio "Torres del Parque" exists
    And the consorcio has a period "202603" with start_date "2026-03-01" and end_date "2026-03-31" and status OPEN
    And the consorcio has a period "202602" with start_date "2026-02-01" and end_date "2026-02-28" and status CLOSED
    And the consorcio has a period "202601" with start_date "2026-01-01" and end_date "2026-01-31" and status CLOSED
    And the following income-output entries exist in consorcio "Torres del Parque":
      | entry_id     | direction | sub_type                | period_code | date       | amount    | status   |
      | IO-FILT-001  | INCOME    | INCOME_RENT             | 202603      | 2026-03-10 | 15000.00  | ACTIVE   |
      | IO-FILT-002  | INCOME    | INCOME_ON_DEMAND_SERVICE| 202603      | 2026-03-15 | 2500.00   | ACTIVE   |
      | IO-FILT-003  | INCOME    | INCOME_INSURANCE        | 202603      | 2026-03-20 | 12000.00  | ACTIVE   |
      | IO-FILT-004  | INCOME    | INCOME_OTHER            | 202603      | 2026-03-22 | 8000.00   | ACTIVE   |
      | IO-FILT-005  | OUTPUT    | OUTPUT_SALARY_TEMP      | 202603      | 2026-03-28 | 85000.00  | ACTIVE   |
      | IO-FILT-006  | OUTPUT    | OUTPUT_INVESTMENT_TEMP  | 202603      | 2026-03-10 | 200000.00 | ACTIVE   |
      | IO-FILT-007  | OUTPUT    | OUTPUT_LEGAL_TEMP       | 202603      | 2026-03-12 | 45000.00  | ACTIVE   |
      | IO-FILT-008  | OUTPUT    | OUTPUT_OTHER            | 202603      | 2026-03-25 | 3500.00   | ACTIVE   |
      | IO-FILT-009  | INCOME    | INCOME_OTHER            | 202603      | 2026-03-30 | 5000.00   | CANCELLED|
      | IO-FILT-010  | INCOME    | INCOME_RENT             | 202602      | 2026-02-15 | 12000.00  | ACTIVE   |
      | IO-FILT-011  | OUTPUT    | OUTPUT_SALARY_TEMP      | 202602      | 2026-02-28 | 80000.00  | ACTIVE   |
      | IO-FILT-012  | INCOME    | INCOME_RENT             | 202601      | 2026-01-15 | 10000.00  | ACTIVE   |
      | IO-FILT-013  | OUTPUT    | OUTPUT_OTHER            | 202601      | 2026-01-20 | 3000.00   | CANCELLED|
    And an authenticated user "admin" with role ADMIN exists

  # ========================================================================
  # Filter by direction
  # ========================================================================

  @happy-path
  Scenario: List all INCOME entries across all periods
    When the entries are listed with filter direction=INCOME
    Then the results contain 5 active entries
    And every result has direction INCOME
    And the results include entries IO-FILT-001, IO-FILT-002, IO-FILT-003, IO-FILT-004, IO-FILT-010

  @happy-path
  Scenario: List all OUTPUT entries across all periods
    When the entries are listed with filter direction=OUTPUT
    Then the results contain 4 active entries
    And every result has direction OUTPUT
    And the results include entries IO-FILT-005, IO-FILT-006, IO-FILT-007, IO-FILT-008

  @edge-case
  Scenario: List entries with no direction filter returns all active entries
    When the entries are listed with no direction filter
    Then the results contain 9 active entries
    And the results include both INCOME and OUTPUT entries

  # ========================================================================
  # Filter by sub_type
  # ========================================================================

  @happy-path
  Scenario: List entries filtered by specific sub_type
    When the entries are listed with filter sub_type=INCOME_RENT
    Then the results include entries IO-FILT-001 and IO-FILT-010
    And every result has sub_type INCOME_RENT

  @happy-path
  Scenario: List entries filtered by temporary output sub_type
    When the entries are listed with filter sub_type=OUTPUT_SALARY_TEMP
    Then the results include entry IO-FILT-005 and IO-FILT-011
    And every result has sub_type OUTPUT_SALARY_TEMP

  @edge-case
  Scenario: Filter by sub_type returns empty when no matches
    When the entries are listed with filter sub_type=INCOME_RENT
    And the filter period_code=202999
    Then the results are empty

  # ========================================================================
  # Filter by period
  # ========================================================================

  @happy-path
  Scenario: List entries for a specific period
    When the entries are listed with filter period_code=202603
    Then the results contain exactly the entries for period 202603
    And the results include entries IO-FILT-001 through IO-FILT-008 (all active)
    And the results do NOT include entries from other periods

  @happy-path
  Scenario: List entries for multiple periods
    When the entries are listed with filter period_code in [202603, 202602]
    Then the results include entries from both 202603 and 202602
    And the results do NOT include entries from 202601

  @edge-case
  Scenario: Filter by non-existent period returns empty
    When the entries are listed with filter period_code=202500
    Then the results are empty

  # ========================================================================
  # Filter by date range
  # ========================================================================

  @happy-path
  Scenario: List entries within a date range
    When the entries are listed with filter date_from=2026-03-10 and date_to=2026-03-20
    Then the results include entries with dates on or between 2026-03-10 and 2026-03-20
    And the results include IO-FILT-001, IO-FILT-002, IO-FILT-006, IO-FILT-007

  @edge-case
  Scenario: List entries with date_from only
    When the entries are listed with filter date_from=2026-03-25
    Then the results include entries with date on or after 2026-03-25
    And the results include IO-FILT-005, IO-FILT-008

  @edge-case
  Scenario: List entries with date_to only
    When the entries are listed with filter date_to=2026-03-10
    Then the results include entries with date on or before 2026-03-10
    And the results include IO-FILT-001, IO-FILT-006

  @edge-case
  Scenario: Date range with no matching entries returns empty
    When the entries are listed with filter date_from=2026-03-01 and date_to=2026-03-05
    Then the results are empty

  @edge-case
  Scenario: date_from after date_to is rejected
    When the entries are listed with filter date_from=2026-03-20 and date_to=2026-03-10
    Then the query fails with validation error "date_from must be on or before date_to"

  # ========================================================================
  # Combined filters
  # ========================================================================

  @happy-path
  Scenario: Combine direction + period + sub_type filters
    When the entries are listed with filters:
      | field       | value              |
      | direction   | OUTPUT             |
      | period_code | 202603             |
      | sub_type    | OUTPUT_SALARY_TEMP |
    Then the results contain exactly entry IO-FILT-005
    And the results total count is 1

  @happy-path
  Scenario: Combine direction + date range
    When the entries are listed with filters:
      | field       | value              |
      | direction   | INCOME             |
      | date_from   | 2026-03-15         |
      | date_to     | 2026-03-25         |
    Then the results include IO-FILT-002, IO-FILT-003, IO-FILT-004
    And every result has direction INCOME

  # ========================================================================
  # Filter by status
  # ========================================================================

  @edge-case
  Scenario: Include CANCELLED entries when explicitly filtered
    When the entries are listed with filter status=CANCELLED
    Then the results include entry IO-FILT-009 and IO-FILT-013
    And every result has status CANCELLED

  @happy-path
  Scenario: Default filter excludes CANCELLED entries
    When the entries are listed with filter status=ACTIVE
    Then the results contain only ACTIVE entries
    And the results exclude IO-FILT-009 and IO-FILT-013

  # ========================================================================
  # Financial summary: total_income, total_output, net_flow per period
  # ========================================================================

  @happy-path @invariant-i7 @invariant-i8
  Scenario: Calculate financial summary for a single period
    When the financial summary is calculated for period "202603"
    Then the summary contains:
      | field         | value      |
      | total_income  | 37500.00   |
      | total_output  | 333500.00  |
      | net_flow      | -296000.00 |
    And total_income equals sum of all ACTIVE INCOME entries in period
    And total_output equals sum of all ACTIVE OUTPUT entries in period

  @invariant-i7 @invariant-i8
  Scenario: Financial summary excludes CANCELLED entries
    Given the cancelled entry IO-FILT-009 has amount 5000.00 and direction INCOME in period "202603"
    When the financial summary is calculated for period "202603"
    Then total_income does NOT include the 5000.00 from IO-FILT-009

    Given the cancelled entry IO-FILT-013 has amount 3000.00 and direction OUTPUT in period "202601"
    When the financial summary is calculated for period "202601"
    Then total_output does NOT include the 3000.00 from IO-FILT-013

  @edge-case
  Scenario: Financial summary for period with no entries
    Given a period "202604" with no income-output entries
    When the financial summary is calculated for period "202604"
    Then the summary contains:
      | field         | value   |
      | total_income  | 0.00    |
      | total_output  | 0.00    |
      | net_flow      | 0.00    |

  @edge-case
  Scenario: Financial summary with only INCOME entries
    Given a period "202605" with start_date "2026-05-01" and end_date "2026-05-31" and status OPEN
    And the following income-output entries exist in consorcio "Torres del Parque":
      | entry_id     | direction | sub_type       | period_code | date       | amount   | status |
      | IO-SUM-ONLY  | INCOME    | INCOME_RENT    | 202605      | 2026-05-10 | 10000.00 | ACTIVE |
      | IO-SUM-ONLY2 | INCOME    | INCOME_OTHER   | 202605      | 2026-05-20 | 5000.00  | ACTIVE |
    When the financial summary is calculated for period "202605"
    Then the summary contains:
      | field         | value   |
      | total_income  | 15000.00|
      | total_output  | 0.00    |
      | net_flow      | 15000.00|

  @edge-case
  Scenario: Financial summary with only OUTPUT entries
    Given a period "202606" with start_date "2026-06-01" and end_date "2026-06-30" and status OPEN
    And the following income-output entries exist in consorcio "Torres del Parque":
      | entry_id     | direction | sub_type            | period_code | date       | amount   | status |
      | IO-SUM-OUT1  | OUTPUT    | OUTPUT_SALARY_TEMP  | 202606      | 2026-06-28 | 80000.00 | ACTIVE |
      | IO-SUM-OUT2  | OUTPUT    | OUTPUT_OTHER        | 202606      | 2026-06-15 | 5000.00  | ACTIVE |
    When the financial summary is calculated for period "202606"
    Then the summary contains:
      | field         | value   |
      | total_income  | 0.00    |
      | total_output  | 85000.00|
      | net_flow      | -85000.00|

  # ========================================================================
  # Cross-period balance: opening_balance + net_flow = closing_balance
  # ========================================================================

  @happy-path
  Scenario: Cross-period balance cascade across three periods
    Given the financial summary for period "202601" shows:
      | field         | value   |
      | total_income  | 10000.00|
      | total_output  | 0.00    |
      | net_flow      | 10000.00|
    And the financial summary for period "202602" shows:
      | field         | value    |
      | total_income  | 12000.00 |
      | total_output  | 80000.00 |
      | net_flow      | -68000.00|
    And the financial summary for period "202603" shows:
      | field         | value     |
      | total_income  | 37500.00  |
      | total_output  | 333500.00 |
      | net_flow      | -296000.00|
    When the cross-period balance is calculated from 202601 to 202603
    Then for period "202601":
      | field            | value    |
      | opening_balance  | 0.00     |
      | net_flow         | 10000.00 |
      | closing_balance  | 10000.00 |
    And for period "202602":
      | field            | value     |
      | opening_balance  | 10000.00  |
      | net_flow         | -68000.00 |
      | closing_balance  | -58000.00 |
    And for period "202603":
      | field            | value      |
      | opening_balance  | -58000.00  |
      | net_flow         | -296000.00 |
      | closing_balance  | -354000.00 |

  @edge-case
  Scenario: Cross-period balance for single period starts at zero
    Given the financial summary for period "202601" shows net_flow of 10000.00
    When the cross-period balance is calculated for period "202601" only
    Then opening_balance is 0.00
    And closing_balance equals net_flow

  @edge-case
  Scenario: Cross-period balance with break in period sequence uses last known
    Given period "202600" has no data
    And the financial summary for period "202601" shows net_flow of 10000.00
    When the cross-period balance is calculated from 202601 to 202603
    Then the opening_balance for period "202601" is 0.00
    And subsequent periods cascade correctly

  @edge-case
  Scenario: Net flow of zero means closing equals opening
    Given period "202604" has no income-output entries (net_flow of 0.00)
    And the prior closing_balance is 10000.00
    When the cross-period balance is calculated including period "202604"
    Then closing_balance for period "202604" is 10000.00

  # ========================================================================
  # Migration tags: auto-applied for temporary outputs
  # ========================================================================

  @migration
  Scenario: OUTPUT_SALARY_TEMP entries carry MIGRATE_TO_SALARY_MODULE tag
    Given an active entry IO-FILT-005 with sub_type OUTPUT_SALARY_TEMP
    When the entry tags are inspected
    Then the tags include "MIGRATE_TO_SALARY_MODULE"

  @migration
  Scenario: OUTPUT_INVESTMENT_TEMP entries carry MIGRATE_TO_INVESTMENT_MODULE tag
    Given an active entry IO-FILT-006 with sub_type OUTPUT_INVESTMENT_TEMP
    When the entry tags are inspected
    Then the tags include "MIGRATE_TO_INVESTMENT_MODULE"

  @migration
  Scenario: OUTPUT_LEGAL_TEMP entries carry MIGRATE_TO_LEGAL_MODULE tag
    Given an active entry IO-FILT-007 with sub_type OUTPUT_LEGAL_TEMP
    When the entry tags are inspected
    Then the tags include "MIGRATE_TO_LEGAL_MODULE"

  @migration
  Scenario: INCOME entries never receive migration tags
    Given an active entry IO-FILT-001 with sub_type INCOME_RENT
    When the entry tags are inspected
    Then the tags do NOT include any migration tag

  # ========================================================================
  # Migration tag filtering
  # ========================================================================

  @migration
  Scenario: List all entries tagged for Phase 2 migration
    When the entries are listed with filter tags contains "MIGRATE"
    Then the results include entries IO-FILT-005, IO-FILT-006, IO-FILT-007
    And the results do NOT include non-temporary entries

  @migration
  Scenario: List entries tagged for specific Phase 2 module
    When the entries are listed with filter tags= "MIGRATE_TO_SALARY_MODULE"
    Then the results contain only OUTPUT_SALARY_TEMP entries
    And the results include entry IO-FILT-005

  @migration
  Scenario: List entries not yet migrated
    When the entries are listed with filter tags does NOT contain "MIGRATED"
    Then the results include entries with "MIGRATE_TO_*" tags
    And the results do NOT include entries already marked as "MIGRATED"

  # ========================================================================
  # Phase 2 migration path: OUTPUT_SALARY_TEMP → salary module
  # ========================================================================

  @migration @phase-2
  Scenario: OUTPUT_SALARY_TEMP maps to salary.salary_records
    Given an active entry IO-FILT-005 in period "202603" with:
      | field       | value              |
      | sub_type    | OUTPUT_SALARY_TEMP |
      | amount      | 85000.00           |
      | date        | 2026-03-28         |
    When the entry is migrated to the salary module
    Then a salary_record is created with:
      | field       | value                    |
      | period_code | 202603                   |
      | tax_period  | 202603                   |
      | asset       | 85000.00                 |
    And the original entry IO-FILT-005 is tagged with "MIGRATED"
    And the original entry is excluded from financial summaries

  @migration @phase-2
  Scenario: OUTPUT_INVESTMENT_TEMP maps to investment.investments
    Given an active entry IO-FILT-006 in period "202603" with:
      | field       | value                   |
      | sub_type    | OUTPUT_INVESTMENT_TEMP  |
      | amount      | 200000.00               |
      | date        | 2026-03-10              |
    When the entry is migrated to the investment module
    Then an investment record is created with:
      | field          | value            |
      | period_code    | 202603           |
      | placement_date | 2026-03-10       |
      | principal      | 200000.00        |
    And the original entry IO-FILT-006 is tagged with "MIGRATED"

  @migration @phase-2
  Scenario: OUTPUT_LEGAL_TEMP maps to legal.legal_cases
    Given an active entry IO-FILT-007 in period "202603" with:
      | field       | value              |
      | sub_type    | OUTPUT_LEGAL_TEMP  |
      | amount      | 45000.00           |
      | date        | 2026-03-12         |
    When the entry is migrated to the legal module
    Then a legal case expense record is created with:
      | field        | value            |
      | period_code  | 202603           |
      | expense_date | 2026-03-12       |
      | amount       | 45000.00         |
    And the original entry IO-FILT-007 is tagged with "MIGRATED"

  @migration @phase-2
  Scenario: Migrated entries are excluded from financial summaries
    Given entry IO-FILT-005 has been migrated and tagged "MIGRATED"
    When the financial summary is calculated for period "202603"
    Then total_output does NOT include the 85000.00 from IO-FILT-005
    And the net_flow is adjusted accordingly

  @migration @phase-2
  Scenario: Migration preserves audit trail through tags
    Given entry IO-FILT-005 has tags ["MIGRATE_TO_SALARY_MODULE"]
    When the entry is migrated to the salary module
    Then the entry tags become ["MIGRATE_TO_SALARY_MODULE", "MIGRATED"]
    And both the original migration intent and completion status are preserved

  @migration @phase-2
  Scenario: Cannot migrate an already migrated entry
    Given entry IO-FILT-005 has been migrated and tagged "MIGRATED"
    When the entry is attempted to be migrated again
    Then the migration fails with error "entry already migrated"

  # ========================================================================
  # Prorrateo-style allocation tracking (for rent incomes)
  # ========================================================================

  @legal-requirement
  Scenario: INCOME_RENT can be prorated to unidades funcionales
    Given an active income entry "IO-RENT-PROR" in period "202603" with:
      | field       | value        |
      | direction   | INCOME       |
      | sub_type    | INCOME_RENT  |
      | amount      | 30000.00     |
    When the rent income is allocated to unidades funcionales
    Then the allocation distribution sums to 30000.00
    And each unidad funcional share is proportional to its percentage
