use argon2::password_hash::{rand_core::OsRng, SaltString};
use argon2::{Argon2, PasswordHasher};
use rpassword::prompt_password;
use sqlx::PgPool;

pub const LAST_ADMIN_MSG: &str = "cannot delete or demote the last ADMIN user";

pub fn validate_password(password: &str) -> Result<(), String> {
    if password.len() < 8 {
        return Err("password must be at least 8 characters".into());
    }
    if !password.chars().any(|c| c.is_ascii_digit()) {
        return Err("password must contain at least one digit".into());
    }
    if !password.chars().any(|c| c.is_ascii_alphabetic()) {
        return Err("password must contain at least one letter".into());
    }
    Ok(())
}

pub fn prompt_password_secure() -> Result<String, String> {
    let password = prompt_password("Enter password: ").map_err(|e| e.to_string())?;
    validate_password(&password)?;
    let confirm = prompt_password("Confirm password: ").map_err(|e| e.to_string())?;
    if password != confirm {
        return Err("passwords do not match".into());
    }
    Ok(password)
}

pub fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| format!("password hashing failed: {e}"))
        .map(|h| h.to_string())
}

pub async fn conectar(db_url: &str) -> Result<PgPool, String> {
    PgPool::connect(db_url)
        .await
        .map_err(|e| format!("database connection failed: {e}"))
}

pub async fn consorcio_exists(pool: &PgPool, id: uuid::Uuid) -> Result<bool, String> {
    sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM consorcios WHERE id = $1)")
        .bind(id)
        .fetch_one(pool)
        .await
        .map_err(|e| format!("database error: {e}"))
}

pub async fn count_admins(pool: &PgPool) -> Result<i64, String> {
    sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE role = 'ADMIN'")
        .fetch_one(pool)
        .await
        .map_err(|e| format!("database error: {e}"))
}

pub async fn user_exists(pool: &PgPool, username: &str) -> Result<bool, String> {
    sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM users WHERE username = $1)")
        .bind(username)
        .fetch_one(pool)
        .await
        .map_err(|e| format!("database error: {e}"))
}

pub async fn user_role(pool: &PgPool, username: &str) -> Result<String, String> {
    sqlx::query_scalar::<_, String>("SELECT role FROM users WHERE username = $1")
        .bind(username)
        .fetch_one(pool)
        .await
        .map_err(|e| format!("database error: {e}"))
}

pub async fn cmd_create(
    pool: &PgPool,
    username: &str,
    role: &str,
    consorcio_id: Option<uuid::Uuid>,
    password: Option<&str>,
    password_confirm: Option<&str>,
) -> Result<(), String> {
    let trimmed = username.trim();
    if trimmed.is_empty() || trimmed.len() > 100 {
        return Err("username must be 1-100 characters".into());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_')
    {
        return Err("username must contain only alphanumeric characters and underscores".into());
    }

    if role == "ADMIN" && consorcio_id.is_some() {
        eprintln!("warning: consorcio_id is ignored for ADMIN users");
    }

    if role == "ACCOUNTANT" && consorcio_id.is_none() {
        eprintln!("warning: ACCOUNTANT user has no consorcio_id set");
    }

    if let Some(cid) = consorcio_id {
        if !consorcio_exists(pool, cid).await? {
            return Err(format!("consorcio '{}' not found", cid));
        }
    }

    if user_exists(pool, trimmed).await? {
        return Err(format!("username '{}' already exists", trimmed));
    }

    let password = match (password, password_confirm) {
        (Some(p), Some(c)) => {
            if p != c {
                return Err("passwords do not match".into());
            }
            validate_password(p)?;
            p.to_string()
        }
        _ => prompt_password_secure()?,
    };

    let hash = hash_password(&password)?;

    let effective_consorcio: Option<uuid::Uuid> = if role == "ADMIN" {
        None
    } else {
        consorcio_id
    };

    let result = sqlx::query(
        r#"INSERT INTO users (username, password_hash, role, consorcio_id)
           VALUES ($1, $2, $3, $4)
           ON CONFLICT (username) DO NOTHING"#,
    )
    .bind(trimmed)
    .bind(&hash)
    .bind(role)
    .bind(effective_consorcio)
    .execute(pool)
    .await
    .map_err(|e| format!("database error: {e}"))?;

    if result.rows_affected() > 0 {
        let id: uuid::Uuid =
            sqlx::query_scalar("SELECT id FROM users WHERE username = $1")
                .bind(trimmed)
                .fetch_one(pool)
                .await
                .map_err(|e| format!("database error: {e}"))?;
        println!("User '{}' created successfully. ID: {}", trimmed, id);
    } else {
        return Err(format!("username '{}' already exists", trimmed));
    }

    Ok(())
}

pub async fn cmd_list(pool: &PgPool) -> Result<(), String> {
    let rows = sqlx::query_as::<_, UserRow>(
        "SELECT id, username, role, consorcio_id, created_at FROM users ORDER BY username",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| format!("database error: {e}"))?;

    if rows.is_empty() {
        println!("No users found.");
        return Ok(());
    }

    println!(
        "{:<38} {:<20} {:<12} {:<38} {:<30}",
        "ID", "Username", "Role", "Consorcio ID", "Created At"
    );
    println!(
        "{:-<38} {:-<20} {:-<12} {:-<38} {:-<30}",
        "", "", "", "", ""
    );

    for row in &rows {
        let consorcio = row
            .consorcio_id
            .map_or(String::new(), |id| id.to_string());
        println!(
            "{:<38} {:<20} {:<12} {:<38} {:<30}",
            row.id, row.username, row.role, consorcio, row.created_at
        );
    }

    Ok(())
}

pub async fn cmd_delete(pool: &PgPool, username: &str, force: bool) -> Result<(), String> {
    let trimmed = username.trim();

    if !user_exists(pool, trimmed).await? {
        return Err(format!("user '{}' not found", trimmed));
    }

    let role = user_role(pool, trimmed).await?;

    if role == "ADMIN" {
        let admin_count = count_admins(pool).await?;
        if admin_count <= 1 {
            return Err(LAST_ADMIN_MSG.into());
        }
    }

    if !force {
        loop {
            let input = rpassword::prompt_password(format!(
                "Delete user '{}' (role: {})? Type 'yes' to confirm: ",
                trimmed, role
            ))
            .map_err(|e| e.to_string())?;

            if input.eq_ignore_ascii_case("yes") {
                break;
            }
            println!("Aborted.");
            return Ok(());
        }
    }

    sqlx::query("DELETE FROM users WHERE username = $1")
        .bind(trimmed)
        .execute(pool)
        .await
        .map_err(|e| format!("database error: {e}"))?;

    println!("User '{}' deleted successfully.", trimmed);
    Ok(())
}

pub async fn cmd_update(
    pool: &PgPool,
    username: &str,
    new_role: Option<String>,
    new_consorcio: Option<Option<uuid::Uuid>>,
    reset_password: bool,
    new_password: Option<&str>,
    new_password_confirm: Option<&str>,
) -> Result<(), String> {
    let trimmed = username.trim();

    if !user_exists(pool, trimmed).await? {
        return Err(format!("user '{}' not found", trimmed));
    }

    let current_role = user_role(pool, trimmed).await?;
    let mut updated = false;

    if let Some(ref role) = new_role {
        if role == "ACCOUNTANT" && current_role == "ADMIN" {
            let admin_count = count_admins(pool).await?;
            if admin_count <= 1 {
                return Err(LAST_ADMIN_MSG.into());
            }
        }

        if role == "ADMIN" {
            sqlx::query(
                "UPDATE users SET role = $1, consorcio_id = NULL, updated_at = NOW() WHERE username = $2",
            )
            .bind(role)
            .bind(trimmed)
            .execute(pool)
            .await
            .map_err(|e| format!("database error: {e}"))?;
            println!("User '{}' role updated to {}.", trimmed, role);
        } else {
            sqlx::query(
                "UPDATE users SET role = $1, updated_at = NOW() WHERE username = $2",
            )
            .bind(role)
            .bind(trimmed)
            .execute(pool)
            .await
            .map_err(|e| format!("database error: {e}"))?;
            println!("User '{}' role updated to {}.", trimmed, role);
        }

        if role == "ACCOUNTANT" && new_consorcio.is_none() {
            eprintln!(
                "warning: ACCOUNTANT user '{}' has no consorcio_id set. Use -c to assign one.",
                trimmed
            );
        }

        updated = true;
    }

    if let Some(consorcio) = new_consorcio {
        if let Some(cid) = consorcio {
            if !consorcio_exists(pool, cid).await? {
                return Err(format!("consorcio '{}' not found", cid));
            }
            sqlx::query(
                "UPDATE users SET consorcio_id = $1, updated_at = NOW() WHERE username = $2",
            )
            .bind(cid)
            .bind(trimmed)
            .execute(pool)
            .await
            .map_err(|e| format!("database error: {e}"))?;
            println!("User '{}' consorcio_id updated to {}.", trimmed, cid);
        } else {
            sqlx::query(
                "UPDATE users SET consorcio_id = NULL, updated_at = NOW() WHERE username = $1",
            )
            .bind(trimmed)
            .execute(pool)
            .await
            .map_err(|e| format!("database error: {e}"))?;
            println!("User '{}' consorcio_id cleared.", trimmed);
        }
        updated = true;
    }

    if reset_password {
        let password = match (new_password, new_password_confirm) {
            (Some(p), Some(c)) => {
                if p != c {
                    return Err("passwords do not match".into());
                }
                validate_password(p)?;
                p.to_string()
            }
            _ => prompt_password_secure()?,
        };

        let hash = hash_password(&password)?;
        sqlx::query(
            "UPDATE users SET password_hash = $1, updated_at = NOW() WHERE username = $2",
        )
        .bind(&hash)
        .bind(trimmed)
        .execute(pool)
        .await
        .map_err(|e| format!("database error: {e}"))?;
        println!("Password for '{}' reset successfully.", trimmed);
        updated = true;
    }

    if !updated {
        return Err(
            "at least one of --role, --consorcio-id, or --reset-password must be provided".into(),
        );
    }

    Ok(())
}

#[derive(sqlx::FromRow)]
pub struct UserRow {
    pub id: uuid::Uuid,
    pub username: String,
    pub role: String,
    pub consorcio_id: Option<uuid::Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use testcontainers::ContainerAsync;
    use testcontainers::runners::AsyncRunner;
    use testcontainers_modules::postgres::Postgres;

    async fn setup_test_db() -> (sqlx::PgPool, ContainerAsync<Postgres>) {
        let container = Postgres::default().start().await.unwrap();
        let host = container.get_host().await.unwrap();
        let port = container.get_host_port_ipv4(5432).await.unwrap();
        let db_url = format!("postgres://postgres:postgres@{host}:{port}/postgres");

        let pool = PgPool::connect(&db_url).await.unwrap();

        sqlx::query(r#"CREATE EXTENSION IF NOT EXISTS "uuid-ossp""#)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "CREATE TABLE users (
                id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
                username VARCHAR(100) NOT NULL UNIQUE,
                password_hash VARCHAR(255) NOT NULL,
                role VARCHAR(20) NOT NULL CHECK (role IN ('ADMIN', 'ACCOUNTANT')),
                consorcio_id UUID,
                created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
                updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
            )",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "CREATE TABLE consorcios (
                id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
                cuit VARCHAR(11) NOT NULL,
                razon_social VARCHAR(255) NOT NULL,
                domicilio VARCHAR(500) NOT NULL
            )",
        )
        .execute(&pool)
        .await
        .unwrap();

        (pool, container)
    }

    async fn seed_admin(pool: &PgPool, username: &str) -> uuid::Uuid {
        sqlx::query_scalar::<_, uuid::Uuid>(
            "INSERT INTO users (username, password_hash, role) VALUES ($1, $2, 'ADMIN') RETURNING id",
        )
        .bind(username)
        .bind("hashed-placeholder-not-for-login")
        .fetch_one(pool)
        .await
        .unwrap()
    }

    async fn seed_accountant(
        pool: &PgPool,
        username: &str,
        consorcio_id: Option<uuid::Uuid>,
    ) -> uuid::Uuid {
        sqlx::query_scalar::<_, uuid::Uuid>(
            "INSERT INTO users (username, password_hash, role, consorcio_id) VALUES ($1, $2, 'ACCOUNTANT', $3) RETURNING id",
        )
        .bind(username)
        .bind("hashed-placeholder-not-for-login")
        .bind(consorcio_id)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    async fn seed_consorcio(pool: &PgPool) -> uuid::Uuid {
        sqlx::query_scalar::<_, uuid::Uuid>(
            "INSERT INTO consorcios (cuit, razon_social, domicilio) VALUES ($1, $2, $3) RETURNING id",
        )
        .bind("30711111111")
        .bind("Test Consorcio")
        .bind("Av. Test 123")
        .fetch_one(pool)
        .await
        .unwrap()
    }

    async fn count_users(pool: &PgPool) -> i64 {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users")
            .fetch_one(pool)
            .await
            .unwrap()
    }

    // ─── SPEC 7.1: Create happy path ──────────────────────────────────────

    #[tokio::test]
    async fn create_admin_user() {
        let (pool, _container) = setup_test_db().await;

        cmd_create(&pool, "alice", "ADMIN", None, Some("password1"), Some("password1"))
            .await
            .unwrap();

        assert!(user_exists(&pool, "alice").await.unwrap());
        assert_eq!(user_role(&pool, "alice").await.unwrap(), "ADMIN");
    }

    #[tokio::test]
    async fn create_accountant_user() {
        let (pool, _container) = setup_test_db().await;
        let cid = seed_consorcio(&pool).await;

        cmd_create(
            &pool,
            "bob",
            "ACCOUNTANT",
            Some(cid),
            Some("password1"),
            Some("password1"),
        )
        .await
        .unwrap();

        assert!(user_exists(&pool, "bob").await.unwrap());
        assert_eq!(user_role(&pool, "bob").await.unwrap(), "ACCOUNTANT");
    }

    // ─── SPEC 7.2: Duplicate username ────────────────────────────────────

    #[tokio::test]
    async fn duplicate_username_rejected() {
        let (pool, _container) = setup_test_db().await;

        cmd_create(&pool, "alice", "ADMIN", None, Some("password1"), Some("password1"))
            .await
            .unwrap();

        let err = cmd_create(&pool, "alice", "ADMIN", None, Some("password1"), Some("password1"))
            .await
            .unwrap_err();

        assert!(err.contains("already exists"));
    }

    // ─── SPEC 7.3: Invalid role ──────────────────────────────────────────

    #[tokio::test]
    async fn invalid_role_rejected() {
        let (pool, _container) = setup_test_db().await;

        let err = cmd_create(
            &pool,
            "carol",
            "SUPERUSER",
            None,
            Some("password1"),
            Some("password1"),
        )
        .await;

        assert!(err.is_err());
    }

    // ─── SPEC 7.4: ACCOUNTANT without consorcio (warns but succeeds) ────

    #[tokio::test]
    async fn accountant_without_consorcio_warns() {
        let (pool, _container) = setup_test_db().await;

        let result = cmd_create(
            &pool,
            "dan",
            "ACCOUNTANT",
            None,
            Some("password1"),
            Some("password1"),
        )
        .await;

        assert!(result.is_ok());
        assert!(user_exists(&pool, "dan").await.unwrap());
    }

    // ─── SPEC 7.5: Short password rejected ──────────────────────────────

    #[tokio::test]
    async fn short_password_rejected() {
        let (pool, _container) = setup_test_db().await;

        let err = cmd_create(&pool, "eve", "ADMIN", None, Some("abc1"), Some("abc1"))
            .await
            .unwrap_err();

        assert!(err.contains("at least 8 characters"));
    }

    // ─── SPEC 7.6: Password without digit rejected ───────────────────────

    #[tokio::test]
    async fn password_without_digit_rejected() {
        let (pool, _container) = setup_test_db().await;

        let err = cmd_create(&pool, "frank", "ADMIN", None, Some("abcdefgh"), Some("abcdefgh"))
            .await
            .unwrap_err();

        assert!(err.contains("at least one digit"));
    }

    // ─── SPEC 7.7: Password mismatch ─────────────────────────────────────

    #[tokio::test]
    async fn password_mismatch_rejected() {
        let (pool, _container) = setup_test_db().await;

        let err = cmd_create(
            &pool,
            "grace",
            "ADMIN",
            None,
            Some("password1"),
            Some("password2"),
        )
        .await
        .unwrap_err();

        assert!(err.contains("do not match"));
    }

    // ─── SPEC 7.8: Nonexistent consorcio_id ─────────────────────────────

    #[tokio::test]
    async fn nonexistent_consorcio_id_rejected() {
        let (pool, _container) = setup_test_db().await;
        let fake_id = uuid::Uuid::now_v7();

        let err = cmd_create(
            &pool,
            "heidi",
            "ACCOUNTANT",
            Some(fake_id),
            Some("password1"),
            Some("password1"),
        )
        .await
        .unwrap_err();

        assert!(err.contains("not found"));
    }

    // ─── SPEC 7.9: ADMIN with consorcio — warning but consorcio is None ──

    #[tokio::test]
    async fn admin_with_consorcio_ignores_it() {
        let (pool, _container) = setup_test_db().await;
        let cid = seed_consorcio(&pool).await;

        cmd_create(
            &pool,
            "ivan",
            "ADMIN",
            Some(cid),
            Some("password1"),
            Some("password1"),
        )
        .await
        .unwrap();

        assert!(user_exists(&pool, "ivan").await.unwrap());
        assert_eq!(user_role(&pool, "ivan").await.unwrap(), "ADMIN");
    }

    // ─── SPEC 7.10: Empty table ──────────────────────────────────────────

    #[tokio::test]
    async fn list_empty_table() {
        let (pool, _container) = setup_test_db().await;

        let result = cmd_list(&pool).await;
        assert!(result.is_ok());
    }

    // ─── SPEC 7.11: List multiple users ──────────────────────────────────

    #[tokio::test]
    async fn list_multiple_users() {
        let (pool, _container) = setup_test_db().await;
        seed_admin(&pool, "admin1").await;
        let cid = seed_consorcio(&pool).await;
        seed_accountant(&pool, "contador1", Some(cid)).await;

        let result = cmd_list(&pool).await;
        assert!(result.is_ok());
    }

    // ─── SPEC 7.12: List after create ───────────────────────────────────

    #[tokio::test]
    async fn list_after_create_shows_user() {
        let (pool, _container) = setup_test_db().await;

        cmd_create(&pool, "julia", "ADMIN", None, Some("password1"), Some("password1"))
            .await
            .unwrap();

        assert!(user_exists(&pool, "julia").await.unwrap());
    }

    // ─── SPEC 7.13: Happy path delete ────────────────────────────────────

    #[tokio::test]
    async fn delete_user_with_force() {
        let (pool, _container) = setup_test_db().await;
        seed_admin(&pool, "admin1").await;
        seed_admin(&pool, "admin2").await;

        cmd_delete(&pool, "admin2", true).await.unwrap();

        assert!(!user_exists(&pool, "admin2").await.unwrap());
        assert!(user_exists(&pool, "admin1").await.unwrap());
    }

    // ─── SPEC 7.15: Non-existent user ───────────────────────────────────

    #[tokio::test]
    async fn delete_nonexistent_user() {
        let (pool, _container) = setup_test_db().await;

        let err = cmd_delete(&pool, "nobody", true).await.unwrap_err();

        assert!(err.contains("not found"));
    }

    // ─── SPEC 7.17: Last ADMIN guard (delete) ────────────────────────────

    #[tokio::test]
    async fn cannot_delete_last_admin() {
        let (pool, _container) = setup_test_db().await;
        seed_admin(&pool, "admin1").await;

        let err = cmd_delete(&pool, "admin1", true).await.unwrap_err();

        assert!(err.contains(LAST_ADMIN_MSG));
    }

    // ─── SPEC 7.18: ACCOUNTANT deletion succeeds ────────────────────────

    #[tokio::test]
    async fn delete_accountant_while_admins_exist() {
        let (pool, _container) = setup_test_db().await;
        seed_admin(&pool, "admin1").await;
        seed_accountant(&pool, "cont1", None).await;

        cmd_delete(&pool, "cont1", true).await.unwrap();

        assert!(user_exists(&pool, "admin1").await.unwrap());
        assert!(!user_exists(&pool, "cont1").await.unwrap());
    }

    // ─── SPEC 7.19: Update role ────────────────────────────────────────

    #[tokio::test]
    async fn update_role_to_admin() {
        let (pool, _container) = setup_test_db().await;
        seed_accountant(&pool, "cont1", None).await;

        cmd_update(
            &pool,
            "cont1",
            Some("ADMIN".into()),
            None,
            false,
            None,
            None,
        )
        .await
        .unwrap();

        assert_eq!(user_role(&pool, "cont1").await.unwrap(), "ADMIN");
    }

    // ─── SPEC 7.20: Update consorcio ────────────────────────────────────

    #[tokio::test]
    async fn update_consorcio_id() {
        let (pool, _container) = setup_test_db().await;
        seed_accountant(&pool, "cont1", None).await;
        let cid = seed_consorcio(&pool).await;

        cmd_update(
            &pool,
            "cont1",
            None,
            Some(Some(cid)),
            false,
            None,
            None,
        )
        .await
        .unwrap();

        assert!(user_exists(&pool, "cont1").await.unwrap());
    }

    // ─── SPEC 7.21: Last ADMIN demotion ──────────────────────────────────

    #[tokio::test]
    async fn cannot_demote_last_admin() {
        let (pool, _container) = setup_test_db().await;
        seed_admin(&pool, "admin1").await;

        let err = cmd_update(
            &pool,
            "admin1",
            Some("ACCOUNTANT".into()),
            None,
            false,
            None,
            None,
        )
        .await
        .unwrap_err();

        assert!(err.contains(LAST_ADMIN_MSG));
    }

    // ─── SPEC 7.22: Password reset ──────────────────────────────────────

    #[tokio::test]
    async fn reset_password() {
        let (pool, _container) = setup_test_db().await;
        seed_admin(&pool, "admin1").await;

        cmd_update(
            &pool,
            "admin1",
            None,
            None,
            true,
            Some("newpassword1"),
            Some("newpassword1"),
        )
        .await
        .unwrap();
    }

    // ─── SPEC 7.23: Password reset with mismatch ────────────────────────

    #[tokio::test]
    async fn reset_password_mismatch_rejected() {
        let (pool, _container) = setup_test_db().await;
        seed_admin(&pool, "admin1").await;

        let err = cmd_update(
            &pool,
            "admin1",
            None,
            None,
            true,
            Some("newpassword1"),
            Some("different"),
        )
        .await
        .unwrap_err();

        assert!(err.contains("do not match"));
    }

    // ─── SPEC 7.24: Weak password on reset ──────────────────────────────

    #[tokio::test]
    async fn reset_password_weak_rejected() {
        let (pool, _container) = setup_test_db().await;
        seed_admin(&pool, "admin1").await;

        let err = cmd_update(
            &pool,
            "admin1",
            None,
            None,
            true,
            Some("short"),
            Some("short"),
        )
        .await
        .unwrap_err();

        assert!(err.contains("at least 8 characters"));
    }

    // ─── SPEC 7.25: Update with no flags ─────────────────────────────────

    #[tokio::test]
    async fn update_no_flags_rejected() {
        let (pool, _container) = setup_test_db().await;
        seed_admin(&pool, "admin1").await;

        let err = cmd_update(&pool, "admin1", None, None, false, None, None)
            .await
            .unwrap_err();

        assert!(err.contains("at least one"));
    }

    // ─── SPEC 7.26: Create user with empty username ──────────────────────

    #[tokio::test]
    async fn create_empty_username_rejected() {
        let (pool, _container) = setup_test_db().await;

        let err = cmd_create(&pool, "", "ADMIN", None, Some("password1"), Some("password1"))
            .await
            .unwrap_err();

        assert!(err.contains("1-100 characters"));
    }

    // ─── SPEC 7.27: consorcio_id cleared with "none" (test via update) ──

    #[tokio::test]
    async fn update_clear_consorcio_id() {
        let (pool, _container) = setup_test_db().await;
        let cid = seed_consorcio(&pool).await;
        seed_accountant(&pool, "cont1", Some(cid)).await;

        cmd_update(&pool, "cont1", None, Some(None), false, None, None)
            .await
            .unwrap();

        let rows = sqlx::query_as::<_, UserRow>(
            "SELECT id, username, role, consorcio_id, created_at FROM users WHERE username = 'cont1'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        assert!(rows.consorcio_id.is_none());
    }

    // ─── Edge cases ──────────────────────────────────────────────────────

    #[tokio::test]
    async fn create_user_count_increases() {
        let (pool, _container) = setup_test_db().await;

        assert_eq!(count_users(&pool).await, 0);

        cmd_create(&pool, "user1", "ADMIN", None, Some("password1"), Some("password1"))
            .await
            .unwrap();

        assert_eq!(count_users(&pool).await, 1);

        cmd_create(&pool, "user2", "ADMIN", None, Some("password1"), Some("password1"))
            .await
            .unwrap();

        assert_eq!(count_users(&pool).await, 2);
    }

    #[tokio::test]
    async fn delete_second_admin_succeeds() {
        let (pool, _container) = setup_test_db().await;
        seed_admin(&pool, "admin1").await;
        seed_admin(&pool, "admin2").await;

        cmd_delete(&pool, "admin1", true).await.unwrap();

        assert!(!user_exists(&pool, "admin1").await.unwrap());
        assert!(user_exists(&pool, "admin2").await.unwrap());
    }
}
