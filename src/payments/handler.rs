use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use crate::invoices::repository::PgReciboRepository;
use crate::payments::domain::{
    PaymentHistoryEntry, PaymentMethod, UnitBalance,
};
use crate::payments::repository::PgPaymentRepository;
use crate::payments::service::{CreatePaymentParams, PaymentService};
use crate::shared::auth::AuthenticatedUser;
use crate::shared::error::AppError;
use crate::shared::state::AppState;
use crate::shared::types::{EntityId, IvaCondition, Money, YYYYMM};

// ─── Helpers ────────────────────────────────────────────────────────────────

fn payment_svc(
    state: &AppState,
) -> Result<&PaymentService<PgPaymentRepository, PgReciboRepository>, AppError> {
    state
        .payment_service
        .as_deref()
        .ok_or_else(|| AppError::Internal("Payments module not configured".into()))
}

// ─── Request / Query DTOs ───────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreatePaymentRequest {
    pub consorcio_id: EntityId,
    pub unit_id: EntityId,
    pub period_code: String,
    pub consorcio_iva: IvaCondition,
    pub payment_date: chrono::NaiveDate,
    pub amount: Money,
    pub method: PaymentMethod,
    #[serde(default)]
    pub has_voucher: bool,
    pub voucher_ref: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ReversePaymentRequest {
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct UnitParams {
    pub consorcio_id: EntityId,
}

// ─── Handlers ───────────────────────────────────────────────────────────────

/// POST /api/v1/payments — Create a payment with auto-generated Recibo B/C.
#[tracing::instrument(skip(state, auth))]
pub async fn create_payment(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(req): Json<CreatePaymentRequest>,
) -> Result<impl IntoResponse, AppError> {
    let svc = payment_svc(&state)?;

    let period_code = YYYYMM::new(req.period_code)
        .map_err(|e| AppError::Validation(e.to_string()))?;

    let params = CreatePaymentParams {
        consorcio_id: req.consorcio_id,
        unit_id: req.unit_id,
        period_code,
        consorcio_iva: req.consorcio_iva,
        payment_date: req.payment_date,
        amount: req.amount,
        method: req.method,
        has_voucher: req.has_voucher,
        voucher_ref: req.voucher_ref,
        notes: req.notes,
        created_by: auth.user_id,
    };

    let payment = svc
        .create_payment(params, chrono::Utc::now().date_naive())
        .await?;

    Ok((StatusCode::CREATED, Json(payment)))
}

/// POST /api/v1/payments/{id}/reverse — Reverse a payment (ADMIN only).
#[tracing::instrument(skip(state, auth))]
pub async fn reverse_payment(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(id): Path<EntityId>,
    Json(req): Json<ReversePaymentRequest>,
) -> Result<impl IntoResponse, AppError> {
    let svc = payment_svc(&state)?;

    let reversal = svc
        .reverse_payment(id, req.reason, auth.user_id, chrono::Utc::now().date_naive())
        .await?;

    Ok((StatusCode::CREATED, Json(reversal)))
}

/// GET /api/v1/payments/unit/{unit_id}/balance — Get unit balance summary.
#[tracing::instrument(skip(state))]
pub async fn get_unit_balance(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Path(unit_id): Path<EntityId>,
    Query(q): Query<UnitParams>,
) -> Result<Json<UnitBalance>, AppError> {
    let svc = payment_svc(&state)?;
    let balance = svc.get_unit_balance(q.consorcio_id, unit_id).await?;
    Ok(Json(balance))
}

/// GET /api/v1/payments/unit/{unit_id}/history — Get unit payment history.
#[tracing::instrument(skip(state))]
pub async fn get_payment_history(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Path(unit_id): Path<EntityId>,
    Query(q): Query<UnitParams>,
) -> Result<Json<Vec<PaymentHistoryEntry>>, AppError> {
    let svc = payment_svc(&state)?;
    let history = svc.get_payment_history(q.consorcio_id, unit_id).await?;
    Ok(Json(history))
}

// ─── Router ─────────────────────────────────────────────────────────────────

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/payments", post(create_payment))
        .route(
            "/api/v1/payments/{id}/reverse",
            post(reverse_payment),
        )
        .route(
            "/api/v1/payments/unit/{unit_id}/balance",
            get(get_unit_balance),
        )
        .route(
            "/api/v1/payments/unit/{unit_id}/history",
            get(get_payment_history),
        )
}
