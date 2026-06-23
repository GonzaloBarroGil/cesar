Feature: Expense Audit Trail and Immutability (Principle P3)
  As a system auditor
  I want all expense modifications to create immutable versioned records with cryptographic hash chains
  So that every financial change is traceable and tamper-evident

  Background:
    Given a consorcio "CONS-001" exists with CUIT "30-12345678-9"
    And the consorcio has period "202601" with status OPEN
    And the consorcio has period "202512" with status CLOSED
    And a category "Servicios Públicos" exists with id "CAT-001"
    And a concept "Luz" exists with id "CON-001" in group "SERVICIOS"
    And a provider "EDENOR S.A." exists with id "PROV-001" and CUIT "30-54678219-2"
    Given I am authenticated as user "admin" with role ADMIN

  # ──────────────────────────────────────────────
  # I13: Append-only — update creates new version with hash chain
  # ──────────────────────────────────────────────

  @legal-requirement @happy-path
  Scenario: First creation produces version 0 with genesis hash
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value           |
      | period_code  | 202601          |
      | category_id  | CAT-001         |
      | concept_id   | CON-001         |
      | item         | Original item   |
      | term         | 1               |
      | total_terms  | 1               |
      | provider_id  | PROV-001        |
      | cost         | 10000.00        |
      | expense_type | ORDINARIA       |
    Then the response status is 201
    And the expense has:
      | field   | value |
      | version | 0     |
    And the hash is 64 hexadecimal characters
    And the hash is computed as SHA-256("GENESIS" + version 0 expense data)

  @legal-requirement @happy-path
  Scenario: Update creates version 1 with hash chain SHA-256(prev_hash + new_data)
    Given an expense "EXP-001" exists with:
      | field        | value          |
      | period_code  | 202601         |
      | cost         | 10000.00       |
      | item         | Original item  |
      | version      | 0              |
      | hash         | "abc123..."    |
    When I PUT /api/v1/consorcios/CONS-001/expenses/EXP-001 with:
      | field | value         |
      | cost  | 15000.00      |
      | item  | Updated item  |
    Then the response status is 200
    And a new version row is created with:
      | field   | value         |
      | version | 1             |
      | cost    | 15000.00      |
      | item    | Updated item  |
    And version 1 hash equals SHA-256(hash_of_version_0 + version_1_data)

  @legal-requirement
  Scenario: Multiple sequential updates produce correct hash chain
    Given an expense "EXP-002" exists with version 0 and hash "h0"
    When I update expense "EXP-002" changing cost to 20000.00
    Then version 1 is created with hash "h1" where h1 = SHA-256("h0" + version_1_data)
    When I update expense "EXP-002" changing item to "Third update"
    Then version 2 is created with hash "h2" where h2 = SHA-256("h1" + version_2_data)
    When I update expense "EXP-002" changing cost to 30000.00
    Then version 3 is created with hash "h3" where h3 = SHA-256("h2" + version_3_data)

  @legal-requirement
  Scenario: All versions are retained in the database
    Given an expense "EXP-003" exists with 5 versions (0 through 4)
    When I retrieve the expense version history
    Then exactly 5 version rows are returned
    And each version has a unique hash
    And each version hash differs from all others

  # ──────────────────────────────────────────────
  # Hash chain integrity verification
  # ──────────────────────────────────────────────

  @edge-case @legal-requirement
  Scenario: Verify hash chain is continuous from genesis to latest
    Given an expense "EXP-004" exists with versions 0, 1, 2, 3
    When the system verifies the hash chain for expense "EXP-004"
    Then the hash chain is valid from genesis to version 3
    And each version.hash equals SHA-256(prev_version.hash + version.data)

  @edge-case @legal-requirement
  Scenario: Tampered hash is detected on verification
    Given an expense "EXP-005" exists with versions 0, 1, 2
    But version 1's hash has been manually altered
    When the system verifies the hash chain for expense "EXP-005"
    Then the verification fails at version 2
    And the error is "Hash chain broken at version 2: expected X but stored hash is Y"
    And a security alert is logged

  @edge-case @legal-requirement
  Scenario: Version numbers are monotonically increasing without gaps
    Given an expense "EXP-006" exists with versions 0, 1, 2, 3
    When I retrieve the expense version history
    Then the versions are ordered as: 0, 1, 2, 3
    And there are no gaps in version numbers

  @edge-case @legal-requirement
  Scenario: Hash chain is per-expense, not global
    Given expense "EXP-007" has version 0 with hash "h7a"
    And expense "EXP-008" has version 0 with hash "h8a"
    When I update expense "EXP-007"
    Then expense "EXP-007" version 1 hash depends on "h7a"
    And expense "EXP-008" hash chain is unchanged

  # ──────────────────────────────────────────────
  # I14: Logical deletion only — tombstone = true
  # ──────────────────────────────────────────────

  @legal-requirement
  Scenario: Deleting an expense sets tombstone, does not remove row
    Given an expense "EXP-009" exists with version 0
    When I DELETE /api/v1/consorcios/CONS-001/expenses/EXP-009
    Then the response status is 200
    And the expense row still exists in the database
    And the expense has tombstone "true"
    And the expense version is incremented to 1
    And a new hash is computed for the tombstone version

  @legal-requirement
  Scenario: Tombstoned expense hash chain includes the tombstone event
    Given an expense "EXP-010" exists with versions 0, 1
    When I DELETE /api/v1/consorcios/CONS-001/expenses/EXP-010
    Then version 2 is created with tombstone true
    And version 2 hash equals SHA-256(version_1_hash + tombstone_data)
    And the hash chain remains valid for all three versions

  @legal-requirement
  Scenario: No physical DELETE ever occurs on expense rows
    Given an expense "EXP-011" exists
    And the database has a trigger preventing physical DELETE on expense table
    When a direct SQL DELETE is attempted on expense "EXP-011"
    Then the DELETE is rejected by the database
    And the expense row still exists

  # ──────────────────────────────────────────────
  # I2 reinforced: Immutability for CLOSED/ARCHIVED
  # ──────────────────────────────────────────────

  @legal-requirement
  Scenario: CLOSED period expenses have immutable version history
    Given an expense "EXP-CLS-001" exists for period "202512" with status CLOSED
    And the expense has versions 0 and 1
    When I attempt to create a new version of expense "EXP-CLS-001"
    Then the response status is 409
    And no new version row is created

  @legal-requirement
  Scenario: ARCHIVED period expenses have immutable version history
    Given an expense "EXP-ARC-001" exists for period "202411" with status ARCHIVED
    And the expense has versions 0, 1, 2
    When I attempt to create a new version of expense "EXP-ARC-001"
    Then the response status is 409
    And no new version row is created

  # ──────────────────────────────────────────────
  # Domain events on mutation
  # ──────────────────────────────────────────────

  @legal-requirement
  Scenario: Expense creation emits ExpenseCreated event
    When I POST /api/v1/consorcios/CONS-001/expenses with:
      | field        | value           |
      | period_code  | 202601          |
      | category_id  | CAT-001         |
      | concept_id   | CON-001         |
      | item         | Event test      |
      | term         | 1               |
      | total_terms  | 1               |
      | provider_id  | PROV-001        |
      | cost         | 7500.00         |
      | expense_type | ORDINARIA       |
    Then the domain event "ExpenseCreated" is emitted with cost "7500.00"

  @legal-requirement
  Scenario: Expense update emits ExpenseUpdated event
    Given an expense "EXP-012" exists with version 0
    When I PUT /api/v1/consorcios/CONS-001/expenses/EXP-012 with:
      | field | value       |
      | cost  | 8500.00     |
    Then the domain event "ExpenseUpdated" is emitted with:
      | field             | value    |
      | expense_id        | EXP-012  |
      | previous_version  | 0        |
      | new_version       | 1        |

  @legal-requirement
  Scenario: Expense tombstone emits ExpenseTombstoned event
    Given an expense "EXP-013" exists with version 2
    When I DELETE /api/v1/consorcios/CONS-001/expenses/EXP-013
    Then the domain event "ExpenseTombstoned" is emitted with:
      | field      | value    |
      | expense_id | EXP-013  |
      | version    | 3        |

  # ──────────────────────────────────────────────
  # Concurrent modification and idempotency (P4)
  # ──────────────────────────────────────────────

  @edge-case @performance
  Scenario: Idempotent update with same idempotency key returns stored result
    Given an expense "EXP-014" exists with version 0
    When I PUT /api/v1/consorcios/CONS-001/expenses/EXP-014 with idempotency key "IDEM-001" and cost "20000.00"
    Then version 1 is created
    When I PUT /api/v1/consorcios/CONS-001/expenses/EXP-014 again with idempotency key "IDEM-001" and cost "20000.00"
    Then the response is identical to the first response
    And only one new version was created (version count is still 2: versions 0 and 1)

  @edge-case
  Scenario: Concurrent update with different idempotency keys creates unique versions
    Given an expense "EXP-015" exists with version 0
    When I PUT /api/v1/consorcios/CONS-001/expenses/EXP-015 with idempotency key "IDEM-A" and cost "10000.00"
    Then version 1 is created
    When I PUT /api/v1/consorcios/CONS-001/expenses/EXP-015 with idempotency key "IDEM-B" and cost "12000.00"
    Then version 2 is created
    And the expense now has 3 versions (0, 1, 2)
