use axum::{
    extract::{Path, Query, State},
    routing::{get, post, put},
    Json, Router,
};
use chrono::Utc;
use serde::Deserialize;
use uuid::Uuid;

use super::domain::*;
use crate::shared::auth::AuthenticatedUser;
use crate::shared::error::AppError;
use crate::shared::state::AppState;
use crate::shared::types::{EntityId, Money, YYYYMM};

// ── Request / Query DTOs ─────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateEntryRequest {
    pub period_code: String,
    pub direction: FlowDirection,
    pub sub_type: FlowSubType,
    pub date: chrono::NaiveDate,
    pub amount: Money,
    pub description: String,
    #[serde(default)]
    pub consorcio_id: Option<EntityId>,
    #[serde(default)]
    pub invoice_id: Option<EntityId>,
    #[serde(default)]
    pub recibo_id: Option<EntityId>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub rent_from_ri: bool,
}

#[derive(Debug, Deserialize)]
pub struct ListEntriesQuery {
    #[serde(default)]
    pub consorcio_id: Option<EntityId>,
    pub period_code: Option<String>,
    pub direction: Option<FlowDirection>,
    pub sub_type: Option<FlowSubType>,
    pub status: Option<IncomeOutputStatus>,
    pub date_from: Option<chrono::NaiveDate>,
    pub date_to: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct SummaryQuery {
    pub consorcio_id: EntityId,
}

#[derive(Debug, Deserialize)]
pub struct CrossPeriodSummaryQuery {
    pub consorcio_id: EntityId,
    pub start_period: String,
    pub end_period: String,
}

// ── Helpers ──────────────────────────────────────────────────────────────────

fn io_service(
    state: &AppState,
) -> Result<&super::service::IncomeOutputService<super::repository::PgIncomeOutputRepository>, AppError> {
    state
        .income_output_service
        .as_deref()
        .ok_or_else(|| AppError::Internal("income_output_service not initialized".into()))
}

fn resolve_consorcio_id(
    auth: &AuthenticatedUser,
    from_request: Option<EntityId>,
) -> Result<EntityId, AppError> {
    auth.consorcio_id.or(from_request).ok_or_else(|| {
        AppError::Validation("consorcio_id is required (from token or request)".into())
    })
}

fn parse_yyyymm(raw: String) -> Result<YYYYMM, AppError> {
    YYYYMM::new(raw).map_err(|e| AppError::Validation(e.to_string()))
}

// ── POST /api/v1/incomes-outputs ─────────────────────────────────────────────

#[tracing::instrument(skip(state, auth))]
pub async fn create_entry(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(req): Json<CreateEntryRequest>,
) -> Result<Json<IncomeOutput>, AppError> {
    let consorcio_id = resolve_consorcio_id(&auth, req.consorcio_id)?;
    let period_code = parse_yyyymm(req.period_code)?;
    let id = Uuid::now_v7();
    let created_at = Utc::now();

    let entry = io_service(&state)?
        .create_entry(
            id,
            consorcio_id,
            period_code,
            req.direction,
            req.sub_type,
            req.date,
            req.amount,
            req.description,
            req.invoice_id,
            req.recibo_id,
            req.tags,
            auth.user_id,
            created_at,
            req.rent_from_ri,
        )
        .await?;

    Ok(Json(entry))
}

// ── PUT /api/v1/incomes-outputs/:entry_id ────────────────────────────────────

#[tracing::instrument(skip(state, auth, update))]
pub async fn update_entry(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(entry_id): Path<EntityId>,
    Json(update): Json<IncomeOutputUpdate>,
) -> Result<Json<IncomeOutput>, AppError> {
    let consorcio_id = resolve_consorcio_id(&auth, None)?;

    let entry = io_service(&state)?
        .update_entry(consorcio_id, entry_id, &update)
        .await?;

    Ok(Json(entry))
}

// ── PUT /api/v1/incomes-outputs/:entry_id/cancel ─────────────────────────────

#[tracing::instrument(skip(state, auth))]
pub async fn cancel_entry(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(entry_id): Path<EntityId>,
) -> Result<Json<IncomeOutput>, AppError> {
    let consorcio_id = resolve_consorcio_id(&auth, None)?;

    let entry = io_service(&state)?
        .cancel_entry(consorcio_id, entry_id)
        .await?;

    Ok(Json(entry))
}

// ── GET /api/v1/incomes-outputs/:entry_id ────────────────────────────────────

#[tracing::instrument(skip(state, auth))]
pub async fn get_entry(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(entry_id): Path<EntityId>,
) -> Result<Json<IncomeOutput>, AppError> {
    let consorcio_id = resolve_consorcio_id(&auth, None)?;

    let entry = io_service(&state)?
        .get_entry(consorcio_id, entry_id)
        .await?;

    Ok(Json(entry))
}

// ── GET /api/v1/incomes-outputs ──────────────────────────────────────────────

#[tracing::instrument(skip(state, auth))]
pub async fn list_entries(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Query(q): Query<ListEntriesQuery>,
) -> Result<Json<Vec<IncomeOutput>>, AppError> {
    let consorcio_id = resolve_consorcio_id(&auth, q.consorcio_id)?;

    let period = q
        .period_code
        .map(parse_yyyymm)
        .transpose()?;

    let filters = ListFilters {
        direction: q.direction,
        sub_type: q.sub_type,
        period,
        periods: None,
        date_from: q.date_from,
        date_to: q.date_to,
        status: q.status,
        include_tombstones: false,
        tags: if q.tags.is_empty() { None } else { Some(q.tags) },
    };

    let entries = io_service(&state)?
        .list(consorcio_id, &filters)
        .await?;

    Ok(Json(entries))
}

// ── GET /api/v1/incomes-outputs/summary/:period_code ─────────────────────────

#[tracing::instrument(skip(state))]
pub async fn get_financial_summary(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Path(period_code_raw): Path<String>,
    Query(q): Query<SummaryQuery>,
) -> Result<Json<FinancialSummary>, AppError> {
    let period_code = parse_yyyymm(period_code_raw)?;

    let summary = io_service(&state)?
        .get_financial_summary(q.consorcio_id, &period_code)
        .await?;

    Ok(Json(summary))
}

// ── GET /api/v1/incomes-outputs/summary ──────────────────────────────────────

#[tracing::instrument(skip(state))]
pub async fn get_cross_period_summary(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Query(q): Query<CrossPeriodSummaryQuery>,
) -> Result<Json<std::collections::HashMap<String, FinancialSummary>>, AppError> {
    let start_period = parse_yyyymm(q.start_period)?;
    let end_period = parse_yyyymm(q.end_period)?;

    let map = io_service(&state)?
        .get_cross_period_summary(q.consorcio_id, &start_period, &end_period)
        .await?;

    Ok(Json(map))
}

// ── Router ───────────────────────────────────────────────────────────────────

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/incomes-outputs",
            post(create_entry).get(list_entries),
        )
        .route(
            "/api/v1/incomes-outputs/{entry_id}",
            put(update_entry).get(get_entry),
        )
        .route(
            "/api/v1/incomes-outputs/{entry_id}/cancel",
            put(cancel_entry),
        )
        .route(
            "/api/v1/incomes-outputs/summary/{period_code}",
            get(get_financial_summary),
        )
        .route(
            "/api/v1/incomes-outputs/summary",
            get(get_cross_period_summary),
        )
}
