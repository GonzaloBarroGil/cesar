Feature: Authentication
  As an admin or accountant
  I want to authenticate with username and password
  So that I can access protected endpoints

  Background:
    Given a user "admin" exists with role ADMIN and password "admin123"

  Scenario: Successful login
    When I POST /api/v1/auth/login with:
      | username | admin     |
      | password | admin123  |
    Then the response status is 200
    And the response body contains a "token" field
    And the response body contains a "user" object with:
      | field    | value |
      | username | admin |
      | role     | ADMIN |

  Scenario: Invalid password
    When I POST /api/v1/auth/login with:
      | username | admin    |
      | password | wrong    |
    Then the response status is 401

  Scenario: Unknown user
    When I POST /api/v1/auth/login with:
      | username | nonexistent |
      | password | anything    |
    Then the response status is 401

  Scenario: Access protected endpoint without token
    When I GET /api/v1/auth/me without Authorization header
    Then the response status is 401

  Scenario: Access protected endpoint with valid token
    Given I have a valid token for user "admin"
    When I GET /api/v1/auth/me with the token
    Then the response status is 200
    And the response body contains a "user" object with:
      | field    | value |
      | username | admin |
      | role     | ADMIN |

  Scenario: Token refresh
    Given I have a valid token for user "admin"
    When I POST /api/v1/auth/refresh with the token
    Then the response status is 200
    And the response body contains a new "token" field
    And the new token is different from the old token

  Scenario: Idempotency on login
    Given the idempotency key "login-001" has not been used
    When I POST /api/v1/auth/login with idempotency key "login-001"
    Then the response status is 200
    When I POST /api/v1/auth/login again with idempotency key "login-001"
    Then the response status is 200
    And the response body is identical to the first response
