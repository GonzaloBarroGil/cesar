use crate::invoices::domain::{AdjustmentReason, InvoiceStatus, InvoiceType, ReceiptType};
use crate::shared::types::{IvaCondition, Money};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

// ─── Invoice line request ───────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateInvoiceLineRequest {
    pub orden: u16,
    pub descripcion: String,
    pub cantidad: Decimal,
    pub unidad_medida: String,
    pub precio_unitario: Money,
    pub alicuota_iva: super::domain::IvaRate,
}

// ─── Tax line request ───────────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateTaxLineRequest {
    pub concepto: String,
    pub importe: Money,
}

// ─── Factura A request ─────────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateFacturaARequest {
    pub consorcio_id: Uuid,
    pub punto_venta: u16,
    pub cae: String,
    pub cae_vencimiento: NaiveDate,
    pub fecha_emision: NaiveDate,
    pub fecha_vencimiento: Option<NaiveDate>,
    pub emisor_cuit: String,
    pub emisor_razon_social: String,
    pub emisor_domicilio: String,
    pub emisor_iibb: Option<String>,
    pub emisor_inicio_actividades: NaiveDate,
    pub receptor_cuit: String,
    pub receptor_razon_social: String,
    pub receptor_domicilio: String,
    pub items: Vec<CreateInvoiceLineRequest>,
    pub otros_impuestos: Vec<CreateTaxLineRequest>,
    pub adicionales_rg: HashMap<String, String>,
    pub leyenda: Option<String>,
    pub qr_code: String,
}

// ─── Factura B request ─────────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateFacturaBRequest {
    pub consorcio_id: Uuid,
    pub punto_venta: u16,
    pub cae: String,
    pub cae_vencimiento: NaiveDate,
    pub fecha_emision: NaiveDate,
    pub fecha_vencimiento: Option<NaiveDate>,
    pub emisor_cuit: String,
    pub emisor_razon_social: String,
    pub emisor_domicilio: String,
    pub emisor_iibb: Option<String>,
    pub emisor_inicio_actividades: NaiveDate,
    pub receptor_cuit: Option<String>,
    pub receptor_razon_social: Option<String>,
    pub receptor_domicilio: Option<String>,
    pub receptor_condicion_iva: IvaCondition,
    pub items: Vec<CreateInvoiceLineRequest>,
    pub otros_impuestos: Vec<CreateTaxLineRequest>,
    pub adicionales_rg: HashMap<String, String>,
    pub leyenda: Option<String>,
    pub qr_code: String,
}

// ─── Factura C request ─────────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateFacturaCRequest {
    pub consorcio_id: Uuid,
    pub punto_venta: u16,
    pub cae: String,
    pub cae_vencimiento: NaiveDate,
    pub fecha_emision: NaiveDate,
    pub fecha_vencimiento: Option<NaiveDate>,
    pub emisor_cuit: String,
    pub emisor_razon_social: String,
    pub emisor_domicilio: String,
    pub emisor_condicion_iva: IvaCondition,
    pub emisor_iibb: Option<String>,
    pub emisor_inicio_actividades: NaiveDate,
    pub receptor_cuit: Option<String>,
    pub receptor_razon_social: Option<String>,
    pub receptor_domicilio: Option<String>,
    pub items: Vec<CreateInvoiceLineRequest>,
    pub otros_impuestos: Vec<CreateTaxLineRequest>,
    pub adicionales_rg: HashMap<String, String>,
    pub leyenda: Option<String>,
    pub qr_code: String,
}

// ─── Nota de Crédito request ───────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateNotaCreditoRequest {
    pub consorcio_id: Uuid,
    pub punto_venta: u16,
    pub cae: String,
    pub cae_vencimiento: NaiveDate,
    pub fecha_emision: NaiveDate,
    pub fecha_vencimiento: Option<NaiveDate>,
    pub emisor_cuit: String,
    pub emisor_razon_social: String,
    pub emisor_domicilio: String,
    pub emisor_iibb: Option<String>,
    pub emisor_inicio_actividades: NaiveDate,
    pub receptor_cuit: Option<String>,
    pub receptor_razon_social: Option<String>,
    pub receptor_domicilio: Option<String>,
    pub receptor_condicion_iva: IvaCondition,
    pub items: Vec<CreateInvoiceLineRequest>,
    pub otros_impuestos: Vec<CreateTaxLineRequest>,
    pub adicionales_rg: HashMap<String, String>,
    pub leyenda: Option<String>,
    pub qr_code: String,
    pub motivo: AdjustmentReason,
}

// ─── Nota de Débito request ────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateNotaDebitoRequest {
    pub consorcio_id: Uuid,
    pub punto_venta: u16,
    pub cae: String,
    pub cae_vencimiento: NaiveDate,
    pub fecha_emision: NaiveDate,
    pub fecha_vencimiento: Option<NaiveDate>,
    pub emisor_cuit: String,
    pub emisor_razon_social: String,
    pub emisor_domicilio: String,
    pub emisor_iibb: Option<String>,
    pub emisor_inicio_actividades: NaiveDate,
    pub receptor_cuit: Option<String>,
    pub receptor_razon_social: Option<String>,
    pub receptor_domicilio: Option<String>,
    pub receptor_condicion_iva: IvaCondition,
    pub items: Vec<CreateInvoiceLineRequest>,
    pub otros_impuestos: Vec<CreateTaxLineRequest>,
    pub adicionales_rg: HashMap<String, String>,
    pub leyenda: Option<String>,
    pub qr_code: String,
    pub motivo: AdjustmentReason,
}

// ─── Recibo request ────────────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateReciboRequest {
    pub consorcio_id: Uuid,
    pub tipo_comprobante: ReceiptType,
    pub punto_venta: u16,
    pub fecha_emision: NaiveDate,
    pub fecha_pago: NaiveDate,
    pub importe_pagado: Money,
    pub medio_pago: String,
    pub factura_asociada_id: Option<Uuid>,
    pub liquidacion_ref: Option<Uuid>,
}

// ─── List invoices query ────────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListInvoicesQuery {
    pub consorcio_id: Option<Uuid>,
    pub tipo: Option<InvoiceType>,
    pub status: Option<InvoiceStatus>,
}

// ─── Response wrapper types ─────────────────────────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct InvoiceResponse {
    pub data: super::domain::Invoice,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct NotaCreditoResponse {
    pub data: super::domain::NotaCredito,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct NotaDebitoResponse {
    pub data: super::domain::NotaDebito,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ReciboResponse {
    pub data: super::domain::Recibo,
}

// ─── Helpers to convert request DTOs into domain InvoiceLine/TaxLine ────────

impl CreateInvoiceLineRequest {
    pub fn into_domain(self, invoice_id: Uuid) -> Result<super::domain::InvoiceLine, super::domain::InvoiceError> {
        super::domain::InvoiceLine::new(
            invoice_id,
            self.orden,
            self.descripcion,
            self.cantidad,
            self.unidad_medida,
            self.precio_unitario,
            self.alicuota_iva,
        )
    }
}

impl CreateTaxLineRequest {
    pub fn into_domain(self) -> Result<super::domain::TaxLine, super::domain::InvoiceError> {
        super::domain::TaxLine::new(self.concepto, self.importe)
    }
}
