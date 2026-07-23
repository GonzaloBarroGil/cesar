use axum::{middleware as axum_middleware, Router, routing::{get, post}};
use std::net::{Ipv4Addr, SocketAddr};
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tower_http::request_id::{MakeRequestUuid, SetRequestIdLayer};

use cesar::consorcio;
use cesar::expenses;
use cesar::incomes_outputs;
use cesar::invoices;
use cesar::payments;
use cesar::shared::{
    auth_handlers, health, middleware, telemetry,
    state::AppState,
};

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    telemetry::init();

    tracing::info!("Starting CESAR v{}", env!("CARGO_PKG_VERSION"));

    let state = AppState::new()
        .await
        .expect("Failed to initialize app state");

    sqlx::migrate!()
        .run(&state.db)
        .await
        .expect("Failed to run database migrations");

    tracing::info!("Database migrations applied");

    let public_routes = Router::new()
        .route("/api/v1/health", get(health::health))
        .route("/api/v1/auth/login", post(auth_handlers::login));

    let protected_routes = Router::new()
        .route("/api/v1/auth/me", get(auth_handlers::me))
        .route_layer(axum_middleware::from_fn(middleware::auth_middleware));

    let consorcio_routes = consorcio::handler::routes();
    let expenses_routes = expenses::handler::router();
    let invoices_routes = invoices::handler::router();
    let incomes_routes = incomes_outputs::handler::router();
    let payments_routes = payments::handler::router();

    let debt_routes = cesar::debt::router()
        .route_layer(axum_middleware::from_fn(middleware::auth_middleware));

    let app = Router::new()
        .merge(public_routes)
        .merge(protected_routes)
        .merge(consorcio_routes)
        .merge(expenses_routes)
        .merge(invoices_routes)
        .merge(incomes_routes)
        .merge(payments_routes)
        .nest("/api/v1/debt", debt_routes)
        .layer(axum_middleware::from_fn_with_state(
            state.clone(),
            middleware::idempotency_middleware,
        ))
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .with_state(state);

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);
    let addr = SocketAddr::from((Ipv4Addr::UNSPECIFIED, port));
    tracing::info!("Listening on {addr} (PORT={port})");

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();

    telemetry::shutdown();
}
