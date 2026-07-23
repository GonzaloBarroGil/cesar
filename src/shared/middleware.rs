use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Json, Response},
};
use redis::AsyncCommands;

use crate::shared::state::AppState;

static IDEMPOTENCY_TTL_SECS: u64 = 86400; // 24 hours

pub async fn idempotency_middleware(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let idempotency_key = request
        .headers()
        .get("Idempotency-Key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let Some(key) = idempotency_key else {
        return next.run(request).await;
    };

    let redis_key = format!("idempotency:{key}");

    let mut redis = match &state.redis {
        Some(redis) => redis.clone(),
        None => return next.run(request).await,
    };
    let cached: Option<String> = redis.get(&redis_key).await.ok().flatten();

    if let Some(cached_body) = cached {
        return (
            StatusCode::OK,
            Json(serde_json::from_str::<serde_json::Value>(&cached_body).unwrap_or_default()),
        )
            .into_response();
    }

    let response = next.run(request).await;

    let status = response.status();
    if status.is_success() {
        let body_bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap_or_default();
        let body_str = String::from_utf8_lossy(&body_bytes).to_string();
        let _: Result<(), _> = redis.set_ex(&redis_key, &body_str, IDEMPOTENCY_TTL_SECS).await;

        return (
            status,
            Json(serde_json::from_str::<serde_json::Value>(&body_str).unwrap_or_default()),
        )
            .into_response();
    }

    response
}

pub async fn auth_middleware(
    request: Request,
    next: Next,
) -> Response {
    let auth_header = request
        .headers()
        .get("Authorization")
        .and_then(|v| v.to_str().ok());

    match auth_header {
        Some(header) if header.starts_with("Bearer ") => next.run(request).await,
        _ => {
            let body = serde_json::json!({
                "error": {
                    "code": "UNAUTHORIZED",
                    "message": "Missing or invalid authorization token"
                }
            });
            (StatusCode::UNAUTHORIZED, Json(body)).into_response()
        }
    }
}
