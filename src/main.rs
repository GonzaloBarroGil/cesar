use axum::{Router, routing::get};
use std::net::SocketAddr;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tower_http::request_id::{MakeRequestUuid, SetRequestIdLayer};

use cesar::shared::{health, telemetry, state::AppState};

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    telemetry::init();

    tracing::info!("Starting CESAR v{}", env!("CARGO_PKG_VERSION"));

    let app = Router::new()
        .route("/api/v1/health", get(health::health))
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .with_state(AppState::new().await.expect("Failed to initialize app state"));

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    tracing::info!("Listening on {addr}");

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();

    telemetry::shutdown();
}
