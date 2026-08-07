use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post, put},
    Json, Router,
};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tracing::instrument;
use uuid::Uuid;

use crate::consorcio::domain::{
    Consorcio, Exemption, Period, Propietario, UnidadFuncional, UfCode,
};
use crate::consorcio::service::{ConsorcioService, PeriodService, PropietarioService};
use crate::shared::auth::{AuthenticatedUser, UserRole};
use crate::shared::error::AppError;
use crate::shared::state::AppState;
use crate::shared::types::{EntityId, IvaCondition, Percentage, TaxId};

// ─── Helper ────────────────────────────────────────────────────────────────

fn require_admin(user: &AuthenticatedUser) -> Result<(), AppError> {
    if user.role != UserRole::Admin {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

fn consorcio_svc(
    state: &AppState,
) -> Result<&ConsorcioService, AppError> {
    state
        .consorcio
        .as_ref()
        .map(|m| &*m.consorcio_service)
        .ok_or_else(|| AppError::Internal("Consorcio module not configured".into()))
}

fn propietario_svc(
    state: &AppState,
) -> Result<&PropietarioService, AppError> {
    state
        .consorcio
        .as_ref()
        .map(|m| &*m.propietario_service)
        .ok_or_else(|| AppError::Internal("Consorcio module not configured".into()))
}

fn period_svc(
    state: &AppState,
) -> Result<&PeriodService, AppError> {
    state
        .consorcio
        .as_ref()
        .map(|m| &*m.period_service)
        .ok_or_else(|| AppError::Internal("Consorcio module not configured".into()))
}

// ─── Request / Response DTOs ───────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct ListConsorciosQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateConsorcioRequest {
    pub cuit: String,
    pub razon_social: String,
    pub domicilio: String,
    pub iva_condition: Option<String>,
    pub admin_matricula: Option<String>,
    #[serde(default = "default_fiscal_year_start")]
    pub fiscal_year_start: u8,
    #[serde(default = "default_late_interest_rate")]
    pub late_interest_rate: Decimal,
    #[serde(default = "default_round_off_limit")]
    pub round_off_limit: Decimal,
}

fn default_fiscal_year_start() -> u8 {
    1
}

fn default_late_interest_rate() -> Decimal {
    Decimal::ZERO
}

fn default_round_off_limit() -> Decimal {
    Decimal::new(50, 2)
}

#[derive(Debug, Deserialize)]
pub struct UpdateConsorcioRequest {
    pub razon_social: Option<String>,
    pub domicilio: Option<String>,
    pub admin_matricula: Option<Option<String>>,
    pub fiscal_year_start: Option<u8>,
    pub late_interest_rate: Option<Decimal>,
    pub round_off_limit: Option<Decimal>,
}

#[derive(Debug, Deserialize)]
pub struct ConfigureUfsRequest {
    pub ufs: Vec<UfInput>,
}

#[derive(Debug, Deserialize)]
pub struct UfInput {
    pub code: String,
    pub percentage: Decimal,
    pub floor: Option<u16>,
    pub apartment: Option<String>,
    pub current_owner_id: Option<Uuid>,
    pub current_tenant_id: Option<Uuid>,
    pub expense_exemptions: Vec<ExemptionInput>,
}

#[derive(Debug, Deserialize)]
pub struct ExemptionInput {
    pub expense_group: String,
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct RegisterPropietarioRequest {
    pub tax_id: TaxIdInput,
    pub name: String,
    pub email: String,
    pub phone: Option<String>,
    pub iva_condition: String,
    pub signature_hash: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TaxIdInput {
    #[serde(rename = "type")]
    pub tax_type: String,
    pub value: String,
}

#[derive(Debug, Deserialize)]
pub struct OpenPeriodRequest {
    pub code: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub due_date: NaiveDate,
}

#[derive(Debug, Serialize)]
pub struct ConsorcioResponse {
    #[serde(flatten)]
    pub consorcio: Consorcio,
}

#[derive(Debug, Serialize)]
pub struct UfsResponse {
    pub ufs: Vec<UnidadFuncional>,
}

#[derive(Debug, Serialize)]
pub struct PropietarioResponse {
    #[serde(flatten)]
    pub propietario: Propietario,
}

#[derive(Debug, Serialize)]
pub struct PropietarioListResponse {
    pub propietarios: Vec<Propietario>,
}

#[derive(Debug, Serialize)]
pub struct PeriodResponse {
    #[serde(flatten)]
    pub period: Period,
}

// ─── DTO → Domain helpers ──────────────────────────────────────────────────

fn parse_tax_id(input: &TaxIdInput) -> Result<TaxId, AppError> {
    match input.tax_type.as_str() {
        "CUIT" => Ok(TaxId::CUIT(input.value.clone())),
        "CUIL" => Ok(TaxId::CUIL(input.value.clone())),
        "DNI" => Ok(TaxId::DNI(input.value.clone())),
        other => Err(AppError::Validation(format!(
            "Invalid tax_id type: {other}. Expected CUIT, CUIL, or DNI"
        ))),
    }
}

fn parse_tax_id_from_path(raw: &str) -> Result<TaxId, AppError> {
    let cleaned: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    let len = cleaned.len();
    match len {
        11 => Ok(TaxId::CUIT(cleaned)),
        8 => Ok(TaxId::DNI(cleaned)),
        _ => Ok(TaxId::CUIT(cleaned)),
    }
}

fn parse_iva_condition(raw: &str) -> Result<IvaCondition, AppError> {
    match raw {
        "RI" => Ok(IvaCondition::ResponsableInscripto),
        "EXENTO" => Ok(IvaCondition::Exento),
        "MONOTRIBUTISTA" => Ok(IvaCondition::Monotributista),
        "CF" => Ok(IvaCondition::ConsumidorFinal),
        "NO_RESPONSABLE" => Ok(IvaCondition::NoResponsable),
        other => Err(AppError::Validation(format!(
            "Invalid iva_condition: {other}. Expected RI, EXENTO, MONOTRIBUTISTA, CF, or NO_RESPONSABLE"
        ))),
    }
}

// ─── Handlers ──────────────────────────────────────────────────────────────

/// GET /api/v1/consorcios — List all consorcios.
#[instrument(skip(state, _user))]
pub async fn list_consorcios(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Query(params): Query<ListConsorciosQuery>,
) -> Result<impl IntoResponse, AppError> {
    let svc = consorcio_svc(&state)?;
    let consorcios = svc.list_all(params.limit, params.offset).await?;
    Ok(Json(consorcios))
}

/// POST /api/v1/consorcios — Create a new consorcio (ADMIN only).
#[instrument(skip(state, _user))]
pub async fn create_consorcio(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Json(body): Json<CreateConsorcioRequest>,
) -> Result<impl IntoResponse, AppError> {
    require_admin(&_user)?;
    let svc = consorcio_svc(&state)?;

    let consorcio = svc
        .create(
            body.cuit,
            body.razon_social,
            body.domicilio,
            body.iva_condition,
            body.admin_matricula,
            body.fiscal_year_start,
            body.late_interest_rate,
            body.round_off_limit,
        )
        .await?;

    Ok((StatusCode::CREATED, Json(consorcio)))
}

/// GET /api/v1/consorcios/{id} — Retrieve a consorcio by ID.
#[instrument(skip(state, _user))]
pub async fn get_consorcio(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Path(id): Path<EntityId>,
) -> Result<impl IntoResponse, AppError> {
    let svc = consorcio_svc(&state)?;
    let consorcio = svc.get(id).await?;
    Ok(Json(consorcio))
}

/// PUT /api/v1/consorcios/{id} — Update consorcio fields (ADMIN only).
#[instrument(skip(state, _user))]
pub async fn update_consorcio(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Path(id): Path<EntityId>,
    Json(body): Json<UpdateConsorcioRequest>,
) -> Result<impl IntoResponse, AppError> {
    require_admin(&_user)?;
    let svc = consorcio_svc(&state)?;

    let consorcio = svc
        .update(
            id,
            body.razon_social,
            body.domicilio,
            body.admin_matricula,
            body.fiscal_year_start,
            body.late_interest_rate,
            body.round_off_limit,
        )
        .await?;

    Ok(Json(consorcio))
}

/// PUT /api/v1/consorcios/{id}/ufs — Configure UFs for a consorcio (ADMIN only).
/// Validates that the sum of percentages equals exactly 100.
#[instrument(skip(state, _user))]
pub async fn configure_ufs(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Path(consorcio_id): Path<EntityId>,
    Json(body): Json<ConfigureUfsRequest>,
) -> Result<impl IntoResponse, AppError> {
    require_admin(&_user)?;
    let svc = consorcio_svc(&state)?;

    let mut ufs = Vec::with_capacity(body.ufs.len());
    for input in body.ufs {
        let code = UfCode::new(input.code)?;
        let percentage = Percentage::new(input.percentage)?;

        let exemptions: Result<Vec<Exemption>, _> = input
            .expense_exemptions
            .into_iter()
            .map(|e| Exemption::new(e.expense_group, e.reason))
            .collect();

        let uf = UnidadFuncional::new(
            Uuid::now_v7(),
            consorcio_id,
            code,
            percentage,
            input.floor,
            input.apartment,
            input.current_owner_id,
            input.current_tenant_id,
            exemptions?,
        )?;

        ufs.push(uf);
    }

    let result = svc.configure_ufs(consorcio_id, ufs).await?;
    Ok((StatusCode::CREATED, Json(UfsResponse { ufs: result })))
}

/// POST /api/v1/consorcios/{id}/propietarios — Register a new propietario (ADMIN only).
#[instrument(skip(state, _user))]
pub async fn register_propietario(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Path(consorcio_id): Path<EntityId>,
    Json(body): Json<RegisterPropietarioRequest>,
) -> Result<impl IntoResponse, AppError> {
    require_admin(&_user)?;
    let svc = propietario_svc(&state)?;

    let tax_id = parse_tax_id(&body.tax_id)?;
    let iva_condition = parse_iva_condition(&body.iva_condition)?;

    let propietario = svc
        .register(
            consorcio_id,
            tax_id,
            body.name,
            body.email,
            body.phone,
            iva_condition,
            body.signature_hash,
        )
        .await?;

    Ok((StatusCode::CREATED, Json(propietario)))
}

/// GET /api/v1/consorcios/{id}/propietarios — List all propietarios for a consorcio.
#[instrument(skip(state, _user))]
pub async fn list_propietarios(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Path(consorcio_id): Path<EntityId>,
) -> Result<impl IntoResponse, AppError> {
    let svc = propietario_svc(&state)?;
    let propietarios = svc.list(consorcio_id).await?;
    Ok(Json(PropietarioListResponse { propietarios }))
}

/// GET /api/v1/consorcios/{id}/propietarios/{tax_id} — Find propietario by tax ID.
#[instrument(skip(state, _user))]
pub async fn find_propietario_by_tax_id(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Path((consorcio_id, raw_tax_id)): Path<(EntityId, String)>,
) -> Result<impl IntoResponse, AppError> {
    let svc = propietario_svc(&state)?;
    let tax_id = parse_tax_id_from_path(&raw_tax_id)?;
    let propietario = svc.find_by_tax_id(consorcio_id, &tax_id).await?;
    Ok(Json(propietario))
}

/// POST /api/v1/consorcios/{id}/periodos — Open a new fiscal period (ADMIN only).
#[instrument(skip(state, _user))]
pub async fn open_period(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Path(consorcio_id): Path<EntityId>,
    Json(body): Json<OpenPeriodRequest>,
) -> Result<impl IntoResponse, AppError> {
    require_admin(&_user)?;
    let svc = period_svc(&state)?;

    let period = svc
        .open(
            consorcio_id,
            body.code,
            body.start_date,
            body.end_date,
            body.due_date,
        )
        .await?;

    Ok((StatusCode::CREATED, Json(period)))
}

/// PUT /api/v1/consorcios/{id}/periodos/{period_id}/close — Close an OPEN period (ADMIN only).
#[instrument(skip(state, _user))]
pub async fn close_period(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Path((_consorcio_id, period_id)): Path<(EntityId, EntityId)>,
) -> Result<impl IntoResponse, AppError> {
    require_admin(&_user)?;
    let svc = period_svc(&state)?;

    let period = svc.close(period_id).await?;
    Ok(Json(period))
}

/// PUT /api/v1/consorcios/{id}/periodos/{period_id}/archive — Archive a CLOSED period (ADMIN only).
#[instrument(skip(state, _user))]
pub async fn archive_period(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Path((_consorcio_id, period_id)): Path<(EntityId, EntityId)>,
) -> Result<impl IntoResponse, AppError> {
    require_admin(&_user)?;
    let svc = period_svc(&state)?;

    let period = svc.archive(period_id).await?;
    Ok(Json(period))
}

// ─── Router ────────────────────────────────────────────────────────────────

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/consorcios", post(create_consorcio).get(list_consorcios))
        .route(
            "/api/v1/consorcios/{id}",
            get(get_consorcio).put(update_consorcio),
        )
        .route("/api/v1/consorcios/{id}/ufs", put(configure_ufs))
        .route(
            "/api/v1/consorcios/{id}/propietarios",
            post(register_propietario).get(list_propietarios),
        )
        .route(
            "/api/v1/consorcios/{id}/propietarios/{tax_id}",
            get(find_propietario_by_tax_id),
        )
        .route(
            "/api/v1/consorcios/{id}/periodos",
            post(open_period),
        )
        .route(
            "/api/v1/consorcios/{id}/periodos/{period_id}/close",
            put(close_period),
        )
        .route(
            "/api/v1/consorcios/{id}/periodos/{period_id}/archive",
            put(archive_period),
        )
}
