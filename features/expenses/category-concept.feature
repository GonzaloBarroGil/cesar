Feature: Categories and Concepts
  As a consorcio administrator
  I want to manage expense categories and concepts
  So that expenses are consistently classified across the consorcio

  Background:
    Given a consorcio "CONS-001" exists with CUIT "30-12345678-9"
    Given I am authenticated as user "admin" with role ADMIN

  # ──────────────────────────────────────────────
  # Concept creation and listing by ConceptGroup
  # ──────────────────────────────────────────────

  @happy-path
  Scenario: Create a new concept
    When I POST /api/v1/concepts with:
      | field | value         |
      | name  | Agua corriente |
      | group | SERVICIOS     |
    Then the response status is 201
    And the concept has:
      | field | value         |
      | name  | Agua corriente |
      | group | SERVICIOS     |

  @happy-path
  Scenario: Create concept in each valid ConceptGroup
    When I POST /api/v1/concepts with name "Sueldo" and group "PERSONAL"
    Then the response status is 201
    When I POST /api/v1/concepts with name "Pintura" and group "MANTENIMIENTO"
    Then the response status is 201
    When I POST /api/v1/concepts with name "ABL" and group "IMPUESTOS"
    Then the response status is 201
    When I POST /api/v1/concepts with name "Incendio" and group "SEGUROS"
    Then the response status is 201
    When I POST /api/v1/concepts with name "Varios" and group "OTROS"
    Then the response status is 201

  @happy-path
  Scenario: List all concepts
    Given 3 concepts exist
    When I GET /api/v1/concepts
    Then the response status is 200
    And the response contains 3 concepts

  @happy-path
  Scenario: List concepts filtered by group
    Given concepts exist:
      | name        | group          |
      | Luz         | SERVICIOS      |
      | Agua        | SERVICIOS      |
      | Encargado   | PERSONAL       |
    When I GET /api/v1/concepts with query group=SERVICIOS
    Then the response status is 200
    And the response contains exactly 2 concepts
    And all concepts have group "SERVICIOS"

  # ──────────────────────────────────────────────
  # Concept validation
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Concept name is required
    When I POST /api/v1/concepts with:
      | field | value     |
      | group | SERVICIOS |
    Then the response status is 422
    And the error message contains "name is required"

  @edge-case
  Scenario: Concept group is required
    When I POST /api/v1/concepts with:
      | field | value      |
      | name  | New Concept |
    Then the response status is 422
    And the error message contains "group is required"

  @edge-case
  Scenario: Invalid ConceptGroup is rejected
    When I POST /api/v1/concepts with:
      | field | value         |
      | name  | Invalid Group |
      | group | INVALID_GROUP |
    Then the response status is 422
    And the error message contains "group" and valid groups:
      | valid_groups  |
      | SERVICIOS     |
      | MANTENIMIENTO |
      | PERSONAL      |
      | IMPUESTOS     |
      | SEGUROS       |
      | OTROS         |

  @edge-case
  Scenario: Duplicate concept name in same group is rejected
    Given a concept "Luz" exists in group "SERVICIOS"
    When I POST /api/v1/concepts with:
      | field | value     |
      | name  | Luz       |
      | group | SERVICIOS |
    Then the response status is 409
    And the error message is "Concept 'Luz' already exists in group SERVICIOS"

  @edge-case
  Scenario: Same concept name in different groups is allowed
    Given a concept "Admin" exists in group "PERSONAL"
    When I POST /api/v1/concepts with:
      | field | value     |
      | name  | Admin     |
      | group | OTROS     |
    Then the response status is 201

  @edge-case
  Scenario: Empty concept name is rejected
    When I POST /api/v1/concepts with:
      | field | value     |
      | name  | ""        |
      | group | SERVICIOS |
    Then the response status is 422
    And the error message contains "name cannot be empty"

  # ──────────────────────────────────────────────
  # Category creation with default_concept_id
  # ──────────────────────────────────────────────

  @happy-path
  Scenario: Create category with default_concept_id
    Given a concept "Luz" exists with id "CON-001"
    When I POST /api/v1/categories with:
      | field             | value             |
      | name              | Servicios Públicos|
      | default_concept_id| CON-001           |
    Then the response status is 201
    And the category has:
      | field             | value              |
      | name              | Servicios Públicos |
      | default_concept_id| CON-001            |

  @happy-path
  Scenario: List all categories
    Given 3 categories exist
    When I GET /api/v1/categories
    Then the response status is 200
    And the response contains 3 categories

  # ──────────────────────────────────────────────
  # Category validation
  # ──────────────────────────────────────────────

  @edge-case
  Scenario: Category name is required
    When I POST /api/v1/categories with:
      | field             | value   |
      | default_concept_id| CON-001 |
    Then the response status is 422
    And the error message contains "name is required"

  @edge-case
  Scenario: default_concept_id must reference existing concept
    When I POST /api/v1/categories with:
      | field             | value         |
      | name              | New Category  |
      | default_concept_id| NONEXISTENT   |
    Then the response status is 422
    And the error message is "Concept NONEXISTENT not found"

  @edge-case
  Scenario: default_concept_id is optional
    When I POST /api/v1/categories with:
      | field | value        |
      | name  | New Category |
    Then the response status is 201
    And the category has no default_concept_id

  @edge-case
  Scenario: Duplicate category name is rejected
    Given a category "Servicios Públicos" exists
    When I POST /api/v1/categories with:
      | field | value              |
      | name  | Servicios Públicos |
    Then the response status is 409
    And the error message is "Category 'Servicios Públicos' already exists"

  @edge-case
  Scenario: Empty category name is rejected
    When I POST /api/v1/categories with:
      | field | value |
      | name  | ""    |
    Then the response status is 422
    And the error message contains "name cannot be empty"

  # ──────────────────────────────────────────────
  # Category-concept relationship
  # ──────────────────────────────────────────────

  @happy-path
  Scenario: Category listing resolves default_concept_name
    Given a category "Servicios Públicos" exists with default_concept_id "CON-001"
    And concept "CON-001" has name "Luz"
    When I GET /api/v1/categories
    Then the category "Servicios Públicos" response includes:
      | field                | value             |
      | name                 | Servicios Públicos|
      | default_concept_name | Luz               |

  @edge-case
  Scenario: Category with deleted default concept still lists category
    Given a category "Old Category" exists with default_concept_id "CON-DEL"
    And concept "CON-DEL" has been tombstoned
    When I GET /api/v1/categories
    Then the category "Old Category" still appears
    And the default_concept_name is null
