use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use crate::payments::domain::{
    Payment, PaymentFilters, PaymentHistoryEntry, PaymentMethod, PaymentStatus, UnitBalance,
};
use crate::payments::service::{CreatePaymentParams, PaymentService};
use crate::shared::auth::AuthenticatedUser;
use crate::shared::error::AppError;
use crate::shared::state::AppState;
use crate::shared::types::{EntityId, IvaCondition, Money, YYYYMM};

// ─── Helpers ────────────────────────────────────────────────────────────────

fn payment_svc(
    state: &AppState,
) -> Result<&PaymentService, AppError> {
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

#[derive(Debug, Deserialize)]
pub struct ListPaymentsQuery {
    pub consorcio_id: EntityId,
    #[serde(default)]
    pub unit_id: Option<String>,
    #[serde(default)]
    pub period_code: Option<String>,
    #[serde(default)]
    pub method: Option<PaymentMethod>,
    #[serde(default)]
    pub status: Option<PaymentStatus>,
    #[serde(default)]
    pub include_tombstones: bool,
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub offset: Option<u32>,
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

/// GET /api/v1/payments/{id} — Retrieve a payment by id.
#[tracing::instrument(skip(state))]
pub async fn get_payment(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Path(id): Path<EntityId>,
) -> Result<Json<Payment>, AppError> {
    let svc = payment_svc(&state)?;
    let payment = svc.get_payment(id).await?;
    Ok(Json(payment))
}

/// GET /api/v1/payments — List payments with optional filters.
#[tracing::instrument(skip(state))]
pub async fn list_payments(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Query(q): Query<ListPaymentsQuery>,
) -> Result<Json<Vec<Payment>>, AppError> {
    let svc = payment_svc(&state)?;
    let filters = PaymentFilters {
        unit_id: q.unit_id,
        period_code: q.period_code,
        method: q.method,
        status: q.status,
        include_tombstones: q.include_tombstones,
        limit: q.limit,
        offset: q.offset,
    };
    let payments = svc.list_payments(q.consorcio_id, filters).await?;
    Ok(Json(payments))
}

// ─── Router ─────────────────────────────────────────────────────────────────

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/payments", post(create_payment).get(list_payments))
        .route("/api/v1/payments/{id}", get(get_payment))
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
