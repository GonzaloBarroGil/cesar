use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Json,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tracing::instrument;
use uuid::Uuid;

use crate::debt::domain::{CertificadoDeuda, Liquidacion, LiquidacionStatus};
use crate::shared::{
    auth::AuthenticatedUser,
    error::AppError,
    state::AppState,
    types::{EntityId, YYYYMM},
};

// ─── Request DTOs ────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct GenerateLiquidacionRequest {
    pub period_code: String,
    pub unit_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct GenerateBatchLiquidacionRequest {
    pub period_code: String,
}

#[derive(Debug, Deserialize)]
pub struct ListLiquidacionesQuery {
    pub consorcio_id: Option<Uuid>,
    pub period_code: Option<String>,
    pub unit_id: Option<Uuid>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct GenerateCertificadoRequest {
    pub unit_id: Uuid,
    pub liquidacion_id: Uuid,
    pub administrator_signature: String,
    pub consejo_approval: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListCertificadosQuery {
    pub unit_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct SignCertificadoRequest {
    pub administrator_signature: String,
}

// ─── Response DTOs ───────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct GenerateLiquidacionResponse {
    pub liquidacion: Liquidacion,
}

#[derive(Debug, Serialize)]
pub struct GenerateBatchLiquidacionResponse {
    pub liquidaciones: Vec<Liquidacion>,
    pub count: usize,
}

#[derive(Debug, Serialize)]
pub struct ListLiquidacionesResponse {
    pub liquidaciones: Vec<Liquidacion>,
    pub count: usize,
}

#[derive(Debug, Serialize)]
pub struct GetLiquidacionResponse {
    pub liquidacion: Liquidacion,
}

#[derive(Debug, Serialize)]
pub struct GenerateCertificadoResponse {
    pub certificado: CertificadoDeuda,
}

#[derive(Debug, Serialize)]
pub struct GetCertificadoResponse {
    pub certificado: CertificadoDeuda,
}

#[derive(Debug, Serialize)]
pub struct ListCertificadosResponse {
    pub certificados: Vec<CertificadoDeuda>,
    pub count: usize,
}

#[derive(Debug, Serialize)]
pub struct IssueLiquidacionResponse {
    pub liquidacion: Liquidacion,
}

#[derive(Debug, Serialize)]
pub struct SignCertificadoResponse {
    pub certificado: CertificadoDeuda,
}

// ─── Auth helpers ────────────────────────────────────────────────────────────

fn require_admin(auth: &AuthenticatedUser) -> Result<(), AppError> {
    if auth.role.to_string() == "ADMIN" {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn require_consorcio(auth: &AuthenticatedUser) -> Result<EntityId, AppError> {
    auth.consorcio_id.ok_or(AppError::Forbidden)
}

// ─── Value parsing helpers ───────────────────────────────────────────────────

fn parse_period_code(raw: &str) -> Result<YYYYMM, AppError> {
    YYYYMM::new(raw.to_string()).map_err(|e| AppError::Validation(e.to_string()))
}

fn parse_liquidacion_status(raw: &str) -> Result<LiquidacionStatus, AppError> {
    match raw.to_uppercase().as_str() {
        "DRAFT" => Ok(LiquidacionStatus::Draft),
        "ISSUED" => Ok(LiquidacionStatus::Issued),
        "SETTLED" => Ok(LiquidacionStatus::Settled),
        "CANCELLED" => Ok(LiquidacionStatus::Cancelled),
        other => Err(AppError::Validation(format!(
            "Invalid liquidacion status: {other}"
        ))),
    }
}

fn liquidacion_svc(state: &AppState) -> Result<&crate::debt::service::LiquidacionService, AppError> {
    state.liquidacion_service.as_deref().ok_or_else(|| AppError::Internal("Debt module not yet configured".into()))
}

fn certificado_svc(state: &AppState) -> Result<&crate::debt::service::CertificadoDeudaService, AppError> {
    state.certificado_service.as_deref().ok_or_else(|| AppError::Internal("Debt module not yet configured".into()))
}

fn liquidacion_repo(
    state: &AppState,
) -> Result<&(dyn crate::debt::domain::LiquidacionRepository + 'static), AppError> {
    state.liquidacion_repo.as_deref().ok_or_else(|| AppError::Internal("Debt module not yet configured".into()))
}

fn certificado_repo(
    state: &AppState,
) -> Result<&(dyn crate::debt::domain::CertificadoDeudaRepository + 'static), AppError> {
    state.certificado_repo.as_deref().ok_or_else(|| AppError::Internal("Debt module not yet configured".into()))
}

// ─── Handlers ────────────────────────────────────────────────────────────────

/// POST /api/v1/debt/liquidaciones
///
/// Generate a liquidación for a single unit in a given fiscal period.
/// Requires ADMIN role.
#[instrument(skip(state, _auth, body))]
pub async fn generate_liquidacion(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Json(body): Json<GenerateLiquidacionRequest>,
) -> Result<Json<GenerateLiquidacionResponse>, AppError> {
    require_admin(&_auth)?;
    let consorcio_id = require_consorcio(&_auth)?;
    let period_code = parse_period_code(&body.period_code)?;

    let svc = liquidacion_svc(&state)?;
    let liquidacion = svc
        .generate_liquidacion(consorcio_id, &period_code, body.unit_id)
        .await?;

    Ok(Json(GenerateLiquidacionResponse { liquidacion }))
}

/// POST /api/v1/debt/liquidaciones/batch
///
/// Generate liquidaciones for every active unidad funcional in the consorcio
/// for the given fiscal period.
/// Requires ADMIN role.
#[instrument(skip(state, _auth, body))]
pub async fn generate_liquidacion_batch(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Json(body): Json<GenerateBatchLiquidacionRequest>,
) -> Result<Json<GenerateBatchLiquidacionResponse>, AppError> {
    require_admin(&_auth)?;
    let consorcio_id = require_consorcio(&_auth)?;
    let period_code = parse_period_code(&body.period_code)?;

    let svc = liquidacion_svc(&state)?;
    let liquidaciones = svc
        .generate_for_all_units(consorcio_id, &period_code)
        .await?;

    let count = liquidaciones.len();
    Ok(Json(GenerateBatchLiquidacionResponse {
        liquidaciones,
        count,
    }))
}

/// GET /api/v1/debt/liquidaciones/:id
///
/// Retrieve a single liquidación by its ID.
#[instrument(skip(state))]
pub async fn get_liquidacion(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<GetLiquidacionResponse>, AppError> {
    let repo = liquidacion_repo(&state)?;
    let liquidacion = repo
        .find_by_id(id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Liquidacion {id} not found")))?;

    Ok(Json(GetLiquidacionResponse { liquidacion }))
}

/// GET /api/v1/debt/liquidaciones
///
/// List liquidaciones with optional filters: consorcio_id, period_code,
/// unit_id, status.
#[instrument(skip(state, _auth))]
pub async fn list_liquidaciones(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Query(query): Query<ListLiquidacionesQuery>,
) -> Result<Json<ListLiquidacionesResponse>, AppError> {
    let consorcio_id = query
        .consorcio_id
        .or(_auth.consorcio_id)
        .ok_or(AppError::Forbidden)?;

    let period_code = query
        .period_code
        .as_deref()
        .map(parse_period_code)
        .transpose()?;

    let status = query
        .status
        .as_deref()
        .map(parse_liquidacion_status)
        .transpose()?;

    let repo = liquidacion_repo(&state)?;
    let liquidaciones = repo
        .find_by_consorcio(consorcio_id, period_code.as_ref(), query.unit_id, status)
        .await?;

    let count = liquidaciones.len();
    Ok(Json(ListLiquidacionesResponse {
        liquidaciones,
        count,
    }))
}

/// PUT /api/v1/debt/liquidaciones/:id/issue
///
/// Issue a liquidación — transitions from DRAFT to ISSUED.
/// Requires ADMIN role.
#[instrument(skip(state, _auth))]
pub async fn issue_liquidacion(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<IssueLiquidacionResponse>, AppError> {
    require_admin(&_auth)?;

    let repo = liquidacion_repo(&state)?;
    let mut liquidacion = repo
        .find_by_id(id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Liquidacion {id} not found")))?;

    liquidacion.issue(Utc::now())?;

    let saved = repo.save(&liquidacion).await?;

    Ok(Json(IssueLiquidacionResponse { liquidacion: saved }))
}

/// GET /api/v1/debt/liquidaciones/:id/pdf
///
/// Download a liquidación as PDF. Returns 501 Not Implemented pending
/// PDF generation infrastructure.
#[instrument(skip_all)]
pub async fn download_liquidacion_pdf(
    Path(id): Path<Uuid>,
) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(serde_json::json!({
            "error": {
                "code": "NOT_IMPLEMENTED",
                "message": format!("PDF generation for liquidacion {id} is not yet available")
            }
        })),
    )
}

/// POST /api/v1/debt/certificados
///
/// Generate a certificado de deuda from an issued liquidación.
/// Requires ADMIN role.
#[instrument(skip(state, _auth, body))]
pub async fn generate_certificado(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Json(body): Json<GenerateCertificadoRequest>,
) -> Result<Json<GenerateCertificadoResponse>, AppError> {
    require_admin(&_auth)?;
    let consorcio_id = require_consorcio(&_auth)?;

    let svc = certificado_svc(&state)?;
    let certificado = svc
        .generate_certificado(
            consorcio_id,
            body.unit_id,
            body.liquidacion_id,
            body.administrator_signature,
            body.consejo_approval,
        )
        .await?;

    Ok(Json(GenerateCertificadoResponse { certificado }))
}

/// GET /api/v1/debt/certificados/:id
///
/// Retrieve a single certificado de deuda by its ID.
#[instrument(skip(state))]
pub async fn get_certificado(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<GetCertificadoResponse>, AppError> {
    let repo = certificado_repo(&state)?;
    let certificado = repo
        .find_by_id(id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Certificado {id} not found")))?;

    Ok(Json(GetCertificadoResponse { certificado }))
}

/// GET /api/v1/debt/certificados
///
/// List certificados de deuda for a given unit.
#[instrument(skip(state, _auth))]
pub async fn list_certificados(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Query(query): Query<ListCertificadosQuery>,
) -> Result<Json<ListCertificadosResponse>, AppError> {
    let consorcio_id = require_consorcio(&_auth)?;

    let repo = certificado_repo(&state)?;
    let certificados = repo
        .find_by_unit(consorcio_id, query.unit_id)
        .await?;

    let count = certificados.len();
    Ok(Json(ListCertificadosResponse {
        certificados,
        count,
    }))
}

/// PUT /api/v1/debt/certificados/:id/sign
///
/// Sign a certificado de deuda — adds the administrator signature and
/// re-evaluates `is_executive_title`. Requires ADMIN role.
#[instrument(skip(state, _auth, body))]
pub async fn sign_certificado(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Path(id): Path<Uuid>,
    Json(body): Json<SignCertificadoRequest>,
) -> Result<Json<SignCertificadoResponse>, AppError> {
    require_admin(&_auth)?;

    let repo = certificado_repo(&state)?;
    let mut certificado = repo
        .find_by_id(id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Certificado {id} not found")))?;

    certificado.administrator_signature = body.administrator_signature;
    certificado.is_executive_title = !certificado.administrator_signature.trim().is_empty();

    let saved = repo.save(&certificado).await?;

    Ok(Json(SignCertificadoResponse { certificado: saved }))
}

// ─── Unit tests ──────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_period_code_valid() {
        let result = parse_period_code("202606");
        assert!(result.is_ok());
        let pc = result.unwrap();
        assert_eq!(pc.as_str(), "202606");
    }

    #[test]
    fn parse_period_code_invalid_format() {
        let result = parse_period_code("abc");
        assert!(result.is_err());
    }

    #[test]
    fn parse_period_code_invalid_month() {
        let result = parse_period_code("202613");
        assert!(result.is_err());
    }

    #[test]
    fn parse_liquidacion_status_draft() {
        let result = parse_liquidacion_status("DRAFT");
        assert!(matches!(result, Ok(LiquidacionStatus::Draft)));
    }

    #[test]
    fn parse_liquidacion_status_issued() {
        let result = parse_liquidacion_status("ISSUED");
        assert!(matches!(result, Ok(LiquidacionStatus::Issued)));
    }

    #[test]
    fn parse_liquidacion_status_settled() {
        let result = parse_liquidacion_status("SETTLED");
        assert!(matches!(result, Ok(LiquidacionStatus::Settled)));
    }

    #[test]
    fn parse_liquidacion_status_cancelled() {
        let result = parse_liquidacion_status("CANCELLED");
        assert!(matches!(result, Ok(LiquidacionStatus::Cancelled)));
    }

    #[test]
    fn parse_liquidacion_status_case_insensitive() {
        let result = parse_liquidacion_status("draft");
        assert!(matches!(result, Ok(LiquidacionStatus::Draft)));
    }

    #[test]
    fn parse_liquidacion_status_invalid() {
        let result = parse_liquidacion_status("INVALID");
        assert!(result.is_err());
    }
}
