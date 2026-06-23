Feature: Expense Approval Workflow
  As a consorcio administrator
  I want extraordinary expenses to follow a proper approval workflow
  So that expenses comply with CCC Art. 2048 requiring asamblea approval

  Background:
    Given a consorcio "CONS-001" exists with CUIT "30-12345678-9"
    And the consorcio has period "202601" with status OPEN
    And a category "Mantenimiento" exists with id "CAT-002"
    And a concept "Reparaciones" exists with id "CON-002" in group "MANTENIMIENTO"
    And a provider "Construcciones SRL" exists with id "PROV-002" and CUIT "30-54321987-1"
    Given I am authenticated as user "admin" with role ADMIN

  # ──────────────────────────────────────────────
  # Status transitions: PENDING → APPROVED
  # ──────────────────────────────────────────────

  @happy-path
  Scenario: Approve a PENDING extraordinary expense
    Given an extraordinary expense "EXP-001" exists with:
      | field           | value          |
      | period_code     | 202601         |
      | cost            | 350000.00      |
      | approval_status | PENDING        |
    When I approve expense "EXP-001" with reason "Aprobado en asamblea del 15/01/2026"
    Then the expense approval_status is "APPROVED"
    And the domain event "ExpenseApproved" is emitted with:
      | field       | value    |
      | expense_id  | EXP-001  |
      | approved_by | admin    |

  @happy-path
  Scenario: Approve expense with asamblea acta number
    Given an extraordinary expense "EXP-002" exists with approval_status PENDING
    When I approve expense "EXP-002" with:
      | field              | value                 |
      | reason             | Según acta de asamblea |
      | acta_number        | ACTA-2026-001         |
    Then the expense approval_status is "APPROVED"
    And the approval record references acta "ACTA-2026-001"

  # ──────────────────────────────────────────────
  # Status transitions: PENDING → REJECTED
  # ──────────────────────────────────────────────

  @happy-path
  Scenario: Reject a PENDING extraordinary expense
    Given an extraordinary expense "EXP-003" exists with:
      | field           | value          |
      | period_code     | 202601         |
      | cost            | 150000.00      |
      | approval_status | PENDING        |
    When I reject expense "EXP-003" with reason "Presupuesto excede lo autorizado"
    Then the expense approval_status is "REJECTED"
    And the domain event "ExpenseRejected" is emitted with:
      | field       | value    |
      | expense_id  | EXP-003  |
      | rejected_by | admin    |
      | reason      | Presupuesto excede lo autorizado |

  # ──────────────────────────────────────────────
  # Invalid transitions
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Cannot approve an already APPROVED expense
    Given an extraordinary expense "EXP-004" exists with approval_status APPROVED
    When I attempt to approve expense "EXP-004"
    Then the response status is 409
    And the error message is "Cannot approve expense that is already APPROVED"

  @edge-case
  Scenario: Cannot reject an already REJECTED expense
    Given an extraordinary expense "EXP-005" exists with approval_status REJECTED
    When I attempt to reject expense "EXP-005"
    Then the response status is 409
    And the error message is "Cannot reject expense that is already REJECTED"

  @edge-case
  Scenario: Cannot approve a REJECTED expense without re-opening
    Given an extraordinary expense "EXP-006" exists with approval_status REJECTED
    When I attempt to approve expense "EXP-006"
    Then the response status is 409
    And the error message is "Cannot approve a REJECTED expense. Create a new expense entry instead."

  @edge-case
  Scenario: Cannot reject an APPROVED expense
    Given an extraordinary expense "EXP-007" exists with approval_status APPROVED
    When I attempt to reject expense "EXP-007"
    Then the response status is 409
    And the error message is "Cannot reject an APPROVED expense"

  # ──────────────────────────────────────────────
  # Ordinary expenses are not approvable
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Cannot manually approve an ordinary expense
    Given an ordinary expense "EXP-ORD-001" exists with approval_status APPROVED
    When I attempt to approve expense "EXP-ORD-001"
    Then the response status is 422
    And the error message is "Only extraordinary expenses can be approved"

  @edge-case
  Scenario: Cannot reject an ordinary expense
    Given an ordinary expense "EXP-ORD-002" exists with approval_status APPROVED
    When I attempt to reject expense "EXP-ORD-002"
    Then the response status is 422
    And the error message is "Only extraordinary expenses can be rejected"

  # ──────────────────────────────────────────────
  # Approval with closed period
  # ──────────────────────────────────────────────

  @edge-case @legal-requirement
  Scenario: Cannot approve expense in CLOSED period
    Given the consorcio has period "202512" with status CLOSED
    And an extraordinary expense "EXP-CLS-003" exists for period "202512" with approval_status PENDING
    When I attempt to approve expense "EXP-CLS-003"
    Then the response status is 409
    And the error message is "Cannot approve expense in CLOSED or ARCHIVED period"

  @edge-case @legal-requirement
  Scenario: Cannot reject expense in CLOSED period
    Given the consorcio has period "202512" with status CLOSED
    And an extraordinary expense "EXP-CLS-004" exists for period "202512" with approval_status PENDING
    When I attempt to reject expense "EXP-CLS-004"
    Then the response status is 409
    And the error message is "Cannot reject expense in CLOSED or ARCHIVED period"

  # ──────────────────────────────────────────────
  # Approval reason is required
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Approval without reason is rejected
    Given an extraordinary expense "EXP-008" exists with approval_status PENDING
    When I attempt to approve expense "EXP-008" with no reason
    Then the response status is 422
    And the error message is "reason is required for approval"

  @edge-case
  Scenario: Rejection without reason is rejected
    Given an extraordinary expense "EXP-009" exists with approval_status PENDING
    When I attempt to reject expense "EXP-009" with no reason
    Then the response status is 422
    And the error message is "reason is required for rejection"

  # ──────────────────────────────────────────────
  # Non-existent expense
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Cannot approve non-existent expense
    When I attempt to approve expense "NONEXISTENT"
    Then the response status is 404
    And the error message is "Expense not found"

  @edge-case
  Scenario: Cannot reject non-existent expense
    When I attempt to reject expense "NONEXISTENT"
    Then the response status is 404
    And the error message is "Expense not found"
