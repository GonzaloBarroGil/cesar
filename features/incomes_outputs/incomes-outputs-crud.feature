Feature: Income/Output CRUD Operations
  As a consorcio administrator
  I want to record and manage income and output entries
  So that all non-expense cash movements are tracked with audit trail

  Background:
    Given a consorcio "Torres del Parque" exists
    And the consorcio has a period "202603" with start_date "2026-03-01" and end_date "2026-03-31" and status OPEN
    And the consorcio has a period "202602" with start_date "2026-02-01" and end_date "2026-02-28" and status CLOSED
    And the consorcio has a period "202601" with start_date "2026-01-01" and end_date "2026-01-31" and status ARCHIVED
    And an authenticated user "admin" with role ADMIN exists

  # ========================================================================
  # I1: amount MUST be > 0.00; sign is determined by direction
  # ========================================================================

  @happy-path @invariant-i1
  Scenario: Create an INCOME entry with positive amount
    Given a valid idempotency key "io-create-001"
    When an income entry is created for consorcio "Torres del Parque" with:
      | field       | value                  |
      | period_code | 202603                 |
      | direction   | INCOME                 |
      | sub_type    | INCOME_RENT            |
      | date        | 2026-03-15             |
      | amount      | 15000.00               |
      | description | Alquiler SUM marzo     |
    Then the entry is created with status ACTIVE
    And the entry version is 1
    And the entry has a non-empty hash

  @happy-path @invariant-i1
  Scenario: Create an OUTPUT entry with positive amount
    Given a valid idempotency key "io-create-002"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value                  |
      | period_code | 202603                 |
      | direction   | OUTPUT                 |
      | sub_type    | OUTPUT_SALARY_TEMP     |
      | date        | 2026-03-28             |
      | amount      | 85000.00               |
      | description | Sueldo encargado marzo |
    Then the entry is created with status ACTIVE
    And the entry version is 1
    And the entry has a non-empty hash

  @edge-case @invariant-i1
  Scenario: Reject entry with zero amount
    Given a valid idempotency key "io-create-zero"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 202603             |
      | direction   | INCOME             |
      | sub_type    | INCOME_OTHER       |
      | date        | 2026-03-10         |
      | amount      | 0.00               |
      | description | Zero amount entry  |
    Then the creation fails with validation error "amount must be greater than zero"

  @edge-case @invariant-i1
  Scenario: Reject entry with negative amount
    Given a valid idempotency key "io-create-neg"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value                  |
      | period_code | 202603                 |
      | direction   | INCOME                 |
      | sub_type    | INCOME_OTHER           |
      | date        | 2026-03-10             |
      | amount      | -5000.00               |
      | description | Negative amount entry  |
    Then the creation fails with validation error "amount must be greater than zero"

  @edge-case @invariant-i1
  Scenario: Amount sign is determined by direction in domain
    Given an income-output domain entity is constructed with:
      | field       | value        |
      | direction   | INCOME       |
      | amount      | 5000.00      |
    When the entity is evaluated for financial impact
    Then the effective amount for INCOME is +5000.00

    Given an income-output domain entity is constructed with:
      | field       | value        |
      | direction   | OUTPUT       |
      | amount      | 5000.00      |
    When the entity is evaluated for financial impact
    Then the effective amount for OUTPUT is -5000.00

  # ========================================================================
  # I2: INCOME_RENT must be linked to invoice if renter requires Factura A (RI)
  # ========================================================================

  @legal-requirement @invariant-i2
  Scenario: INCOME_RENT with Factura A requires invoice link
    Given a renter "Empresa SA" with tax condition "RI" (Responsable Inscripto) exists
    And a Factura A invoice "FAC-001" exists in consorcio "Torres del Parque"
    Given a valid idempotency key "io-create-rent-a"
    When an income entry is created for consorcio "Torres del Parque" with:
      | field       | value                        |
      | period_code | 202603                       |
      | direction   | INCOME                       |
      | sub_type    | INCOME_RENT                  |
      | date        | 2026-03-20                   |
      | amount      | 30000.00                     |
      | description | Alquiler SUM a Empresa SA    |
      | invoice_id  | FAC-001                      |
    Then the entry is created with status ACTIVE
    And the entry references invoice "FAC-001"

  @edge-case @invariant-i2
  Scenario: INCOME_RENT without invoice when renter is Consumidor Final is valid
    Given a renter "Juan Pérez" with tax condition "CF" (Consumidor Final) exists
    Given a valid idempotency key "io-create-rent-cf"
    When an income entry is created for consorcio "Torres del Parque" with:
      | field       | value                              |
      | period_code | 202603                             |
      | direction   | INCOME                             |
      | sub_type    | INCOME_RENT                        |
      | date        | 2026-03-20                         |
      | amount      | 5000.00                            |
      | description | Alquiler SUM a consumidor final    |
    Then the entry is created with status ACTIVE
    And the entry has no invoice_id

  @edge-case @invariant-i2
  Scenario: INCOME_ON_DEMAND_SERVICE does not require invoice
    Given a valid idempotency key "io-create-service"
    When an income entry is created for consorcio "Torres del Parque" with:
      | field       | value                      |
      | period_code | 202603                     |
      | direction   | INCOME                     |
      | sub_type    | INCOME_ON_DEMAND_SERVICE   |
      | date        | 2026-03-18                 |
      | amount      | 2500.00                    |
      | description | Lavandería comunitaria     |
    Then the entry is created with status ACTIVE
    And the entry has no invoice_id

  @edge-case @invariant-i2
  Scenario: INCOME_INSURANCE does not require invoice
    Given a valid idempotency key "io-create-insurance"
    When an income entry is created for consorcio "Torres del Parque" with:
      | field       | value                      |
      | period_code | 202603                     |
      | direction   | INCOME                     |
      | sub_type    | INCOME_INSURANCE           |
      | date        | 2026-03-22                 |
      | amount      | 12000.00                   |
      | description | Reintegro seguro incendio  |
    Then the entry is created with status ACTIVE

  # ========================================================================
  # I3: OUTPUT entries tagged for Phase 2 migration
  # ========================================================================

  @legal-requirement @invariant-i3 @migration
  Scenario: OUTPUT_SALARY_TEMP is auto-tagged for salary module migration
    Given a valid idempotency key "io-create-salary-temp"
    When an output entry is created for consorcio "Torres del Parque" with:
      | field       | value                           |
      | period_code | 202603                          |
      | direction   | OUTPUT                          |
      | sub_type    | OUTPUT_SALARY_TEMP              |
      | date        | 2026-03-30                      |
      | amount      | 85000.00                        |
      | description | Sueldo encargado marzo 2026     |
    Then the entry is created with status ACTIVE
    And the entry has tag "MIGRATE_TO_SALARY_MODULE"

  @invariant-i3 @migration
  Scenario: OUTPUT_INVESTMENT_TEMP is auto-tagged for investment module migration
    Given a valid idempotency key "io-create-inv-temp"
    When an output entry is created for consorcio "Torres del Parque" with:
      | field       | value                          |
      | period_code | 202603                         |
      | direction   | OUTPUT                         |
      | sub_type    | OUTPUT_INVESTMENT_TEMP         |
      | date        | 2026-03-10                     |
      | amount      | 200000.00                      |
      | description | Plazo fijo marzo 2026          |
    Then the entry is created with status ACTIVE
    And the entry has tag "MIGRATE_TO_INVESTMENT_MODULE"

  @invariant-i3 @migration
  Scenario: OUTPUT_LEGAL_TEMP is auto-tagged for legal module migration
    Given a valid idempotency key "io-create-legal-temp"
    When an output entry is created for consorcio "Torres del Parque" with:
      | field       | value                              |
      | period_code | 202603                             |
      | direction   | OUTPUT                             |
      | sub_type    | OUTPUT_LEGAL_TEMP                  |
      | date        | 2026-03-12                         |
      | amount      | 45000.00                           |
      | description | Honorarios abogado caso ascensor   |
    Then the entry is created with status ACTIVE
    And the entry has tag "MIGRATE_TO_LEGAL_MODULE"

  @migration
  Scenario: OUTPUT_OTHER is NOT auto-tagged for migration
    Given a valid idempotency key "io-create-other-out"
    When an output entry is created for consorcio "Torres del Parque" with:
      | field       | value                        |
      | period_code | 202603                       |
      | direction   | OUTPUT                       |
      | sub_type    | OUTPUT_OTHER                 |
      | date        | 2026-03-25                   |
      | amount      | 3500.00                      |
      | description | Compra insumos limpieza      |
    Then the entry is created with status ACTIVE
    And the entry has no migration tags

  # ========================================================================
  # I4: period_code must reference existing period in consorcio
  # ========================================================================

  @edge-case @invariant-i4
  Scenario: Reject entry with non-existent period_code
    Given a valid idempotency key "io-create-bad-period"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 209999             |
      | direction   | INCOME             |
      | sub_type    | INCOME_OTHER       |
      | date        | 2026-03-10         |
      | amount      | 5000.00            |
      | description | Bad period entry   |
    Then the creation fails with validation error "period_code does not reference an existing period"

  @edge-case @invariant-i4
  Scenario: Reject entry with period_code belonging to different consorcio
    Given another consorcio "Edificio Sur" exists
    And consorcio "Edificio Sur" has period "202603" with status OPEN
    Given a valid idempotency key "io-create-wrong-consorcio"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 202603             |
      | direction   | INCOME             |
      | sub_type    | INCOME_OTHER       |
      | date        | 2026-03-10         |
      | amount      | 5000.00            |
      | description | Wrong consorcio    |
    Then the creation fails with validation error "period_code must belong to this consorcio"

  # ========================================================================
  # I5: Cannot create/update once parent period is ARCHIVED
  # ========================================================================

  @edge-case @invariant-i5
  Scenario: Reject creation when period is ARCHIVED
    Given a valid idempotency key "io-create-archived"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 202601             |
      | direction   | INCOME             |
      | sub_type    | INCOME_OTHER       |
      | date        | 2026-01-15         |
      | amount      | 5000.00            |
      | description | Entry in archived  |
    Then the creation fails with error "period is ARCHIVED"

  @edge-case @invariant-i5
  Scenario: Reject update when period is ARCHIVED
    Given an existing ACTIVE income entry "IO-ARCH-001" in period "202601"
    Given a valid idempotency key "io-update-archived"
    When the entry "IO-ARCH-001" is updated with:
      | field       | value                  |
      | description | Trying to update       |
    Then the update fails with error "period is ARCHIVED"

  @edge-case @invariant-i5
  Scenario: Allow creation when period is CLOSED but not ARCHIVED
    Given a valid idempotency key "io-create-closed"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value                  |
      | period_code | 202602                 |
      | direction   | INCOME                 |
      | sub_type    | INCOME_OTHER           |
      | date        | 2026-02-20             |
      | amount      | 3500.00                |
      | description | Late entry in closed   |
    Then the entry is created with status ACTIVE

  @edge-case @invariant-i5
  Scenario: Allow creation when period is OPEN
    Given a valid idempotency key "io-create-open"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 202603             |
      | direction   | OUTPUT             |
      | sub_type    | OUTPUT_OTHER       |
      | date        | 2026-03-15         |
      | amount      | 2500.00            |
      | description | Entry in open      |
    Then the entry is created with status ACTIVE

  # ========================================================================
  # I6: Cancellation creates new version (append-only), never deletes
  # ========================================================================

  @happy-path @invariant-i6 @p3-immutable-audit
  Scenario: Cancel an ACTIVE entry creates new CANCELLED version
    Given an existing ACTIVE income entry "IO-CANCEL-001" in period "202603" with version 1
    Given a valid idempotency key "io-cancel-001"
    When entry "IO-CANCEL-001" is cancelled
    Then a new version 2 of the entry exists with status CANCELLED
    And version 1 remains with status ACTIVE
    And both versions share the same entry id
    And the cancellation event "EntryCancelled" is emitted

  @edge-case @invariant-i6 @p3-immutable-audit
  Scenario: Cancelled entry cannot be cancelled again
    Given an existing CANCELLED income entry "IO-CANCEL-002" in period "202603"
    When entry "IO-CANCEL-002" is cancelled
    Then the cancellation fails with error "entry is already CANCELLED"

  @invariant-i6 @p3-immutable-audit
  Scenario: Cancellation preserves hash chain
    Given an existing ACTIVE income entry "IO-HASH-001" in period "202603" with hash "abc123"
    When entry "IO-HASH-001" is cancelled
    Then the new CANCELLED version has hash that is different from "abc123"
    And the new hash is derived from the previous hash

  @invariant-i6 @p3-immutable-audit
  Scenario: No physical deletion occurs
    Given an existing ACTIVE income entry "IO-NO-DEL-001" in period "202603"
    When the entry "IO-NO-DEL-001" is requested for deletion
    Then no rows are physically deleted from the database
    And the entry is tombstone-marked with status CANCELLED

  # ========================================================================
  # I7: INCOME entries increase available funds in financial summaries
  # ========================================================================

  @happy-path @invariant-i7
  Scenario: Active INCOME contributes positively to total_income
    Given an existing ACTIVE income entry "IO-INC-001" in period "202603" with amount 15000.00
    When the financial summary for period "202603" is calculated
    Then the total_income includes the amount 15000.00 from entry "IO-INC-001"

  @invariant-i7
  Scenario: Cancelled INCOME is excluded from total_income
    Given an existing CANCELLED income entry "IO-INC-CANC-001" in period "202603" with amount 8000.00
    When the financial summary for period "202603" is calculated
    Then the total_income excludes the amount from entry "IO-INC-CANC-001"

  # ========================================================================
  # I8: OUTPUT entries decrease available funds in financial summaries
  # ========================================================================

  @happy-path @invariant-i8
  Scenario: Active OUTPUT contributes positively to total_output
    Given an existing ACTIVE output entry "IO-OUT-001" in period "202603" with amount 85000.00
    When the financial summary for period "202603" is calculated
    Then the total_output includes the amount 85000.00 from entry "IO-OUT-001"

  @invariant-i8
  Scenario: Cancelled OUTPUT is excluded from total_output
    Given an existing CANCELLED output entry "IO-OUT-CANC-001" in period "202603" with amount 20000.00
    When the financial summary for period "202603" is calculated
    Then the total_output excludes the amount from entry "IO-OUT-CANC-001"

  # ========================================================================
  # I9: date must be within period's start_date..end_date range
  # ========================================================================

  @edge-case @invariant-i9
  Scenario: Reject entry with date before period start_date
    Given a valid idempotency key "io-create-before-period"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 202603             |
      | direction   | INCOME             |
      | sub_type    | INCOME_OTHER       |
      | date        | 2026-02-28         |
      | amount      | 5000.00            |
      | description | Date before period |
    Then the creation fails with validation error "date must be within period range"

  @edge-case @invariant-i9
  Scenario: Reject entry with date after period end_date
    Given a valid idempotency key "io-create-after-period"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 202603             |
      | direction   | INCOME             |
      | sub_type    | INCOME_OTHER       |
      | date        | 2026-04-01         |
      | amount      | 5000.00            |
      | description | Date after period  |
    Then the creation fails with validation error "date must be within period range"

  @happy-path @invariant-i9
  Scenario: Accept entry with date exactly on period start_date
    Given a valid idempotency key "io-create-start-date"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value                    |
      | period_code | 202603                   |
      | direction   | INCOME                   |
      | sub_type    | INCOME_OTHER             |
      | date        | 2026-03-01               |
      | amount      | 5000.00                  |
      | description | Date on period start     |
    Then the entry is created with status ACTIVE

  @happy-path @invariant-i9
  Scenario: Accept entry with date exactly on period end_date
    Given a valid idempotency key "io-create-end-date"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value                    |
      | period_code | 202603                   |
      | direction   | INCOME                   |
      | sub_type    | INCOME_OTHER             |
      | date        | 2026-03-31               |
      | amount      | 5000.00                  |
      | description | Date on period end       |
    Then the entry is created with status ACTIVE

  # ========================================================================
  # I10: invoice_id must reference existing invoice in same consorcio
  # ========================================================================

  @edge-case @invariant-i10
  Scenario: Reject entry with non-existent invoice_id
    Given a valid idempotency key "io-create-bad-invoice"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 202603             |
      | direction   | INCOME             |
      | sub_type    | INCOME_RENT        |
      | date        | 2026-03-15         |
      | amount      | 15000.00           |
      | invoice_id  | NONEXISTENT-INV    |
      | description | Bad invoice ref    |
    Then the creation fails with validation error "invoice_id does not reference an existing invoice"

  @edge-case @invariant-i10
  Scenario: Reject entry with invoice_id from different consorcio
    Given another consorcio "Edificio Sur" exists
    And an invoice "INV-SUR-001" exists in consorcio "Edificio Sur"
    Given a valid idempotency key "io-create-wrong-invoice-consorcio"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 202603             |
      | direction   | INCOME             |
      | sub_type    | INCOME_RENT        |
      | date        | 2026-03-15         |
      | amount      | 15000.00           |
      | invoice_id  | INV-SUR-001        |
      | description | Wrong consorcio inv|
    Then the creation fails with validation error "invoice_id must belong to same consorcio"

  # ========================================================================
  # FlowDirection: INCOME vs OUTPUT with correct sign mapping
  # ========================================================================

  @domain-rule
  Scenario: INCOME direction maps to positive financial impact
    Given a FlowDirection value "INCOME"
    When the direction is interpreted for financial sign
    Then the sign is positive

  @domain-rule
  Scenario: OUTPUT direction maps to negative financial impact
    Given a FlowDirection value "OUTPUT"
    When the direction is interpreted for financial sign
    Then the sign is negative

  @domain-rule
  Scenario: Direction cannot be changed after creation
    Given an existing ACTIVE income entry "IO-DIR-001" in period "202603" with direction INCOME
    When the entry "IO-DIR-001" is updated with:
      | field     | value  |
      | direction | OUTPUT |
    Then the update fails with error "direction is immutable"

  # ========================================================================
  # FlowSubType: all 8 variants and direction-sub_type consistency
  # ========================================================================

  @happy-path @domain-rule
  Scenario Outline: All FlowSubType variants can be created
    Given a valid idempotency key "<idempotency_key>"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value             |
      | period_code | 202603            |
      | direction   | <direction>       |
      | sub_type    | <sub_type>        |
      | date        | 2026-03-15        |
      | amount      | 10000.00          |
      | description | <description>     |
    Then the entry is created with status ACTIVE
    And the entry sub_type is "<sub_type>"
    And the entry direction is "<direction>"

    Examples:
      | idempotency_key     | direction | sub_type                  | description                        |
      | io-subtype-001      | INCOME    | INCOME_RENT               | Alquiler SUM                       |
      | io-subtype-002      | INCOME    | INCOME_ON_DEMAND_SERVICE  | Lavandería ingresos                |
      | io-subtype-003      | INCOME    | INCOME_INSURANCE          | Reintegro seguro                   |
      | io-subtype-004      | INCOME    | INCOME_OTHER              | Ingreso varios                     |
      | io-subtype-005      | OUTPUT    | OUTPUT_SALARY_TEMP        | Sueldo temporal                    |
      | io-subtype-006      | OUTPUT    | OUTPUT_INVESTMENT_TEMP    | Inversión temporal                 |
      | io-subtype-007      | OUTPUT    | OUTPUT_LEGAL_TEMP         | Honorarios legales temp            |
      | io-subtype-008      | OUTPUT    | OUTPUT_OTHER              | Egreso varios                      |

  @domain-rule
  Scenario Outline: Direction must be consistent with sub_type prefix
    Given a valid idempotency key "<idempotency_key>"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value             |
      | period_code | 202603            |
      | direction   | <direction>       |
      | sub_type    | <sub_type>        |
      | date        | 2026-03-15        |
      | amount      | 10000.00          |
      | description | Mismatched entry   |
    Then the creation fails with validation error "direction does not match sub_type prefix"

    Examples:
      | idempotency_key     | direction | sub_type               |
      | io-mismatch-001     | OUTPUT    | INCOME_RENT            |
      | io-mismatch-002     | OUTPUT    | INCOME_ON_DEMAND_SERVICE |
      | io-mismatch-003     | OUTPUT    | INCOME_INSURANCE       |
      | io-mismatch-004     | OUTPUT    | INCOME_OTHER           |
      | io-mismatch-005     | INCOME    | OUTPUT_SALARY_TEMP     |
      | io-mismatch-006     | INCOME    | OUTPUT_INVESTMENT_TEMP |
      | io-mismatch-007     | INCOME    | OUTPUT_LEGAL_TEMP      |
      | io-mismatch-008     | INCOME    | OUTPUT_OTHER           |

  # ========================================================================
  # IncomeOutputStatus: ACTIVE → CANCELLED
  # ========================================================================

  @domain-rule @status-transition
  Scenario: ACTIVE is the default status on creation
    Given a valid idempotency key "io-status-default"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 202603             |
      | direction   | INCOME             |
      | sub_type    | INCOME_OTHER       |
      | date        | 2026-03-15         |
      | amount      | 5000.00            |
      | description | Default status     |
    Then the entry status is ACTIVE

  @domain-rule @status-transition
  Scenario: ACTIVE transitions to CANCELLED via cancel operation
    Given an existing ACTIVE income entry "IO-STATUS-001" in period "202603"
    When entry "IO-STATUS-001" is cancelled
    Then the entry status is CANCELLED

  @domain-rule @status-transition
  Scenario: Only two statuses exist: ACTIVE and CANCELLED
    Given an income-output entry is retrieved
    Then the entry status is one of ACTIVE or CANCELLED
    And no other status values are possible

  # ========================================================================
  # Hash chain and version tracking (append-only, P3)
  # ========================================================================

  @p3-immutable-audit @domain-rule
  Scenario: New entry starts at version 1 with initial hash
    Given a valid idempotency key "io-hash-v1"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 202603             |
      | direction   | INCOME             |
      | sub_type    | INCOME_OTHER       |
      | date        | 2026-03-15         |
      | amount      | 5000.00            |
      | description | Version test       |
    Then the entry version is 1
    And the entry hash is a non-empty SHA-256 string

  @p3-immutable-audit @domain-rule
  Scenario: Update increments version and produces new hash
    Given an existing ACTIVE income entry "IO-HASH-VER-001" in period "202603" with version 1 and hash "h1"
    When the entry "IO-HASH-VER-001" is updated with:
      | field       | value                  |
      | description | Updated description    |
      | amount      | 7500.00                |
    Then a new version 2 exists
    And version 2 has hash different from "h1"
    And version 1 remains unchanged with hash "h1"

  @p3-immutable-audit @domain-rule
  Scenario: Hash chain is verifiable across versions
    Given an existing ACTIVE income entry "IO-CHAIN-001" in period "202603" with version 1
    And the entry "IO-CHAIN-001" has been updated twice (version 3)
    When the hash chain is verified from version 1 to version 3
    Then each version's hash includes the previous version's hash
    And the chain is unbroken

  @p3-immutable-audit @domain-rule
  Scenario: Version monotonically increases
    Given an existing ACTIVE income entry "IO-MONO-001" in period "202603" with version 1
    When the entry is updated
    Then the new version is 2
    When the entry is updated again
    Then the new version is 3
    And no version number is ever skipped

  # ========================================================================
  # Idempotency (P4)
  # ========================================================================

  @p4-idempotency
  Scenario: Duplicate creation with same idempotency key returns existing result
    Given a valid idempotency key "io-idem-001"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 202603             |
      | direction   | INCOME             |
      | sub_type    | INCOME_OTHER       |
      | date        | 2026-03-15         |
      | amount      | 5000.00            |
      | description | Idempotency test   |
    Then the entry is created with status ACTIVE
    When the same request is repeated with idempotency key "io-idem-001"
    Then the response is identical to the first response
    And no duplicate entry is created

  # ========================================================================
  # Recibo association
  # ========================================================================

  @happy-path
  Scenario: Entry can be associated with a payment receipt
    Given an existing Recibo "REC-001" in consorcio "Torres del Parque"
    Given a valid idempotency key "io-create-with-recibo"
    When an income-output entry is created for consorcio "Torres del Parque" with:
      | field       | value                    |
      | period_code | 202603                   |
      | direction   | INCOME                   |
      | sub_type    | INCOME_ON_DEMAND_SERVICE |
      | date        | 2026-03-10               |
      | amount      | 2000.00                  |
      | recibo_id   | REC-001                  |
      | description | Pago con recibo          |
    Then the entry is created with status ACTIVE
    And the entry references recibo "REC-001"

  # ========================================================================
  # Domain events emission
  # ========================================================================

  @domain-rule
  Scenario: Creating INCOME entry emits IncomeCreated event
    Given a valid idempotency key "io-event-001"
    When an income entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 202603             |
      | direction   | INCOME             |
      | sub_type    | INCOME_RENT        |
      | date        | 2026-03-15         |
      | amount      | 15000.00           |
      | description | Event test income  |
    Then a domain event "IncomeCreated" is published
    And the event contains the entry_id, direction, sub_type, period_code, and amount

  @domain-rule
  Scenario: Creating OUTPUT entry emits OutputCreated event
    Given a valid idempotency key "io-event-002"
    When an output entry is created for consorcio "Torres del Parque" with:
      | field       | value              |
      | period_code | 202603             |
      | direction   | OUTPUT             |
      | sub_type    | OUTPUT_SALARY_TEMP |
      | date        | 2026-03-30         |
      | amount      | 85000.00           |
      | description | Event test output  |
    Then a domain event "OutputCreated" is published
    And the event contains the entry_id, sub_type, period_code, and amount

  @domain-rule
  Scenario: Cancelling entry emits EntryCancelled event
    Given an existing ACTIVE income entry "IO-EVENT-CANCEL-001" in period "202603"
    When the entry is cancelled
    Then a domain event "EntryCancelled" is published
    And the event contains the entry_id

  @domain-rule
  Scenario: Tagging entry emits EntryTagged event
    Given an existing ACTIVE output entry "IO-EVENT-TAG-001" in period "202603"
    When migration tags are applied to the entry
    Then a domain event "EntryTagged" is published
    And the event contains the entry_id and the applied tags

  @idempotency
  Scenario: Concurrent cancellation requests produce same result
    Given an existing ACTIVE income entry "IO-CONC-CANCEL-001" in period "202603"
    When the same entry is cancelled twice concurrently
    Then the first cancellation succeeds
    And the second cancellation returns the already-cancelled entry without error

  @domain-rule
  Scenario: Update with all None fields is a no-op
    Given an existing ACTIVE output entry "IO-NOOP-001" in period "202603"
    When the entry is updated with no changed fields
    Then the update succeeds
    And the entry version is unchanged
    And the entry hash is unchanged

  @boundary
  Scenario: Migration tags persist across fiscal year boundary transitions
    Given an existing ACTIVE output entry "IO-MIG-BOUNDARY-001" in period "202612"
    And the entry has migration tag "MIGRATE_TO_SALARY_MODULE"
    When the consorcio transitions to a new fiscal year
    Then the migration tag is preserved on the entry
