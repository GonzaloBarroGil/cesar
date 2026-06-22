Feature: Service Health
  As an operator
  I want to check that all service dependencies are healthy
  So that I can monitor the platform's operational status

  Scenario: All dependencies healthy
    Given the PostgreSQL database is reachable
    And the Redis cache is reachable
    And the NATS message broker is reachable
    When I call GET /api/v1/health
    Then the response status is 200
    And the response body contains:
      | field        | value |
      | status       | ok    |
    And the dependencies object shows:
      | dependency | status |
      | postgres   | ok     |
      | redis      | ok     |
      | nats       | ok     |

  Scenario: Database unreachable
    Given the PostgreSQL database is unreachable
    When I call GET /api/v1/health
    Then the response status is 503
    And the dependencies object shows postgres status as "unhealthy"

  Scenario: Returned as JSON
    When I call GET /api/v1/health
    Then the response Content-Type is application/json
