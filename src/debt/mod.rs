pub mod domain;
pub mod handler;
pub mod repository;
pub mod service;

use axum::{
    Router,
    routing::{get, post, put},
};

use crate::shared::state::AppState;

/// Build the debt module router mounted at `/api/v1/debt`.
pub fn router() -> Router<AppState> {
    Router::new()
        // Liquidaciones
        .route("/liquidaciones", post(handler::generate_liquidacion))
        .route(
            "/liquidaciones/batch",
            post(handler::generate_liquidacion_batch),
        )
        .route("/liquidaciones", get(handler::list_liquidaciones))
        .route("/liquidaciones/{id}", get(handler::get_liquidacion))
        .route(
            "/liquidaciones/{id}/issue",
            put(handler::issue_liquidacion),
        )
        .route(
            "/liquidaciones/{id}/pdf",
            get(handler::download_liquidacion_pdf),
        )
        // Certificados
        .route("/certificados", post(handler::generate_certificado))
        .route("/certificados", get(handler::list_certificados))
        .route("/certificados/{id}", get(handler::get_certificado))
        .route(
            "/certificados/{id}/sign",
            put(handler::sign_certificado),
        )
}
