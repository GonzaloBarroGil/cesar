use axum::{extract::State, http::StatusCode, response::Json};
use serde::Serialize;

use crate::shared::state::AppState;

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub dependencies: HealthDependencies,
}

#[derive(Debug, Serialize)]
pub struct HealthDependencies {
    pub postgres: String,
    pub redis: String,
    pub nats: String,
}

pub async fn health(state: State<AppState>) -> (StatusCode, Json<HealthResponse>) {
    let postgres = match sqlx::query("SELECT 1").fetch_one(&state.db).await {
        Ok(_) => "ok",
        Err(_) => "unhealthy",
    };

    let redis = match redis::cmd("PING")
        .query_async::<String>(&mut state.redis.clone())
        .await
    {
        Ok(_) => "ok",
        Err(_) => "unhealthy",
    };

    let nats = if state.nats.connection_state() == async_nats::connection::State::Connected {
        "ok"
    } else {
        "unhealthy"
    };

    let all_healthy = postgres == "ok" && redis == "ok" && nats == "ok";
    let status_code = if all_healthy {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    (
        status_code,
        Json(HealthResponse {
            status: if all_healthy { "ok".into() } else { "degraded".into() },
            dependencies: HealthDependencies {
                postgres: postgres.into(),
                redis: redis.into(),
                nats: nats.into(),
            },
        }),
    )
}
