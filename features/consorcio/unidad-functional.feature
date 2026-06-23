Feature: Unidad Funcional Management
  As an administrator of a consorcio
  I want to configure unidades funcionales with percentages, exemptions, and owners
  So that prorrateo calculations are correct per CCC Art. 2056(f)(g)

  Background:
    Given a consorcio "Consorcio Las Palmas" with CUIT "30-71111111-7" and status ACTIVE
    And the consorcio has 4 unidades funcionales configured:
      | code   | percentage | floor | apartment |
      | 1A     | 25.00      | 1     | A         |
      | 1B     | 25.00      | 1     | B         |
      | 2A     | 25.00      | 2     | A         |
      | 2B     | 25.00      | 2     | B         |
    And the consorcio has expense groups "A" and "B"

  # ─── Percentage Validation ───────────────────────────────────────────

  @happy-path
  Scenario: UF with valid percentage
    When a unidad funcional "3A" is created with percentage 10.00
    Then the UF is created successfully
    And the percentage is 10.00

  @edge-case
  Scenario Outline: UF percentage boundary values
    When a unidad funcional "3A" is created with percentage "<pct>"
    Then the result is "<outcome>"

    Examples:
      | pct    | outcome  |
      | 0.00   | accepted |
      | 50.00  | accepted |
      | 100.00 | accepted |
      | 0.01   | accepted |
      | 99.99  | accepted |
      | 100.01 | rejected |
      | -0.01  | rejected |
      | 150.00 | rejected |

  @edge-case
  Scenario: UF percentage with more than 2 decimal places
    When a unidad funcional "3A" is created with percentage 12.345
    Then the creation fails
    And the error message contains "percentage must have at most 2 decimal places"

  # ─── Percentage Sum Invariant (I1) ───────────────────────────────────

  @happy-path @legal-requirement
  Scenario: UFs sum exactly to 100.00% on initial configuration (I1)
    Given the consorcio has no UFs configured
    When unidades funcionales are created in bulk:
      | code | percentage |
      | PB   | 20.00      |
      | 1A   | 15.00      |
      | 1B   | 15.00      |
      | 2A   | 15.00      |
      | 2B   | 15.00      |
      | 3A   | 10.00      |
      | 3B   | 10.00      |
    Then all UFs are created successfully
    And the sum of all UF percentages is exactly 100.00

  @edge-case @legal-requirement
  Scenario: Bulk UF update where percentages sum deviates from 100.00% (I1)
    Given the consorcio has UFs summing to 100.00%
    When a bulk update is attempted with:
      | code | percentage |
      | 1A   | 30.00      |
      | 1B   | 30.00      |
      | 2A   | 30.00      |
      | 2B   | 20.00      |
    Then the update fails
    And the error message contains "UF percentages must sum to exactly 100.00%"
    And the error code is "PERCENTAGE_SUM_INVARIANT_VIOLATION"
    And the sum is "<actual_sum>"

    Examples:
      | actual_sum |
      | 110.00     |

  @edge-case @legal-requirement
  Scenario: Single UF update that would break the 100.00% sum invariant
    Given the consorcio has UFs summing to 100.00%
    When UF "1A" percentage is updated from 25.00 to 30.00
    Then the update fails
    And the error message contains "UF percentages must sum to exactly 100.00%"

  @edge-case @legal-requirement
  Scenario: Adding a new UF that would cause sum to exceed 100.00%
    Given the consorcio has UFs summing to 100.00%
    When a new UF "3A" is attempted with percentage 5.00
    Then the creation fails
    And the error code is "PERCENTAGE_SUM_INVARIANT_VIOLATION"

  @edge-case @legal-requirement
  Scenario: Deleting a UF that would cause sum to drop below 100.00%
    Given the consorcio has UFs summing to 100.00%
    When attempting to delete UF "1A" (25.00%)
    Then the deletion fails
    And the error message contains "would cause percentages to not sum to 100.00%"
    And the error code is "PERCENTAGE_SUM_INVARIANT_VIOLATION"

  @edge-case @legal-requirement
  Scenario: Simultaneously add and remove UFs keeping sum at 100.00% (I1)
    Given the consorcio has UFs summing to 100.00%
    When a bulk update replaces all UFs with:
      | code | percentage |
      | PB   | 20.00      |
      | 1A   | 20.00      |
      | 1B   | 20.00      |
      | 2A   | 20.00      |
      | 2B   | 20.00      |
    Then the update succeeds
    And the sum of all UF percentages is exactly 100.00
    And the old UFs are deactivated

  @edge-case @legal-requirement
  Scenario: Floating-point edge case — sum of many small percentages (I1)
    Given the consorcio has 33 UFs
    When each UF has percentage 3.03 except one with 3.04
    Then the sum of all UF percentages is exactly 100.00
    And no rounding error is accepted

  @edge-case @legal-requirement
  Scenario: Zero active UFs is rejected
    Given the consorcio has no UFs configured
    When attempting to save the consorcio without any UFs
    Then the operation fails
    And the error message contains "at least one active UF is required"

  # ─── UfCode Validation ───────────────────────────────────────────────

  @happy-path
  Scenario: UfCode with valid format
    When a unidad funcional with code "PB 1" is created
    Then the UF is created successfully

  @edge-case
  Scenario: UfCode is empty
    When a unidad funcional with code "" is created
    Then the creation fails
    And the error message contains "UfCode cannot be empty"

  @edge-case
  Scenario: UfCode is whitespace only
    When a unidad funcional with code "   " is created
    Then the creation fails
    And the error message contains "UfCode cannot be empty"

  @edge-case
  Scenario: Duplicate UfCode within same consorcio
    Given the consorcio already has a UF with code "1A"
    When a new UF with code "1A" is created
    Then the creation fails
    And the error message contains "UfCode must be unique within the consorcio"
    And the error code is "DUPLICATE_UF_CODE"

  @happy-path
  Scenario: Same UfCode in different consorcios is allowed
    Given another consorcio "Consorcio Los Pinos" exists
    And that consorcio has a UF with code "1A"
    When a UF with code "1A" is created in the first consorcio
    Then the UF is created successfully

  # ─── UF Cannot Be Deleted with Liquidaciones (I6) ────────────────────

  @happy-path
  Scenario: Delete UF with no liquidaciones
    Given a UF "1A" with no associated liquidaciones
    When the UF is deleted
    Then the UF is removed successfully

  @edge-case @legal-requirement
  Scenario: Cannot delete UF with associated liquidaciones (I6)
    Given a UF "1A" that has liquidaciones issued in period "202601"
    When attempting to delete the UF
    Then the deletion fails
    And the error message contains "cannot delete UF with associated liquidaciones"
    And the error code is "UF_HAS_LIQUIDACIONES"

  @edge-case @legal-requirement
  Scenario: Cannot delete UF with liquidaciones from archived periods (I6)
    Given a UF "1A" that had liquidaciones in archived period "202012"
    When attempting to delete the UF
    Then the deletion fails
    And the error code is "UF_HAS_LIQUIDACIONES"

  # ─── UF Percentage Lock During Active Processing (I10) ───────────────

  @happy-path
  Scenario: Modify UF percentage when no period is processing
    Given the consorcio has no OPEN period
    When UF "1A" percentage is updated from 25.00 to 30.00
    And the sum invariant is maintained via bulk update
    Then the update succeeds

  @edge-case @legal-requirement
  Scenario: Cannot modify UF percentage when current period has started processing (I10)
    Given the consorcio has an OPEN period "202606"
    And that period has started processing (expenses recorded)
    When attempting to update UF "1A" percentage from 25.00 to 30.00
    Then the update fails
    And the error message contains "cannot modify UF percentage during active processing period"
    And the error code is "UF_PERCENTAGE_LOCKED"

  @edge-case @legal-requirement
  Scenario: Cannot modify UF percentage when period is OPEN even without expenses (I10)
    Given the consorcio has an OPEN period "202606"
    And the period has no expenses yet
    When attempting to update UF "1A" percentage from 25.00 to 30.00
    Then the update fails
    And the error code is "UF_PERCENTAGE_LOCKED"

  @edge-case
  Scenario: Can still update UF non-percentage fields during active period
    Given the consorcio has an OPEN period "202606" with expenses
    When UF "1A" apartment name is updated to "A-BIS"
    Then the update succeeds
    And the percentage remains unchanged

  # ─── UF Exemptions with Expense Groups (I9) ──────────────────────────

  @happy-path
  Scenario: Add valid exemption for a defined expense group
    When an exemption is added to UF "1A":
      | expense_group | A                             |
      | reason        | Not applicable to unit        |
    Then the exemption is saved successfully
    And UF "1A" shows expense_group "A" as exempt

  @edge-case @legal-requirement
  Scenario: Exemption expense_group must match consorcio-defined groups (I9)
    When an exemption is added to UF "1A" with expense_group "C"
    Then the operation fails
    And the error message contains "expense_group 'C' is not defined at consorcio level"
    And the error code is "INVALID_EXPENSE_GROUP"

  @edge-case
  Scenario: Exemption for undefined expense_group is rejected (I9)
    When an exemption is added to UF "1A" with expense_group "EXTRA"
    Then the operation fails
    And the error code is "INVALID_EXPENSE_GROUP"

  @happy-path
  Scenario: Remove exemption from a UF
    Given UF "1A" has an exemption for expense_group "A"
    When the exemption for expense_group "A" is removed from UF "1A"
    Then UF "1A" no longer shows expense_group "A" as exempt

  @happy-path
  Scenario: Multiple exemptions on a single UF
    Given the consorcio has expense groups "A", "B", and "C"
    When UF "1A" is configured with exemptions:
      | expense_group | reason                    |
      | A             | Planta baja sin ascensor  |
      | B             | Eximido por reglamento    |
    Then both exemptions are saved
    And UF "1A" has 2 active exemptions

  @edge-case
  Scenario: Duplicate exemption for same expense_group
    Given UF "1A" already has exemption for expense_group "A"
    When another exemption for expense_group "A" is added
    Then the operation fails
    And the error message contains "exemption for expense_group 'A' already exists"

  @happy-path
  Scenario: Exemption reason is required
    Given UF "1A"
    When an exemption is added for expense_group "A" with an empty reason
    Then the operation fails
    And the error message contains "exemption reason cannot be empty"

  # ─── UF Status Transitions ───────────────────────────────────────────

  @happy-path
  Scenario: Deactivate an active UF
    Given UF "1A" is ACTIVE
    When the UF status is updated to INACTIVE
    Then the UF status is INACTIVE

  @edge-case
  Scenario: Deactivating UF causes percentage sum to drop (must not check temporarily)
    Given UFs "1A" (25.00%), "1B" (25.00%), "2A" (25.00%), "2B" (25.00%) summing to 100.00%
    When UF "1A" status is set to INACTIVE
    Then the UF status is INACTIVE
    And the consorcio now has 3 active UFs summing to 75.00%
    And no error is raised (deactivation does not trigger sum invariant)

  @edge-case
  Scenario: Reactivating UF does not trigger sum invariant if already at 100.00%
    Given the consorcio has 3 active UFs summing to 100.00%
    And UF "1A" is INACTIVE with percentage 0.00
    When UF "1A" is reactivated with percentage 25.00
    Then the activation fails
    And the error code is "PERCENTAGE_SUM_INVARIANT_VIOLATION"

  # ─── Owner/Tenant Assignment ─────────────────────────────────────────

  @happy-path
  Scenario: Assign owner to UF
    Given a propietario "Juan Pérez" with tax_id "CUIL-20-12345678-9"
    When UF "1A" current_owner is set to "Juan Pérez"
    Then UF "1A" shows current_owner as "Juan Pérez"

  @happy-path
  Scenario: Assign tenant to UF
    Given a propietario "María García" registered as inquilina
    When UF "1A" current_tenant is set to "María García"
    Then UF "1A" shows current_tenant as "María García"
    And the current_owner is unchanged

  @happy-path
  Scenario: Update UF owner (ownership change)
    Given UF "1A" is owned by "Juan Pérez"
    And a new propietario "Carlos López" exists
    When UF "1A" current_owner is updated to "Carlos López"
    Then UF "1A" shows current_owner as "Carlos López"
    And "Juan Pérez" is no longer associated with UF "1A"

  @edge-case
  Scenario: Assign owner that does not exist
    When UF "1A" current_owner is set to a non-existent propietario_id
    Then the operation fails
    And the error message contains "propietario not found"

  @edge-case
  Scenario: Tenant cannot be the same as owner
    Given UF "1A" current_owner is "Juan Pérez"
    When UF "1A" current_tenant is set to the same propietario "Juan Pérez"
    Then the operation fails
    And the error code is "TENANT_IS_OWNER"

  # ─── Bulk Configuration (Reglamento de Copropiedad Import) ───────────

  @happy-path @legal-requirement
  Scenario: Bulk import UF configuration from Reglamento data (CCC Art. 2056(f)(g))
    Given a new consorcio "Consorcio Torre Norte" with no UFs
    When UFs are configured in bulk from Reglamento data:
      | code   | percentage | floor | apartment |
      | PB     | 15.00      | 0     | Loc 1     |
      | 1A     | 15.00      | 1     | A         |
      | 1B     | 15.00      | 1     | B         |
      | 2A     | 14.00      | 2     | A         |
      | 2B     | 14.00      | 2     | B         |
      | 3A     | 14.00      | 3     | A         |
      | 3B     | 13.00      | 3     | B         |
    Then all 7 UFs are created
    And the total percentage sum is exactly 100.00
    And each UF is ACTIVE

  @edge-case
  Scenario: Bulk import with invalid data rolls back entirely
    Given a new consorcio with no UFs
    When UFs are configured in bulk with one invalid UF:
      | code   | percentage |
      | 1A     | 50.00      |
      | 1B     | 50.00      |
      | 1C     | 5.00       |
    Then the entire operation fails
    And no UFs are persisted
    And the consorcio still has zero UFs
