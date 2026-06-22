use axum::{
    body::Body,
    http::{Request, StatusCode},
    middleware as axum_middleware,
    response::IntoResponse,
    routing::get,
    Router,
};
use tower::ServiceExt;

use cesar::shared::middleware;

async fn ok_handler() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

fn auth_router() -> Router {
    Router::new()
        .route("/protected", get(ok_handler))
        .layer(axum_middleware::from_fn(middleware::auth_middleware))
}

#[tokio::test]
async fn auth_middleware_rejects_missing_token() {
    let app = auth_router();

    let request = Request::builder()
        .uri("/protected")
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn auth_middleware_rejects_malformed_token() {
    let app = auth_router();

    let request = Request::builder()
        .uri("/protected")
        .header("Authorization", "NotBearer xyz")
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn auth_middleware_allows_valid_bearer_prefix() {
    let app = auth_router();

    let request = Request::builder()
        .uri("/protected")
        .header("Authorization", "Bearer some-token-value")
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn auth_middleware_json_error_body() {
    let app = auth_router();

    let request = Request::builder()
        .uri("/protected")
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(request).await.unwrap();
    let body = axum::body::to_bytes(response.into_body(), 1024)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(json["error"]["code"], "UNAUTHORIZED");
    assert!(json["error"]["message"].as_str().unwrap().contains("Missing"));
}
