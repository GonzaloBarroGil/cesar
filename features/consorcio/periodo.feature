Feature: Period Lifecycle
  As an administrator of a consorcio
  I want to manage fiscal periods (open, close, archive)
  So that each fiscal month is properly tracked and locked per CCC Art. 2067(e)

  Background:
    Given a consorcio "Consorcio Las Palmas" with CUIT "30-71111111-7" and status ACTIVE
    And the consorcio has UFs summing to 100.00%
    And no OPEN period currently exists

  # ─── Period Code Format (I3) ─────────────────────────────────────────

  @happy-path
  Scenario: Open a new period with valid YYYYMM code
    When a new period "202606" is opened with:
      | start_date | 2026-06-01 |
      | end_date   | 2026-06-30 |
      | due_date   | 2026-07-10 |
    Then the period is created successfully
    And the period code is "202606"
    And the period status is OPEN
    And the period belongs to the consorcio

  @edge-case
  Scenario Outline: Period code YYYYMM format validation (I3)
    When a new period is opened with code "<code>"
    Then the result is "<outcome>"

    Examples:
      | code    | outcome  | reason                          |
      | 202601  | accepted | valid January 2026              |
      | 202612  | accepted | valid December 2026             |
      | 200001  | accepted | year 2000 boundary              |
      | 209912  | accepted | year 2099 boundary              |
      | 199912  | rejected | year before 2000                |
      | 210001  | rejected | year after 2099                 |
      | 202613  | rejected | invalid month 13                |
      | 202600  | rejected | invalid month 00                |
      | 20261   | rejected | too short (5 chars)             |
      | 2026001 | rejected | too long (7 chars)              |
      | ABCDEF  | rejected | non-numeric                     |
      |         | rejected | empty                           |

  @edge-case @legal-requirement
  Scenario: Period codes must be unique per consorcio (I3)
    Given a period "202606" already exists with status CLOSED
    When a new period "202606" is opened
    Then the operation fails
    And the error message contains "period code '202606' already exists for this consorcio"
    And the error code is "DUPLICATE_PERIOD_CODE"

  @edge-case @legal-requirement
  Scenario: Same period code in different consorcios is allowed (I3)
    Given consorcio "Consorcio Los Pinos" exists
    And that consorcio has period "202606" already
    When a new period "202606" is opened in "Consorcio Las Palmas"
    Then the period is created successfully

  @edge-case
  Scenario: Only one OPEN period per consorcio at a time
    Given the consorcio has an OPEN period "202606"
    When attempting to open another period "202607"
    Then the operation fails
    And the error message contains "only one OPEN period allowed per consorcio"
    And the error code is "MULTIPLE_OPEN_PERIODS"

  # ─── Period Lifecycle: OPEN → CLOSED (I4) ────────────────────────────

  @happy-path @legal-requirement
  Scenario: Close an open period (I4)
    Given the consorcio has an OPEN period "202606"
    When the period "202606" is closed
    Then the period status is CLOSED
    And the closed_at timestamp is set
    And a PeriodClosed domain event is emitted

  @happy-path @legal-requirement
  Scenario: Close period with expenses and liquidaciones
    Given the consorcio has an OPEN period "202606"
    And the period has recorded expenses and issued liquidaciones
    When the period "202606" is closed
    Then the period status is CLOSED
    And all liquidaciones remain unchanged

  @edge-case @legal-requirement
  Scenario: Cannot close a period that is already CLOSED (I4 - no reversing)
    Given the consorcio has a CLOSED period "202606"
    When attempting to close period "202606" again
    Then the operation fails
    And the error message contains "period is already CLOSED"
    And the error code is "INVALID_STATUS_TRANSITION"

  @edge-case @legal-requirement
  Scenario: Cannot close a period that is ARCHIVED (I4 - no reversing)
    Given the consorcio has an ARCHIVED period "202512"
    When attempting to close period "202512"
    Then the operation fails
    And the error code is "INVALID_STATUS_TRANSITION"

  @edge-case
  Scenario: Close a non-existent period
    When attempting to close period "209912"
    Then the operation fails
    And the error message contains "period not found"
    And the error code is "PERIOD_NOT_FOUND"

  # ─── Period Lifecycle: CLOSED → ARCHIVED (I4) ────────────────────────

  @happy-path @legal-requirement
  Scenario: Archive a closed period (I4)
    Given the consorcio has a CLOSED period "202512"
    When the period "202512" is archived
    Then the period status is ARCHIVED
    And a PeriodArchived domain event is emitted

  @edge-case @legal-requirement
  Scenario: Cannot archive an OPEN period (I4 - no skipping)
    Given the consorcio has an OPEN period "202606"
    When attempting to archive period "202606"
    Then the operation fails
    And the error message contains "period must be CLOSED before archiving"
    And the error code is "INVALID_STATUS_TRANSITION"

  @edge-case @legal-requirement
  Scenario: Cannot archive an already archived period
    Given the consorcio has an ARCHIVED period "202512"
    When attempting to archive period "202512" again
    Then the operation fails
    And the error code is "INVALID_STATUS_TRANSITION"

  @edge-case @legal-requirement
  Scenario: Cannot skip from OPEN → ARCHIVED directly (I4)
    Given the consorcio has an OPEN period "202606"
    When attempting to archive period "202606" without closing first
    Then the operation fails
    And the error code is "INVALID_STATUS_TRANSITION"
    And the period remains OPEN

  # ─── Archived Period Immutability (I5) ───────────────────────────────

  @edge-case @legal-requirement
  Scenario: Cannot add expenses to archived period (I5)
    Given the consorcio has an ARCHIVED period "202512"
    When attempting to record an expense in period "202512"
    Then the operation fails
    And the error message contains "archived period cannot be modified"
    And the error code is "ARCHIVED_PERIOD_IMMUTABLE"

  @edge-case @legal-requirement
  Scenario: Cannot add liquidaciones to archived period (I5)
    Given the consorcio has an ARCHIVED period "202512"
    When attempting to issue a liquidación in period "202512"
    Then the operation fails
    And the error code is "ARCHIVED_PERIOD_IMMUTABLE"

  @edge-case @legal-requirement
  Scenario: Cannot modify period dates once archived (I5)
    Given the consorcio has an ARCHIVED period "202512"
    When attempting to update due_date for period "202512"
    Then the operation fails
    And the error code is "ARCHIVED_PERIOD_IMMUTABLE"

  @edge-case @legal-requirement
  Scenario: Cannot delete an archived period (I5)
    Given the consorcio has an ARCHIVED period "202512"
    When attempting to delete period "202512"
    Then the operation fails
    And the error code is "ARCHIVED_PERIOD_IMMUTABLE"

  @edge-case @legal-requirement
  Scenario: Cannot revert archived period to CLOSED (I5)
    Given the consorcio has an ARCHIVED period "202512"
    When attempting to set period "202512" status to CLOSED
    Then the operation fails
    And the error code is "INVALID_STATUS_TRANSITION"

  # ─── Period Lifecycle: Full Happy Path ────────────────────────────────

  @happy-path @legal-requirement
  Scenario: Complete period lifecycle OPEN → CLOSED → ARCHIVED (I4)
    When a new period "202606" is opened
    Then the period status is OPEN
    When the period is closed
    Then the period status is CLOSED
    And a PeriodClosed event is emitted
    When the period is archived
    Then the period status is ARCHIVED
    And a PeriodArchived event is emitted
    And the period can no longer be modified

  @edge-case @legal-requirement
  Scenario: All valid status transitions for a period
    Given a period in status "<initial_status>"
    When transitioning to "<target_status>"
    Then the result is "<outcome>"

    Examples:
      | initial_status | target_status | outcome              |
      | OPEN           | OPEN          | rejected (idempotent)|
      | OPEN           | CLOSED        | accepted             |
      | OPEN           | ARCHIVED      | rejected (skip)      |
      | CLOSED         | OPEN          | rejected (reverse)   |
      | CLOSED         | CLOSED        | rejected (idempotent)|
      | CLOSED         | ARCHIVED      | accepted             |
      | ARCHIVED       | OPEN          | rejected (reverse)   |
      | ARCHIVED       | CLOSED        | rejected (reverse)   |
      | ARCHIVED       | ARCHIVED      | rejected (idempotent)|

  # ─── Period Dates Validation ─────────────────────────────────────────

  @happy-path
  Scenario: Period with consistent dates
    When a new period "202606" is opened with:
      | start_date | 2026-06-01 |
      | end_date   | 2026-06-30 |
      | due_date   | 2026-07-10 |
    Then the period is created successfully

  @edge-case
  Scenario: end_date before start_date
    When a new period "202606" is opened with:
      | start_date | 2026-06-30 |
      | end_date   | 2026-06-01 |
    Then the creation fails
    And the error message contains "end_date must be after start_date"

  @edge-case
  Scenario: due_date before end_date
    When a new period "202606" is opened with:
      | start_date | 2026-06-01 |
      | end_date   | 2026-06-30 |
      | due_date   | 2026-05-15 |
    Then the creation fails
    And the error message contains "due_date must be after end_date"

  @edge-case
  Scenario: Period with same start and end date (single-day period)
    When a new period is opened for a single day
    Then the creation fails
    And the error message contains "period must span at least one day"

  # ─── Period List and Query ───────────────────────────────────────────

  @happy-path
  Scenario: List periods for a consorcio
    Given the consorcio has periods "202604", "202605", "202606"
    When listing all periods for the consorcio
    Then the response contains 3 periods
    And periods are ordered by code descending

  @happy-path
  Scenario: Filter periods by status
    Given the consorcio has periods:
      | code   | status   |
      | 202604 | ARCHIVED |
      | 202605 | CLOSED   |
      | 202606 | OPEN     |
    When listing periods filtered by status CLOSED
    Then only period "202605" is returned

  # ─── Concurrent Period Access ────────────────────────────────────────

  @edge-case @performance
  Scenario: Concurrent attempts to close same period
    Given the consorcio has an OPEN period "202606"
    When two concurrent requests attempt to close period "202606"
    Then exactly one succeeds
    And the other receives a "period is already CLOSED" error
    And no duplicate events are emitted
