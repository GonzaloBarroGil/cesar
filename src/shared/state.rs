use sqlx::PgPool;
use redis::aio::ConnectionManager;
use async_nats::Client;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub redis: ConnectionManager,
    pub nats: Client,
}

impl AppState {
    pub async fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let db_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://cesar:cesar_dev@localhost:5432/cesar".into());
        let db = sqlx::PgPool::connect(&db_url).await?;

        let redis_url = std::env::var("REDIS_URL")
            .unwrap_or_else(|_| "redis://localhost:6379".into());
        let redis = redis::aio::ConnectionManager::new(
            redis::Client::open(redis_url)?
        ).await?;

        let nats_url = std::env::var("NATS_URL")
            .unwrap_or_else(|_| "nats://localhost:4222".into());
        let nats = async_nats::connect(nats_url).await?;

        Ok(Self { db, redis, nats })
    }
}
