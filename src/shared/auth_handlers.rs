use axum::{extract::State, response::Json};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use argon2::{Argon2, PasswordHash, PasswordVerifier};

use super::auth::{create_token, UserRole};
use crate::shared::{error::AppError, state::AppState};

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub user: UserInfo,
}

#[derive(Debug, Serialize)]
pub struct UserInfo {
    pub id: Uuid,
    pub username: String,
    pub role: String,
}

#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub user: UserInfo,
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, AppError> {
    let user = sqlx::query_as::<_, UserRow>(
        r#"SELECT id, username, password_hash, role FROM users WHERE username = $1"#,
    )
    .bind(&req.username)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::Unauthorized)?;

    verify_password(&req.password, &user.password_hash)
        .map_err(|_| AppError::Unauthorized)?;

    let secret = std::env::var("JWT_SECRET")
        .unwrap_or_else(|_| "change-me-in-production-use-opaque-random-string".into());

    let role: UserRole = user.role.parse().map_err(|_| AppError::Internal("Invalid role".into()))?;

    let token = create_token(user.id, &user.username, &role, None, &secret)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok(Json(LoginResponse {
        token,
        user: UserInfo {
            id: user.id,
            username: user.username,
            role: user.role,
        },
    }))
}

pub async fn me(
    auth: super::auth::AuthenticatedUser,
) -> Json<MeResponse> {
    Json(MeResponse {
        user: UserInfo {
            id: auth.user_id,
            username: auth.username,
            role: auth.role.to_string(),
        },
    })
}

fn verify_password(password: &str, hash: &str) -> Result<(), argon2::password_hash::Error> {
    let parsed = PasswordHash::new(hash)?;
    Argon2::default().verify_password(password.as_bytes(), &parsed)
}

#[derive(sqlx::FromRow)]
struct UserRow {
    id: Uuid,
    username: String,
    password_hash: String,
    role: String,
}
