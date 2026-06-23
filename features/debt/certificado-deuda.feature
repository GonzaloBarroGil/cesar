Feature: Certificado de Deuda
  As a consorcio administrator
  I want to generate Certificados de Deuda that serve as executive titles
  So that I can pursue legal collection against delinquent owners as per CCC Art. 2048 ¶4

  Background:
    Given a consorcio "Torre Norte" with an active administrator "admin-01"
    And the following unidades funcionales exist:
      | unit_id    | group_A_pct | group_B_pct | group_C_pct |
      | UF-1       | 40.00       | 35.00       | 25.00       |
      | UF-2       | 35.00       | 40.00       | 40.00       |
      | UF-3       | 25.00       | 25.00       | 35.00       |
    And the following ISSUED liquidaciones exist with unpaid balances:
      | unit_id | period_code | current_balance |
      | UF-1    | 202601      | 800.00          |
      | UF-1    | 202602      | 750.00          |
      | UF-1    | 202603      | 900.00          |
      | UF-2    | 202601      | 200.00          |

  # ─── I14: Executive title requires administrator signature ───
  @legal-requirement
  Scenario: Certificado signed by administrator is an executive title (I14, CCC Art. 2048 ¶4)
    When the administrator requests a Certificado de Deuda for unit "UF-1"
    And the administrator signs the certificado with digital signature
    Then the Certificado de Deuda is generated with:
      | total_debt              | 2450.00         |
      | administrator_signature | not_empty       |
      | is_executive_title      | true            |
    And the status is VIGENTE

  @legal-requirement
  Scenario: Certificado without administrator signature is NOT an executive title (I14)
    Given the administrator requests a Certificado de Deuda for unit "UF-2"
    But does not sign it
    Then the certificado has:
      | total_debt              | 200.00    |
      | administrator_signature |           |
      | is_executive_title      | false     |
    And the status is VIGENTE

  @legal-requirement
  Scenario: Certificado with consejo exists requires consejo approval for executive title (I14)
    Given the consorcio "Torre Norte" has an active consejo de administración
    When the administrator requests a Certificado de Deuda for unit "UF-1"
    And the administrator signs the certificado
    But consejo approval is not obtained
    Then the certificado has:
      | is_executive_title     | false                  |
      | consejo_approval       |                        |
    And the certificado warning states "Requires consejo approval for executive enforcement"

  @legal-requirement
  Scenario: Certificado with both administrator and consejo signatures is a full executive title (I14)
    Given the consorcio "Torre Norte" has an active consejo de administración
    When the administrator requests a Certificado de Deuda for unit "UF-1"
    And the administrator signs the certificado with digital signature
    And the consejo approves and signs the certificado
    Then the certificado has:
      | administrator_signature | not_empty |
      | consejo_approval        | not_empty |
      | is_executive_title      | true       |

  # ─── I15: Certificado must be issued within 3 business days ───
  @legal-requirement
  Scenario: Certificado issued within 3 business days of request (I15, CCC Art. 2067(l))
    Given the current date is "2026-06-22" (Monday)
    When the administrator requests a Certificado de Deuda for unit "UF-1" at "2026-06-22T10:00:00"
    Then the certificado is generated with:
      | issue_date | 2026-06-22 |
      | expires_at | 2026-06-25 |
    And expires_at is 3 business days from request

  @edge-case @legal-requirement
  Scenario: Certificate expiry respects business days (skip weekends)
    Given the current date is "2026-06-19" (Friday)
    When the administrator requests a Certificado de Deuda for unit "UF-1" at "2026-06-19T16:00:00"
    Then the certificado has:
      | issue_date | 2026-06-19 |
      | expires_at | 2026-06-24 |
    And Saturday and Sunday are excluded from the 3 business day count

  @edge-case
  Scenario: Certificate not issued within deadline triggers late flag
    Given the certificado was requested on "2026-06-18"
    And the current date is "2026-06-24" and the certificado still has no administrator_signature
    Then the certificado status is VENCIDO
    And an alert is raised: "Certificate exceeded 3-business-day issuance deadline"

  @edge-case
  Scenario: Certificate expires after deadline regardless of signatures
    Given a certificado with administrator_signature exists and was issued on "2026-06-22"
    When the current date passes "2026-06-25" without execution
    Then the certificado status transitions to VENCIDO

  # ─── Certificado lifecycle ───
  @happy-path
  Scenario: Certificado de Deuda lifecycle: VIGENTE → EJECUTADO
    Given a VIGENTE Certificado de Deuda for unit "UF-1" with is_executive_title true
    When the certificado is presented for judicial execution
    Then the certificado status is EJECUTADO

  @edge-case
  Scenario: Certificado without executive title cannot be executed
    Given a VIGENTE Certificado de Deuda for unit "UF-2" with is_executive_title false
    When the certificado is presented for judicial execution
    Then the execution is rejected
    And the error message indicates "Certificado is not an executive title — requires administrator signature"

  # ─── Certificado content ───
  @happy-path
  Scenario: Certificado includes detailed period breakdown
    When the administrator requests a Certificado de Deuda for unit "UF-1"
    Then the certificado includes period_breakdown:
      | period_code | amount |
      | 202601      | 800.00 |
      | 202602      | 750.00 |
      | 202603      | 900.00 |
    And the sum of period_breakdown amounts equals total_debt "2450.00"

  @edge-case
  Scenario: Certificado for unit with no unpaid debt should not be issued
    Given unit "UF-3" has current_balance "0.00" for all periods
    When the administrator requests a Certificado de Deuda for unit "UF-3"
    Then the request is rejected
    And the error message indicates "Unit has no outstanding debt"

  @edge-case
  Scenario: Certificado for unit with credit balance should not be issued
    Given unit "UF-3" has current_balance "-150.00" (credit) across all periods
    When the administrator requests a Certificado de Deuda for unit "UF-3"
    Then the request is rejected
    And the error message indicates "Unit is in credit — no debt to certify"

  @edge-case
  Scenario: Multiple certificados can exist for the same unit at different times
    Given a certificado "CERT-001" exists for unit "UF-1" with status EJECUTADO
    When the administrator requests a new Certificado de Deuda for unit "UF-1" reflecting new unpaid periods
    Then a new certificado "CERT-002" is generated with status VIGENTE
    And "CERT-002" includes the updated unpaid balances

  # ─── Certificado data integrity ───
  @edge-case @performance
  Scenario: Certificado is immutable once issued/signed
    Given a certificado with administrator_signature exists
    When I attempt to modify the certificado's total_debt or period_breakdown
    Then the operation is rejected
    And a new certificado must be generated instead

  @happy-path
  Scenario: Certificado hash links to source liquidaciones for auditability
    Given the liquidaciones for unit "UF-1" periods "202601", "202602", "202603" have cryptographic hashes
    When a Certificado de Deuda is generated for unit "UF-1"
    Then the certificado contains references to the source liquidación hashes
    And the certificado itself is hashed for tamper evidence
