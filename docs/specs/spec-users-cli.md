# SPEC — Users CLI Tool

> **Status: DRAFT** | **Module: shared (auth)** | **Phase 1**

## 1. Purpose

Provides a CLI binary (`manage_users`) for full lifecycle management of application login users in the `users` table. Intended as the sole user-creation mechanism until pen-tests validate a REST API endpoint. Replaces the single-purpose `seed_admin` binary.

## 2. Domain Model

The CLI operates on the existing `users` table (migration `20260622000001_create_users.sql`):

```
User
├── id: Uuid              # Auto-generated (uuid v4)
├── username: String      # UNIQUE, 1-100 chars
├── password_hash: String # Argon2id, max 255 chars
├── role: UserRole        # ADMIN | ACCOUNTANT
├── consorcio_id: Uuid?   # Optional FK → consorcios
├── created_at: Timestamp
└── updated_at: Timestamp
```

### UserRole

```
ADMIN       — Full access. Can manage consorcios and all data.
ACCOUNTANT  — Limited access scoped to assigned consorcio.
```

**Note:** RBAC enforcement at the application level is out of scope for this CLI. The CLI sets the role column; the existing auth middleware (`AuthenticatedUser` + JWT claims) enforces authorization boundaries.

## 3. CLI Interface

Binary name: `manage_users` (replaces `seed_admin`).

### Global Configuration

| Source | Variable | Default | Description |
|--------|----------|---------|-------------|
| Env / `--db-url` | `DATABASE_URL` | `postgres://cesar:cesar_dev@localhost:5432/cesar` | PostgreSQL connection string |
| `.env` file | (dotenvy) | — | Loaded if present in working directory |

### Subcommands

#### 3.1 `create`

```
manage_users create \
    --username <USERNAME> \
    --role <ROLE> \
    [--consorcio-id <UUID>]
```

| Flag | Required | Description |
|------|----------|-------------|
| `-u, --username` | Yes | Login username (1-100 chars, alphanumeric + underscores) |
| `-r, --role` | Yes | `ADMIN` or `ACCOUNTANT` |
| `-c, --consorcio-id` | No | UUID of the consorcio to assign (only for ACCOUNTANT) |

**Behavior:**
1. Validates `--role` is either `ADMIN` or `ACCOUNTANT` (case-insensitive).
2. If `--role=ACCOUNTANT` and `--consorcio-id` is omitted, prints an error and exits with code 2.
3. If `--consorcio-id` is provided, validates the UUID exists in the `consorcios` table. If not found, exits with error.
4. Prompts for password securely (stdin, no echo, hidden from shell history). Prompts once more for confirmation. Passwords must match. Minimum 8 characters, at least one letter and one digit.
5. Hashes password with Argon2id (same config as `seed_admin`).
6. Inserts row into `users` table. Uses `ON CONFLICT (username) DO NOTHING`.
7. Prints `User '<username>' created successfully.` on success.
8. If username already exists, prints `Error: username '<username>' already exists.` and exits with code 1.
9. Prints created user's ID.

**Examples:**
```bash
manage_users create -u jlopez -r ADMIN
manage_users create -u contador1 -r ACCOUNTANT -c 550e8400-e29b-41d4-a716-446655440000
```

#### 3.2 `list`

```
manage_users list
```

**Behavior:**
1. Connects to the database.
2. Queries all non-tombstoned users (no tombstone column on users table — all rows).
3. Prints a table to stdout:

```
ID                                   | Username    | Role        | Consorcio ID                         | Created At
-------------------------------------|-------------|-------------|--------------------------------------|---------------------------
550e8400-e29b-41d4-a716-446655440000 | admin       | ADMIN       |                                      | 2026-07-13 12:00:00+00
a1b2c3d4-e5f6-7890-abcd-ef1234567890 | contador1   | ACCOUNTANT  | 550e8400-e29b-41d4-a716-446655440000 | 2026-08-04 10:30:00+00
```

4. If no users exist, prints `No users found.` and exits with code 0.
5. Columns: ID, Username, Role, Consorcio ID, Created At. Consorcio ID shows empty string if NULL.

#### 3.3 `delete`

```
manage_users delete --username <USERNAME> [--force]
```

| Flag | Required | Description |
|------|----------|-------------|
| `-u, --username` | Yes | Username to delete |
| `-f, --force` | No | Skip confirmation prompt |

**Behavior:**
1. If the user does not exist, prints `Error: user '<username>' not found.` and exits with code 1.
2. If the user is an ADMIN and would be the **last remaining ADMIN**, prints `Error: cannot delete the last ADMIN user.` and exits with code 1.
3. Unless `--force` is provided, prompts for confirmation: `Delete user '<username>' (role: <ROLE>)? Type 'yes' to confirm:`. Only `yes` (exact match, case-insensitive) proceeds. Any other input aborts.
4. **Hard-deletes** the row from the `users` table (not tombstone — users table has no tombstone column).
5. Prints `User '<username>' deleted successfully.` on success.

**Examples:**
```bash
manage_users delete -u jlopez
manage_users delete -u temp_user --force
```

#### 3.4 `update`

```
manage_users update --username <USERNAME> [--role <ROLE>] [--consorcio-id <UUID>] [--reset-password]
```

| Flag | Required | Description |
|------|----------|-------------|
| `-u, --username` | Yes | Username to update |
| `-r, --role` | No | New role: `ADMIN` or `ACCOUNTANT` |
| `-c, --consorcio-id` | No | New consorcio assignment. Use `none` to unset. |
| `-p, --reset-password` | No | Trigger password reset prompt |

At least one of `--role`, `--consorcio-id`, or `--reset-password` must be provided.

**Behavior for each flag:**

| Flag | Behavior |
|------|----------|
| `--role` | Validates it is `ADMIN` or `ACCOUNTANT`. If changing **from** ADMIN **to** ACCOUNTANT on the last ADMIN, rejects: `Error: cannot demote the last ADMIN user.`. If setting to ACCOUNTANT, `--consorcio-id` must be provided (existing or new). Updates `role` and `updated_at`. |
| `--consorcio-id` | If value is `none`, sets `consorcio_id` to NULL. Otherwise, validates the UUID exists in `consorcios` table. Updates `consorcio_id` and `updated_at`. |
| `--reset-password` | Prompts for new password (twice, secure input, same rules as `create`). Hashes with Argon2id. Updates `password_hash` and `updated_at`. |

**Examples:**
```bash
manage_users update -u contador1 -r ADMIN -c none
manage_users update -u jlopez --reset-password
manage_users update -u contador2 -c 550e8400-e29b-41d4-a716-446655440000
```

### Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | Operational error (user not found, duplicate username, last-admin guard, validation failure) |
| 2 | Usage error (missing required flag, invalid argument format) |

## 4. Invariants

| # | Invariant | Context |
|---|-----------|---------|
| I1 | A username MUST be 1-100 characters, non-empty after trimming | `create` |
| I2 | Username MUST be unique across all users | `create` |
| I3 | Password MUST be ≥ 8 characters with at least one letter and one digit | `create`, `--reset-password` |
| I4 | Passwords MUST be hashed with Argon2id before storage. Never store or log plaintext | All password paths |
| I5 | Role MUST be `ADMIN` or `ACCOUNTANT` | `create`, `update` |
| I6 | At least one ADMIN MUST exist in the system at all times | `delete`, `update --role` |
| I7 | An ACCOUNTANT user SHOULD have a `consorcio_id` assigned. Warn if omitted but allow creation. | `create --role=ACCOUNTANT` |
| I8 | An ADMIN user MUST NOT have a `consorcio_id` set. If provided, warn and ignore. | `create`, `update` |
| I9 | A `consorcio_id`, when provided, MUST reference an existing row in the `consorcios` table | `create`, `update` |
| I10 | Passwords MUST NOT be accepted via CLI arguments or environment variables | `create`, `--reset-password` |
| I11 | Confirmation prompt for `delete` MUST require exact `yes` (case-insensitive) | `delete` |
| I12 | Password confirmation MUST match before proceeding | `create`, `--reset-password` |

## 5. Security Constraints

| # | Constraint |
|---|------------|
| S1 | Password input uses `rpassword` (no echo to terminal, no shell history capture) |
| S2 | `DATABASE_URL` may contain credentials; it is read from env or CLI flag but never logged |
| S3 | Argon2id parameters: memory=19456 KiB, iterations=2, parallelism=1 (default `Argon2::default()` in `argon2` 0.5 crate) |
| S4 | The binary does NOT expose any network interface — it is a local-only CLI tool |
| S5 | Connection uses TLS when the DATABASE_URL specifies `sslmode=require` (sqlx with `tls-rustls` feature) |

## 6. Dependencies

### New crate dependencies
| Crate | Version | Purpose |
|-------|---------|---------|
| `rpassword` | latest stable | Secure password prompt (no echo) |
| `clap` | 4 (already present) | CLI argument parsing with derive macros |

### Existing dependencies reused
| Crate | Purpose |
|-------|---------|
| `sqlx` (PgPool) | Database connection |
| `argon2` | Password hashing |
| `dotenvy` | `.env` loading |
| `uuid` | UUID validation for `--consorcio-id` |
| `tokio` | Async runtime |

### Database dependencies
- `users` table (migration `20260622000001_create_users.sql`)
- `consorcios` table (FK validation for `consorcio_id`)

## 7. Acceptance Scenarios (CLI BDD)

### Create

1. **Happy path — ADMIN**: `manage_users create -u alice -r ADMIN` → prompts for password, creates user, prints success.
2. **Happy path — ACCOUNTANT**: `manage_users create -u bob -r ACCOUNTANT -c <valid-uuid>` → creates with consorcio.
3. **Duplicate username**: `manage_users create -u alice -r ADMIN` (again) → exits code 1, "already exists".
4. **Invalid role**: `manage_users create -u carol -r SUPERUSER` → exits code 2, "invalid role".
5. **ACCOUNTANT without consorcio**: `manage_users create -u dan -r ACCOUNTANT` → warns but succeeds (I7).
6. **Short password**: Enter password "abc1" → rejects, "minimum 8 characters".
7. **Password no digit**: Enter password "abcdefgh" → rejects, "at least one digit".
8. **Password mismatch**: Enter "password1" then "password2" → rejects, "do not match".
9. **Nonexistent consorcio_id**: `-c <random-uuid>` → exits code 1, "consorcio not found".

### List

10. **Empty table**: `manage_users list` → prints "No users found."
11. **Multiple users**: `manage_users list` → prints table with all columns, NULL consorcio shown as empty.
12. **After create**: Create a user, then list → new user appears in table.

### Delete

13. **Happy path**: `manage_users delete -u alice` → confirm with "yes" → user deleted, success message.
14. **Force flag**: `manage_users delete -u bob --force` → no confirmation prompt, user deleted.
15. **Non-existent user**: `manage_users delete -u nobody` → exits code 1, "not found".
16. **Abort confirmation**: `manage_users delete -u alice` → type "no" → "Aborted.", exit code 0.
17. **Last ADMIN guard**: Only one ADMIN exists → `manage_users delete -u <last-admin>` → exits code 1, "cannot delete last ADMIN".
18. **ACCOUNTANT deletion**: Delete ACCOUNTANT, ADMINS remain → succeeds.

### Update

19. **Change role**: `manage_users update -u bob -r ADMIN -c none` → bob is now ADMIN with no consorcio.
20. **Reset password**: `manage_users update -u alice --reset-password` → prompts, hashes, updates, prints success.
21. **Change consorcio**: `manage_users update -u carol -c <new-uuid>` → updates consorcio_id.
22. **Last ADMIN demotion**: Only one ADMIN → `manage_users update -u <last-admin> -r ACCOUNTANT` → rejected.
23. **ADMIN role with consorcio**: `manage_users update -u admin1 -r ADMIN -c <uuid>` → warns and ignores consorcio_id (I8).
24. **Password too weak**: `manage_users update -u alice --reset-password` → enter "short" → rejects.
25. **No flags provided**: `manage_users update -u alice` → exits code 2, "at least one flag required".

## 8. Implementation Notes

### Binary naming
- New binary: `manage_users` (`src/bin/manage_users.rs`)
- Old `seed_admin.rs` retained but deprecated (prints deprecation notice pointing to `manage_users`).
- `Cargo.toml`: add `[[bin]]` entry for `manage_users` if needed, or rely on auto-discovery by filename.

### Clap derive structure
```rust
#[derive(Parser)]
#[command(name = "manage_users", about = "CESAR user lifecycle management")]
struct Cli {
    #[arg(long, env = "DATABASE_URL", default_value = "postgres://cesar:cesar_dev@localhost:5432/cesar")]
    db_url: String,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Create { /* ... */ },
    List,
    Delete { /* ... */ },
    Update { /* ... */ },
}
```

### Password prompt (rpassword)
```rust
use rpassword::prompt_password;

fn prompt_password_secure() -> Result<String, Box<dyn std::error::Error>> {
    let password = prompt_password("Enter password: ")?;
    if password.len() < 8 { return Err("password must be at least 8 characters".into()); }
    if !password.chars().any(|c| c.is_ascii_digit()) { return Err("password must contain at least one digit".into()); }
    if !password.chars().any(|c| c.is_ascii_alphabetic()) { return Err("password must contain at least one letter".into()); }
    let confirm = prompt_password("Confirm password: ")?;
    if password != confirm { return Err("passwords do not match".into()); }
    Ok(password)
}
```

### BDD mapping
Each acceptance scenario in Section 7 maps to a test function in `tests/manage_users_tests.rs`. Tests use a testcontainers PostgreSQL instance. A test helper function runs the binary as a subprocess and captures stdout/stderr and exit code.

## 9. Out of Scope

- Password recovery / email integration
- User profile fields (name, email, phone)
- Session management / token revocation
- Rate limiting or brute-force protection (handled by OS-level access to the CLI binary)
- REST API endpoint for user management (deferred post-pen-test)
- RBAC enforcement logic (handled by existing auth middleware)
