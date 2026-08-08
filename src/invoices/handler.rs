use axum::{
    extract::{Path, Query, State},
    routing::{get, post, put},
    Json, Router,
};
use uuid::Uuid;

use crate::invoices::domain::ListInvoicesQuery;
use crate::invoices::dto::{
    CreateFacturaARequest, CreateFacturaBRequest, CreateFacturaCRequest,
    CreateNotaCreditoRequest, CreateNotaDebitoRequest, CreateReciboRequest,
    InvoiceResponse, NotaCreditoResponse, NotaDebitoResponse, ReciboResponse,
};
use crate::shared::auth::{AuthenticatedUser, UserRole};
use crate::shared::error::AppError;
use crate::shared::state::AppState;

// ─── Role guards ────────────────────────────────────────────────────────────

fn require_admin(user: &AuthenticatedUser) -> Result<(), AppError> {
    if user.role == UserRole::Admin {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn require_admin_or_accountant(user: &AuthenticatedUser) -> Result<(), AppError> {
    match user.role {
        UserRole::Admin | UserRole::Accountant => Ok(()),
    }
}

// ─── Helpers ────────────────────────────────────────────────────────────────

fn invoice_service(
    state: &AppState,
) -> Result<&crate::invoices::service::InvoiceService, AppError> {
    state
        .invoice_service
        .as_deref()
        .ok_or_else(|| AppError::Internal("Invoice service not initialized".into()))
}

fn nota_service(
    state: &AppState,
) -> Result<&crate::invoices::service::NotaService, AppError> {
    state
        .nota_service
        .as_deref()
        .ok_or_else(|| AppError::Internal("Nota service not initialized".into()))
}

fn recibo_service(
    state: &AppState,
) -> Result<&crate::invoices::service::ReciboService, AppError> {
    state
        .recibo_service
        .as_deref()
        .ok_or_else(|| AppError::Internal("Recibo service not initialized".into()))
}

fn map_items(
    invoice_id: Uuid,
    items: Vec<crate::invoices::dto::CreateInvoiceLineRequest>,
) -> Result<Vec<crate::invoices::domain::InvoiceLine>, AppError> {
    items
        .into_iter()
        .map(|i| i.into_domain(invoice_id).map_err(AppError::from))
        .collect()
}

fn map_tax_lines(
    lines: Vec<crate::invoices::dto::CreateTaxLineRequest>,
) -> Result<Vec<crate::invoices::domain::TaxLine>, AppError> {
    lines
        .into_iter()
        .map(|l| l.into_domain().map_err(AppError::from))
        .collect()
}

// ─── Handlers ───────────────────────────────────────────────────────────────

/// POST /api/v1/invoices/factura-a
#[tracing::instrument(skip(state, user))]
pub async fn create_factura_a(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Json(req): Json<CreateFacturaARequest>,
) -> Result<Json<InvoiceResponse>, AppError> {
    require_admin_or_accountant(&user)?;

    let temp_id = Uuid::now_v7();
    let items = map_items(temp_id, req.items)?;
    let otros_impuestos = map_tax_lines(req.otros_impuestos)?;

    let invoice = invoice_service(&state)?
        .create_factura_a(
            req.consorcio_id,
            req.punto_venta,
            req.cae,
            req.cae_vencimiento,
            req.fecha_emision,
            req.fecha_vencimiento,
            req.emisor_cuit,
            req.emisor_razon_social,
            req.emisor_domicilio,
            req.emisor_iibb,
            req.emisor_inicio_actividades,
            req.receptor_cuit,
            req.receptor_razon_social,
            req.receptor_domicilio,
            items,
            otros_impuestos,
            req.adicionales_rg,
            req.leyenda,
            req.qr_code,
            user.user_id,
        )
        .await?;

    Ok(Json(InvoiceResponse { data: invoice }))
}

/// POST /api/v1/invoices/factura-b
#[tracing::instrument(skip(state, user))]
pub async fn create_factura_b(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Json(req): Json<CreateFacturaBRequest>,
) -> Result<Json<InvoiceResponse>, AppError> {
    require_admin_or_accountant(&user)?;

    let temp_id = Uuid::now_v7();
    let items = map_items(temp_id, req.items)?;
    let otros_impuestos = map_tax_lines(req.otros_impuestos)?;

    let invoice = invoice_service(&state)?
        .create_factura_b(
            req.consorcio_id,
            req.punto_venta,
            req.cae,
            req.cae_vencimiento,
            req.fecha_emision,
            req.fecha_vencimiento,
            req.emisor_cuit,
            req.emisor_razon_social,
            req.emisor_domicilio,
            req.emisor_iibb,
            req.emisor_inicio_actividades,
            req.receptor_cuit,
            req.receptor_razon_social,
            req.receptor_domicilio,
            req.receptor_condicion_iva,
            items,
            otros_impuestos,
            req.adicionales_rg,
            req.leyenda,
            req.qr_code,
            user.user_id,
        )
        .await?;

    Ok(Json(InvoiceResponse { data: invoice }))
}

/// POST /api/v1/invoices/factura-c
#[tracing::instrument(skip(state, user))]
pub async fn create_factura_c(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Json(req): Json<CreateFacturaCRequest>,
) -> Result<Json<InvoiceResponse>, AppError> {
    require_admin_or_accountant(&user)?;

    let temp_id = Uuid::now_v7();
    let items = map_items(temp_id, req.items)?;
    let otros_impuestos = map_tax_lines(req.otros_impuestos)?;

    let invoice = invoice_service(&state)?
        .create_factura_c(
            req.consorcio_id,
            req.punto_venta,
            req.cae,
            req.cae_vencimiento,
            req.fecha_emision,
            req.fecha_vencimiento,
            req.emisor_cuit,
            req.emisor_razon_social,
            req.emisor_domicilio,
            req.emisor_condicion_iva,
            req.emisor_iibb,
            req.emisor_inicio_actividades,
            req.receptor_cuit,
            req.receptor_razon_social,
            req.receptor_domicilio,
            items,
            otros_impuestos,
            req.adicionales_rg,
            req.leyenda,
            req.qr_code,
            user.user_id,
        )
        .await?;

    Ok(Json(InvoiceResponse { data: invoice }))
}

/// GET /api/v1/invoices/:id
#[tracing::instrument(skip(state))]
pub async fn get_invoice(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<InvoiceResponse>, AppError> {
    let invoice = invoice_service(&state)?.get(id).await?;
    Ok(Json(InvoiceResponse { data: invoice }))
}

/// GET /api/v1/invoices/cae/:cae
#[tracing::instrument(skip(state))]
pub async fn get_invoice_by_cae(
    State(state): State<AppState>,
    Path(cae): Path<String>,
) -> Result<Json<InvoiceResponse>, AppError> {
    let invoice = invoice_service(&state)?.get_by_cae(&cae).await?;
    Ok(Json(InvoiceResponse { data: invoice }))
}

/// GET /api/v1/invoices
#[tracing::instrument(skip(state))]
pub async fn list_invoices(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Query(q): Query<crate::invoices::dto::ListInvoicesQuery>,
) -> Result<Json<Vec<InvoiceResponse>>, AppError> {
    let domain_query = ListInvoicesQuery {
        consorcio_id: q.consorcio_id,
        tipo: q.tipo,
        status: q.status,
    };

    let invoices = invoice_service(&state)?.list(&domain_query).await?;
    let responses: Vec<InvoiceResponse> = invoices
        .into_iter()
        .map(|i| InvoiceResponse { data: i })
        .collect();
    Ok(Json(responses))
}

/// PUT /api/v1/invoices/:id/anular
#[tracing::instrument(skip(state, user))]
pub async fn anular_invoice(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<InvoiceResponse>, AppError> {
    require_admin(&user)?;

    let invoice = invoice_service(&state)?.anular(id).await?;
    Ok(Json(InvoiceResponse { data: invoice }))
}

/// POST /api/v1/invoices/:id/nota-credito
#[tracing::instrument(skip(state, user))]
pub async fn create_nota_credito(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(original_invoice_id): Path<Uuid>,
    Json(req): Json<CreateNotaCreditoRequest>,
) -> Result<Json<NotaCreditoResponse>, AppError> {
    require_admin_or_accountant(&user)?;

    // Look up the original invoice to extract comprobante_asociado fields
    let original = invoice_service(&state)?.get(original_invoice_id).await?;

    let temp_id = Uuid::now_v7();
    let items = map_items(temp_id, req.items)?;
    let otros_impuestos = map_tax_lines(req.otros_impuestos)?;

    let nc = nota_service(&state)?
        .create_nota_credito(
            req.consorcio_id,
            req.punto_venta,
            req.cae,
            req.cae_vencimiento,
            req.fecha_emision,
            req.fecha_vencimiento,
            req.emisor_cuit,
            req.emisor_razon_social,
            req.emisor_domicilio,
            req.emisor_iibb,
            req.emisor_inicio_actividades,
            req.receptor_cuit,
            req.receptor_razon_social,
            req.receptor_domicilio,
            req.receptor_condicion_iva,
            items,
            otros_impuestos,
            req.adicionales_rg,
            req.leyenda,
            req.qr_code,
            original.tipo_comprobante,
            original.punto_venta.as_u16(),
            original.numero_comprobante,
            req.motivo,
            user.user_id,
        )
        .await?;

    Ok(Json(NotaCreditoResponse { data: nc }))
}

/// PUT /api/v1/invoices/nota-credito/:id/anular
#[tracing::instrument(skip(state, user))]
pub async fn anular_nota_credito(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<NotaCreditoResponse>, AppError> {
    require_admin(&user)?;

    let nc = nota_service(&state)?.anular_nota_credito(id).await?;
    Ok(Json(NotaCreditoResponse { data: nc }))
}

/// POST /api/v1/invoices/:id/nota-debito
#[tracing::instrument(skip(state, user))]
pub async fn create_nota_debito(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(original_invoice_id): Path<Uuid>,
    Json(req): Json<CreateNotaDebitoRequest>,
) -> Result<Json<NotaDebitoResponse>, AppError> {
    require_admin_or_accountant(&user)?;

    // Look up the original invoice to extract comprobante_asociado fields
    let original = invoice_service(&state)?.get(original_invoice_id).await?;

    let temp_id = Uuid::now_v7();
    let items = map_items(temp_id, req.items)?;
    let otros_impuestos = map_tax_lines(req.otros_impuestos)?;

    let nd = nota_service(&state)?
        .create_nota_debito(
            req.consorcio_id,
            req.punto_venta,
            req.cae,
            req.cae_vencimiento,
            req.fecha_emision,
            req.fecha_vencimiento,
            req.emisor_cuit,
            req.emisor_razon_social,
            req.emisor_domicilio,
            req.emisor_iibb,
            req.emisor_inicio_actividades,
            req.receptor_cuit,
            req.receptor_razon_social,
            req.receptor_domicilio,
            req.receptor_condicion_iva,
            items,
            otros_impuestos,
            req.adicionales_rg,
            req.leyenda,
            req.qr_code,
            original.tipo_comprobante,
            original.punto_venta.as_u16(),
            original.numero_comprobante,
            req.motivo,
            user.user_id,
        )
        .await?;

    Ok(Json(NotaDebitoResponse { data: nd }))
}

/// PUT /api/v1/invoices/nota-debito/:id/anular
#[tracing::instrument(skip(state, user))]
pub async fn anular_nota_debito(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<NotaDebitoResponse>, AppError> {
    require_admin(&user)?;

    let nd = nota_service(&state)?.anular_nota_debito(id).await?;
    Ok(Json(NotaDebitoResponse { data: nd }))
}

/// POST /api/v1/recibos
#[tracing::instrument(skip(state, user))]
pub async fn create_recibo(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Json(req): Json<CreateReciboRequest>,
) -> Result<Json<ReciboResponse>, AppError> {
    require_admin_or_accountant(&user)?;

    let recibo = recibo_service(&state)?
        .create_recibo(
            req.consorcio_id,
            req.tipo_comprobante,
            req.punto_venta,
            req.fecha_emision,
            req.fecha_pago,
            req.importe_pagado,
            req.medio_pago,
            req.factura_asociada_id,
            req.liquidacion_ref,
        )
        .await?;

    Ok(Json(ReciboResponse { data: recibo }))
}

/// GET /api/v1/recibos/:id
#[tracing::instrument(skip(state))]
pub async fn get_recibo(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ReciboResponse>, AppError> {
    let recibo = recibo_service(&state)?.get(id).await?;
    Ok(Json(ReciboResponse { data: recibo }))
}

/// PUT /api/v1/recibos/:id/anular
#[tracing::instrument(skip(state, user))]
pub async fn anular_recibo(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ReciboResponse>, AppError> {
    require_admin(&user)?;

    let recibo = recibo_service(&state)?.anular(id).await?;
    Ok(Json(ReciboResponse { data: recibo }))
}

// ─── Router ─────────────────────────────────────────────────────────────────

/// Builds the invoices router. All routes are mounted under `/api/v1`.
pub fn router() -> Router<AppState> {
    Router::new()
        // Factura creation
        .route("/api/v1/invoices/factura-a", post(create_factura_a))
        .route("/api/v1/invoices/factura-b", post(create_factura_b))
        .route("/api/v1/invoices/factura-c", post(create_factura_c))
        // Invoice retrieval
        .route("/api/v1/invoices", get(list_invoices))
        .route("/api/v1/invoices/cae/{cae}", get(get_invoice_by_cae))
        .route("/api/v1/invoices/{id}/anular", put(anular_invoice))
        // Nota de Crédito
        .route(
            "/api/v1/invoices/nota-credito/{id}/anular",
            put(anular_nota_credito),
        )
        .route("/api/v1/invoices/{id}/nota-credito", post(create_nota_credito))
        // Nota de Débito
        .route(
            "/api/v1/invoices/nota-debito/{id}/anular",
            put(anular_nota_debito),
        )
        .route("/api/v1/invoices/{id}/nota-debito", post(create_nota_debito))
        // Invoice by ID (last so it doesn't conflict with prefixed routes)
        .route("/api/v1/invoices/{id}", get(get_invoice))
        // Recibos
        .route("/api/v1/recibos", post(create_recibo))
        .route("/api/v1/recibos/{id}", get(get_recibo))
        .route("/api/v1/recibos/{id}/anular", put(anular_recibo))
}

// ─── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_admin_rejects_accountant() {
        let user = AuthenticatedUser {
            user_id: Uuid::now_v7(),
            username: "test".into(),
            role: UserRole::Accountant,
            consorcio_id: None,
        };
        assert!(require_admin(&user).is_err());
    }

    #[test]
    fn require_admin_accepts_admin() {
        let user = AuthenticatedUser {
            user_id: Uuid::now_v7(),
            username: "admin".into(),
            role: UserRole::Admin,
            consorcio_id: None,
        };
        assert!(require_admin(&user).is_ok());
    }

    #[test]
    fn require_admin_or_accountant_accepts_accountant() {
        let user = AuthenticatedUser {
            user_id: Uuid::now_v7(),
            username: "test".into(),
            role: UserRole::Accountant,
            consorcio_id: None,
        };
        assert!(require_admin_or_accountant(&user).is_ok());
    }

    #[test]
    fn require_admin_or_accountant_accepts_admin() {
        let user = AuthenticatedUser {
            user_id: Uuid::now_v7(),
            username: "admin".into(),
            role: UserRole::Admin,
            consorcio_id: None,
        };
        assert!(require_admin_or_accountant(&user).is_ok());
    }
}
