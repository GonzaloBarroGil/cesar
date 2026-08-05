use argon2::password_hash::{rand_core::OsRng, SaltString};
use argon2::{Argon2, PasswordHasher};
use sqlx::PgPool;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    eprintln!("notice: seed_admin is deprecated. Use 'manage_users create' instead.");
    dotenvy::dotenv().ok();

    let db_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://cesar:cesar_dev@localhost:5432/cesar".into());

    let username = std::env::var("ADMIN_USERNAME").unwrap_or_else(|_| "admin".into());
    let password = std::env::var("ADMIN_PASSWORD")
        .expect("ADMIN_PASSWORD environment variable is required");

    let pool = PgPool::connect(&db_url).await?;

    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| format!("password hashing failed: {e}"))?
        .to_string();

    let result = sqlx::query(
        r#"INSERT INTO users (username, password_hash, role)
           VALUES ($1, $2, 'ADMIN')
           ON CONFLICT (username) DO NOTHING"#,
    )
    .bind(&username)
    .bind(&hash)
    .execute(&pool)
    .await?;

    if result.rows_affected() > 0 {
        println!("Admin user '{}' created successfully.", username);
    } else {
        println!("Admin user '{}' already exists.", username);
    }

    Ok(())
}
