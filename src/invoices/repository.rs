use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{PgPool, QueryBuilder, Row};
use uuid::Uuid;

use crate::invoices::domain::{
    AdjustmentReason, CAE, Invoice, InvoiceError, InvoiceLine, InvoiceRepository,
    InvoiceStatus, InvoiceType, IvaRate, ListInvoicesQuery, NotaCredito, NotaDebito,
    PuntoVenta, Recibo, ReciboRepository, ReciboStatus, ReceiptType, TaxLine,
};
use crate::shared::types::{CUIT, IvaCondition, Money};

// ─── DB Row Types ───────────────────────────────────────────────────────────

#[derive(Debug, sqlx::FromRow)]
#[allow(dead_code)]
struct InvoiceRow {
    id: Uuid,
    version: i32,
    consorcio_id: Uuid,
    tipo_comprobante: String,
    punto_venta: i32,
    numero_comprobante: i32,
    cae: String,
    cae_vencimiento: NaiveDate,
    fecha_emision: NaiveDate,
    fecha_vencimiento: Option<NaiveDate>,
    emisor_cuit: String,
    emisor_razon_social: String,
    emisor_domicilio: String,
    emisor_condicion_iva: String,
    emisor_iibb: Option<String>,
    emisor_inicio_actividades: NaiveDate,
    receptor_cuit: Option<String>,
    receptor_razon_social: Option<String>,
    receptor_domicilio: Option<String>,
    receptor_condicion_iva: String,
    neto_gravado_21_cents: i64,
    iva_21_cents: i64,
    neto_gravado_105_cents: i64,
    iva_105_cents: i64,
    neto_gravado_27_cents: i64,
    iva_27_cents: i64,
    neto_exento_cents: i64,
    neto_no_gravado_cents: i64,
    otros_impuestos: serde_json::Value,
    importe_total_cents: i64,
    iva_contenido_cents: i64,
    qr_code: String,
    adicionales_rg: serde_json::Value,
    leyenda: Option<String>,
    status: String,
    hash: String,
    created_at: DateTime<Utc>,
    created_by: Uuid,
    tombstone: bool,
}

#[derive(Debug, sqlx::FromRow)]
struct InvoiceLineRow {
    id: Uuid,
    invoice_id: Uuid,
    orden: i16,
    descripcion: String,
    cantidad: Decimal,
    unidad_medida: String,
    precio_unitario_cents: i64,
    subtotal_cents: i64,
    alicuota_iva: String,
    importe_iva_cents: i64,
}

#[derive(Debug, sqlx::FromRow)]
#[allow(dead_code)]
struct NotaRow {
    id: Uuid,
    version: i32,
    consorcio_id: Uuid,
    nota_type: String,
    invoice_id: Uuid,
    comprobante_asociado_tipo: String,
    comprobante_asociado_pv: i32,
    comprobante_asociado_numero: i32,
    motivo: String,
    status: String,
    hash: String,
    created_at: DateTime<Utc>,
    created_by: Uuid,
    tombstone: bool,
}

#[derive(Debug, sqlx::FromRow)]
#[allow(dead_code)]
struct ReciboRow {
    id: Uuid,
    version: i32,
    consorcio_id: Uuid,
    tipo_comprobante: String,
    punto_venta: i32,
    numero_comprobante: i32,
    fecha_emision: NaiveDate,
    fecha_pago: NaiveDate,
    importe_pagado_cents: i64,
    medio_pago: String,
    factura_asociada_id: Option<Uuid>,
    liquidacion_ref: Option<Uuid>,
    status: String,
    hash: String,
    created_at: DateTime<Utc>,
    tombstone: bool,
}

// ─── Money ↔ cents ─────────────────────────────────────────────────────────

fn cents_to_money(cents: i64) -> Money {
    Money::ars(Decimal::from(cents) / Decimal::from(100))
}

fn money_to_cents(money: &Money) -> i64 {
    let cents = (money.amount * Decimal::from(100)).round_dp(0);
    i64::try_from(cents).expect("Money amount should be convertible to i64 cents")
}

// ─── Enum Conversions ──────────────────────────────────────────────────────

fn invoice_type_from_db(s: &str) -> InvoiceType {
    match s {
        "001" => InvoiceType::FacturaA,
        "006" => InvoiceType::FacturaB,
        "011" => InvoiceType::FacturaC,
        "051" => InvoiceType::FacturaARet,
        other => panic!("invalid invoice_type from DB: {other}"),
    }
}

fn invoice_type_to_db(t: InvoiceType) -> &'static str {
    match t {
        InvoiceType::FacturaA => "001",
        InvoiceType::FacturaB => "006",
        InvoiceType::FacturaC => "011",
        InvoiceType::FacturaARet => "051",
    }
}

fn invoice_status_from_db(s: &str) -> InvoiceStatus {
    match s {
        "ACTIVA" => InvoiceStatus::Activa,
        "ANULADA" => InvoiceStatus::Anulada,
        other => panic!("invalid invoice_status from DB: {other}"),
    }
}

fn invoice_status_to_db(status: InvoiceStatus) -> &'static str {
    match status {
        InvoiceStatus::Activa => "ACTIVA",
        InvoiceStatus::Anulada => "ANULADA",
    }
}

fn iva_rate_from_db(s: &str) -> IvaRate {
    match s {
        "21" => IvaRate::Veintiuno,
        "10_5" => IvaRate::DiezComaCinco,
        "27" => IvaRate::Veintisiete,
        "0" => IvaRate::Cero,
        "EXENTO" => IvaRate::Exento,
        other => panic!("invalid iva_rate from DB: {other}"),
    }
}

fn iva_rate_to_db(rate: IvaRate) -> &'static str {
    match rate {
        IvaRate::Veintiuno => "21",
        IvaRate::DiezComaCinco => "10_5",
        IvaRate::Veintisiete => "27",
        IvaRate::Cero => "0",
        IvaRate::Exento => "EXENTO",
    }
}

fn recibo_type_from_db(s: &str) -> ReceiptType {
    match s {
        "009" => ReceiptType::ReciboB,
        "015" => ReceiptType::ReciboC,
        other => panic!("invalid recibo_type from DB: {other}"),
    }
}

fn recibo_type_to_db(t: ReceiptType) -> &'static str {
    match t {
        ReceiptType::ReciboB => "009",
        ReceiptType::ReciboC => "015",
    }
}

fn recibo_status_from_db(s: &str) -> ReciboStatus {
    match s {
        "ACTIVO" => ReciboStatus::Activo,
        "ANULADO" => ReciboStatus::Anulado,
        other => panic!("invalid recibo_status from DB: {other}"),
    }
}

fn recibo_status_to_db(status: ReciboStatus) -> &'static str {
    match status {
        ReciboStatus::Activo => "ACTIVO",
        ReciboStatus::Anulado => "ANULADO",
    }
}

fn adjustment_reason_from_db(s: &str) -> AdjustmentReason {
    match s {
        "RETURN" => AdjustmentReason::Return,
        "DISCOUNT" => AdjustmentReason::Discount,
        "CANCELLATION" => AdjustmentReason::Cancellation,
        "ERROR" => AdjustmentReason::Error,
        "POST_BILLING_DISCOUNT" => AdjustmentReason::PostBillingDiscount,
        "ADDITIONAL_CHARGE" => AdjustmentReason::AdditionalCharge,
        "PRICE_ADJUSTMENT" => AdjustmentReason::PriceAdjustment,
        "INTEREST" => AdjustmentReason::Interest,
        "OTHER" => AdjustmentReason::Other,
        other => panic!("invalid adjustment_reason from DB: {other}"),
    }
}

fn adjustment_reason_to_db(r: AdjustmentReason) -> &'static str {
    match r {
        AdjustmentReason::Return => "RETURN",
        AdjustmentReason::Discount => "DISCOUNT",
        AdjustmentReason::Cancellation => "CANCELLATION",
        AdjustmentReason::Error => "ERROR",
        AdjustmentReason::PostBillingDiscount => "POST_BILLING_DISCOUNT",
        AdjustmentReason::AdditionalCharge => "ADDITIONAL_CHARGE",
        AdjustmentReason::PriceAdjustment => "PRICE_ADJUSTMENT",
        AdjustmentReason::Interest => "INTEREST",
        AdjustmentReason::Other => "OTHER",
    }
}

#[allow(dead_code)]
fn nota_status_from_db(s: &str) -> InvoiceStatus {
    match s {
        "ACTIVA" => InvoiceStatus::Activa,
        "ANULADA" => InvoiceStatus::Anulada,
        other => panic!("invalid nota_status from DB: {other}"),
    }
}

fn nota_status_to_db(status: InvoiceStatus) -> &'static str {
    match status {
        InvoiceStatus::Activa => "ACTIVA",
        InvoiceStatus::Anulada => "ANULADA",
    }
}

#[allow(dead_code)]
fn nota_type_to_db(is_credito: bool) -> &'static str {
    if is_credito { "CREDITO" } else { "DEBITO" }
}

// ─── Row → Domain Conversions ──────────────────────────────────────────────

fn row_to_invoice_line(row: &InvoiceLineRow) -> InvoiceLine {
    InvoiceLine::reconstruct(
        row.id,
        row.invoice_id,
        row.orden as u16,
        row.descripcion.clone(),
        row.cantidad,
        row.unidad_medida.clone(),
        cents_to_money(row.precio_unitario_cents),
        cents_to_money(row.subtotal_cents),
        iva_rate_from_db(&row.alicuota_iva),
        cents_to_money(row.importe_iva_cents),
    )
    .expect("invalid InvoiceLine from DB")
}

fn parse_tax_lines(json: &serde_json::Value) -> Vec<TaxLine> {
    let arr = json.as_array().cloned().unwrap_or_default();
    arr.into_iter()
        .filter_map(|v| {
            let concepto = v.get("concepto")?.as_str()?.to_string();
            let importe_cents = v.get("importe_cents")?.as_i64()?;
            Some(TaxLine {
                concepto,
                importe: cents_to_money(importe_cents),
            })
        })
        .collect()
}

fn tax_lines_to_json(lines: &[TaxLine]) -> serde_json::Value {
    let arr: Vec<serde_json::Value> = lines
        .iter()
        .map(|t| {
            serde_json::json!({
                "concepto": t.concepto,
                "importe_cents": money_to_cents(&t.importe),
            })
        })
        .collect();
    serde_json::Value::Array(arr)
}

fn parse_adicionales_rg(json: &serde_json::Value) -> HashMap<String, String> {
    json.as_object()
        .map(|obj| {
            obj.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

fn adicionales_rg_to_json(map: &HashMap<String, String>) -> serde_json::Value {
    serde_json::to_value(map).unwrap_or_default()
}

fn row_to_invoice(row: &InvoiceRow, lines: Vec<InvoiceLine>) -> Invoice {
    let receptor_cuit = row
        .receptor_cuit
        .as_ref()
        .map(|c| CUIT::new(c.clone()).expect("invalid receptor_cuit from DB"));

    Invoice::reconstruct(
        row.id,
        row.consorcio_id,
        invoice_type_from_db(&row.tipo_comprobante),
        PuntoVenta::new(row.punto_venta as u16).expect("invalid punto_venta from DB"),
        row.numero_comprobante as u32,
        CAE::new(row.cae.clone()).expect("invalid cae from DB"),
        row.cae_vencimiento,
        row.fecha_emision,
        row.fecha_vencimiento,
        CUIT::new(row.emisor_cuit.clone()).expect("invalid emisor_cuit from DB"),
        row.emisor_razon_social.clone(),
        row.emisor_domicilio.clone(),
        IvaCondition::from_code(&row.emisor_condicion_iva)
            .expect("invalid emisor_condicion_iva from DB"),
        row.emisor_iibb.clone(),
        row.emisor_inicio_actividades,
        receptor_cuit,
        row.receptor_razon_social.clone(),
        row.receptor_domicilio.clone(),
        IvaCondition::from_code(&row.receptor_condicion_iva)
            .expect("invalid receptor_condicion_iva from DB"),
        lines,
        cents_to_money(row.neto_gravado_21_cents),
        cents_to_money(row.iva_21_cents),
        cents_to_money(row.neto_gravado_105_cents),
        cents_to_money(row.iva_105_cents),
        cents_to_money(row.neto_gravado_27_cents),
        cents_to_money(row.iva_27_cents),
        cents_to_money(row.neto_exento_cents),
        cents_to_money(row.neto_no_gravado_cents),
        parse_tax_lines(&row.otros_impuestos),
        cents_to_money(row.importe_total_cents),
        cents_to_money(row.iva_contenido_cents),
        row.qr_code.clone(),
        parse_adicionales_rg(&row.adicionales_rg),
        row.leyenda.clone(),
        invoice_status_from_db(&row.status),
        row.hash.clone(),
        row.version as u32,
        row.created_at,
        row.created_by,
        row.tombstone,
    )
    .expect("invalid Invoice from DB")
}

fn row_to_recibo(row: &ReciboRow) -> Recibo {
    Recibo::reconstruct(
        row.id,
        row.consorcio_id,
        recibo_type_from_db(&row.tipo_comprobante),
        PuntoVenta::new(row.punto_venta as u16).expect("invalid punto_venta from DB"),
        row.numero_comprobante as u32,
        row.fecha_emision,
        row.fecha_pago,
        cents_to_money(row.importe_pagado_cents),
        row.medio_pago.clone(),
        row.factura_asociada_id,
        row.liquidacion_ref,
        recibo_status_from_db(&row.status),
        row.hash.clone(),
        row.version as u32,
        row.created_at,
        row.tombstone,
    )
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgInvoiceRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgInvoiceRepository {
    pool: PgPool,
}

impl PgInvoiceRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn fetch_invoice_lines(&self, invoice_id: Uuid) -> Result<Vec<InvoiceLine>, InvoiceError> {
        let rows = sqlx::query_as::<_, InvoiceLineRow>(
            r#"SELECT id, invoice_id, orden, descripcion, cantidad, unidad_medida,
                      precio_unitario_cents, subtotal_cents, alicuota_iva, importe_iva_cents
               FROM invoice_lines
               WHERE invoice_id = $1
               ORDER BY orden"#,
        )
        .bind(invoice_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_invoice_line).collect())
    }

    async fn insert_invoice_lines(
        &self,
        invoice_id: Uuid,
        lines: &[InvoiceLine],
    ) -> Result<(), InvoiceError> {
        for line in lines {
            sqlx::query(
                r#"INSERT INTO invoice_lines (
                       id, invoice_id, orden, descripcion, cantidad, unidad_medida,
                       precio_unitario_cents, subtotal_cents, alicuota_iva, importe_iva_cents
                   ) VALUES (
                       $1, $2, $3, $4, $5, $6, $7, $8, $9::iva_rate, $10
                   )
                   ON CONFLICT (id) DO NOTHING"#,
            )
            .bind(line.id)
            .bind(invoice_id)
            .bind(line.orden as i16)
            .bind(&line.descripcion)
            .bind(line.cantidad)
            .bind(&line.unidad_medida)
            .bind(money_to_cents(&line.precio_unitario))
            .bind(money_to_cents(&line.subtotal))
            .bind(iva_rate_to_db(line.alicuota_iva))
            .bind(money_to_cents(&line.importe_iva))
            .execute(&self.pool)
            .await
            .map_err(|e| InvoiceError::Database(e.to_string()))?;
        }
        Ok(())
    }

    async fn insert_invoice_row(&self, invoice: &Invoice) -> Result<(), InvoiceError> {
        sqlx::query(
            r#"INSERT INTO invoices (
                   id, version, consorcio_id, tipo_comprobante, punto_venta,
                   numero_comprobante, cae, cae_vencimiento, fecha_emision,
                   fecha_vencimiento, emisor_cuit, emisor_razon_social, emisor_domicilio,
                   emisor_condicion_iva, emisor_iibb, emisor_inicio_actividades,
                   receptor_cuit, receptor_razon_social, receptor_domicilio,
                   receptor_condicion_iva, neto_gravado_21_cents, iva_21_cents,
                   neto_gravado_105_cents, iva_105_cents, neto_gravado_27_cents,
                   iva_27_cents, neto_exento_cents, neto_no_gravado_cents,
                   otros_impuestos, importe_total_cents, iva_contenido_cents,
                   qr_code, adicionales_rg, leyenda, status, hash, created_at,
                   created_by, tombstone
               ) VALUES (
                   $1, $2, $3, $4::invoice_type, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14,
                   $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, $27, $28,
                   $29, $30, $31, $32, $33, $34, $35, $36, $37
               )
               ON CONFLICT (id, version) DO NOTHING"#,
        )
        .bind(invoice.id)
        .bind(invoice.version as i32)
        .bind(invoice.consorcio_id)
        .bind(invoice_type_to_db(invoice.tipo_comprobante))
        .bind(invoice.punto_venta.as_u16() as i32)
        .bind(invoice.numero_comprobante as i32)
        .bind(invoice.cae.as_str())
        .bind(invoice.cae_vencimiento)
        .bind(invoice.fecha_emision)
        .bind(invoice.fecha_vencimiento)
        .bind(invoice.emisor_cuit.as_str())
        .bind(&invoice.emisor_razon_social)
        .bind(&invoice.emisor_domicilio)
        .bind(invoice.emisor_condicion_iva.to_string())
        .bind(&invoice.emisor_iibb)
        .bind(invoice.emisor_inicio_actividades)
        .bind(invoice.receptor_cuit.as_ref().map(|c| c.as_str()))
        .bind(&invoice.receptor_razon_social)
        .bind(&invoice.receptor_domicilio)
        .bind(invoice.receptor_condicion_iva.to_string())
        .bind(money_to_cents(&invoice.neto_gravado_21))
        .bind(money_to_cents(&invoice.iva_21))
        .bind(money_to_cents(&invoice.neto_gravado_105))
        .bind(money_to_cents(&invoice.iva_105))
        .bind(money_to_cents(&invoice.neto_gravado_27))
        .bind(money_to_cents(&invoice.iva_27))
        .bind(money_to_cents(&invoice.neto_exento))
        .bind(money_to_cents(&invoice.neto_no_gravado))
        .bind(&tax_lines_to_json(&invoice.otros_impuestos))
        .bind(money_to_cents(&invoice.importe_total))
        .bind(money_to_cents(&invoice.iva_contenido))
        .bind(&invoice.qr_code)
        .bind(&adicionales_rg_to_json(&invoice.adicionales_rg))
        .bind(&invoice.leyenda)
        .bind(invoice_status_to_db(invoice.status))
        .bind(&invoice.hash)
        .bind(invoice.created_at)
        .bind(invoice.created_by)
        .bind(invoice.tombstone)
        .execute(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        Ok(())
    }
}

#[async_trait]
impl InvoiceRepository for PgInvoiceRepository {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Invoice>, InvoiceError> {
        let row = sqlx::query_as::<_, InvoiceRow>(
            r#"SELECT id, version, consorcio_id, tipo_comprobante, punto_venta,
                      numero_comprobante, cae, cae_vencimiento, fecha_emision,
                      fecha_vencimiento, emisor_cuit, emisor_razon_social, emisor_domicilio,
                      emisor_condicion_iva, emisor_iibb, emisor_inicio_actividades,
                      receptor_cuit, receptor_razon_social, receptor_domicilio,
                      receptor_condicion_iva, neto_gravado_21_cents, iva_21_cents,
                      neto_gravado_105_cents, iva_105_cents, neto_gravado_27_cents,
                      iva_27_cents, neto_exento_cents, neto_no_gravado_cents,
                      otros_impuestos, importe_total_cents, iva_contenido_cents,
                      qr_code, adicionales_rg, leyenda, status, hash, created_at,
                      created_by, tombstone
               FROM invoices
               WHERE id = $1
               ORDER BY version DESC
               LIMIT 1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        match row {
            Some(r) => {
                let lines = self.fetch_invoice_lines(r.id).await?;
                Ok(Some(row_to_invoice(&r, lines)))
            }
            None => Ok(None),
        }
    }

    async fn find_by_cae(&self, cae: &CAE) -> Result<Option<Invoice>, InvoiceError> {
        let row = sqlx::query_as::<_, InvoiceRow>(
            r#"SELECT DISTINCT ON (id) id, version, consorcio_id, tipo_comprobante, punto_venta,
                      numero_comprobante, cae, cae_vencimiento, fecha_emision,
                      fecha_vencimiento, emisor_cuit, emisor_razon_social, emisor_domicilio,
                      emisor_condicion_iva, emisor_iibb, emisor_inicio_actividades,
                      receptor_cuit, receptor_razon_social, receptor_domicilio,
                      receptor_condicion_iva, neto_gravado_21_cents, iva_21_cents,
                      neto_gravado_105_cents, iva_105_cents, neto_gravado_27_cents,
                      iva_27_cents, neto_exento_cents, neto_no_gravado_cents,
                      otros_impuestos, importe_total_cents, iva_contenido_cents,
                      qr_code, adicionales_rg, leyenda, status, hash, created_at,
                      created_by, tombstone
               FROM invoices
               WHERE cae = $1
               ORDER BY id, version DESC"#,
        )
        .bind(cae.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        match row {
            Some(r) => {
                let lines = self.fetch_invoice_lines(r.id).await?;
                Ok(Some(row_to_invoice(&r, lines)))
            }
            None => Ok(None),
        }
    }

    async fn find_by_tipo_pv_numero(
        &self,
        tipo: InvoiceType,
        punto_venta: PuntoVenta,
        numero: u32,
    ) -> Result<Option<Invoice>, InvoiceError> {
        let tipo_str = invoice_type_to_db(tipo);
        let row = sqlx::query_as::<_, InvoiceRow>(
            r#"SELECT DISTINCT ON (id) id, version, consorcio_id, tipo_comprobante, punto_venta,
                      numero_comprobante, cae, cae_vencimiento, fecha_emision,
                      fecha_vencimiento, emisor_cuit, emisor_razon_social, emisor_domicilio,
                      emisor_condicion_iva, emisor_iibb, emisor_inicio_actividades,
                      receptor_cuit, receptor_razon_social, receptor_domicilio,
                      receptor_condicion_iva, neto_gravado_21_cents, iva_21_cents,
                      neto_gravado_105_cents, iva_105_cents, neto_gravado_27_cents,
                      iva_27_cents, neto_exento_cents, neto_no_gravado_cents,
                      otros_impuestos, importe_total_cents, iva_contenido_cents,
                      qr_code, adicionales_rg, leyenda, status, hash, created_at,
                      created_by, tombstone
               FROM invoices
               WHERE tipo_comprobante = $1::invoice_type
                 AND punto_venta = $2
                 AND numero_comprobante = $3
               ORDER BY id, version DESC"#,
        )
        .bind(tipo_str)
        .bind(punto_venta.as_u16() as i32)
        .bind(numero as i32)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        match row {
            Some(r) => {
                let lines = self.fetch_invoice_lines(r.id).await?;
                Ok(Some(row_to_invoice(&r, lines)))
            }
            None => Ok(None),
        }
    }

    async fn find_nota_credito_by_id(
        &self,
        id: Uuid,
    ) -> Result<Option<NotaCredito>, InvoiceError> {
        let nota_row = sqlx::query_as::<_, NotaRow>(
            r#"SELECT id, version, consorcio_id, nota_type, invoice_id,
                      comprobante_asociado_tipo, comprobante_asociado_pv,
                      comprobante_asociado_numero, motivo, status, hash,
                      created_at, created_by, tombstone
               FROM notas_credito_debito
               WHERE id = $1 AND nota_type = 'CREDITO'
               ORDER BY version DESC
               LIMIT 1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        match nota_row {
            Some(nr) => {
                let invoice = self
                    .find_by_id(nr.invoice_id)
                    .await?
                    .ok_or(InvoiceError::Database(
                        "NC underlying invoice not found".into(),
                    ))?;
                let nc = NotaCredito {
                    invoice,
                    comprobante_asociado_tipo: invoice_type_from_db(
                        &nr.comprobante_asociado_tipo,
                    ),
                    comprobante_asociado_punto_venta: PuntoVenta::new(
                        nr.comprobante_asociado_pv as u16,
                    )
                    .expect("invalid comprobante_asociado_pv from DB"),
                    comprobante_asociado_numero: nr.comprobante_asociado_numero as u32,
                    motivo: adjustment_reason_from_db(&nr.motivo),
                };
                Ok(Some(nc))
            }
            None => Ok(None),
        }
    }

    async fn find_nota_debito_by_id(
        &self,
        id: Uuid,
    ) -> Result<Option<NotaDebito>, InvoiceError> {
        let nota_row = sqlx::query_as::<_, NotaRow>(
            r#"SELECT id, version, consorcio_id, nota_type, invoice_id,
                      comprobante_asociado_tipo, comprobante_asociado_pv,
                      comprobante_asociado_numero, motivo, status, hash,
                      created_at, created_by, tombstone
               FROM notas_credito_debito
               WHERE id = $1 AND nota_type = 'DEBITO'
               ORDER BY version DESC
               LIMIT 1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        match nota_row {
            Some(nr) => {
                let invoice = self
                    .find_by_id(nr.invoice_id)
                    .await?
                    .ok_or(InvoiceError::Database(
                        "ND underlying invoice not found".into(),
                    ))?;
                let nd = NotaDebito {
                    invoice,
                    comprobante_asociado_tipo: invoice_type_from_db(
                        &nr.comprobante_asociado_tipo,
                    ),
                    comprobante_asociado_punto_venta: PuntoVenta::new(
                        nr.comprobante_asociado_pv as u16,
                    )
                    .expect("invalid comprobante_asociado_pv from DB"),
                    comprobante_asociado_numero: nr.comprobante_asociado_numero as u32,
                    motivo: adjustment_reason_from_db(&nr.motivo),
                };
                Ok(Some(nd))
            }
            None => Ok(None),
        }
    }

    async fn next_numero_comprobante(
        &self,
        tipo: InvoiceType,
        punto_venta: PuntoVenta,
    ) -> Result<u32, InvoiceError> {
        let tipo_str = invoice_type_to_db(tipo);
        let row = sqlx::query(
            r#"SELECT COALESCE(MAX(numero_comprobante), 0)
               FROM invoices
               WHERE tipo_comprobante = $1::invoice_type
                 AND punto_venta = $2"#,
        )
        .bind(tipo_str)
        .bind(punto_venta.as_u16() as i32)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        let max: i32 = row.get(0);
        Ok((max + 1) as u32)
    }

    async fn calculate_remaining_amount(
        &self,
        invoice_id: Uuid,
    ) -> Result<Money, InvoiceError> {
        let invoice = self
            .find_by_id(invoice_id)
            .await?
            .ok_or(InvoiceError::InvoiceNotFound(invoice_id))?;

        let nc_total_row = sqlx::query(
            r#"SELECT COALESCE(SUM(i.importe_total_cents), 0)::bigint
               FROM notas_credito_debito ncd
               JOIN invoices i ON i.id = ncd.invoice_id
               WHERE ncd.nota_type = 'CREDITO'
                 AND ncd.comprobante_asociado_tipo = $1::invoice_type
                 AND ncd.comprobante_asociado_pv = $2
                 AND ncd.comprobante_asociado_numero = $3
                 AND ncd.status = 'ACTIVA'"#,
        )
        .bind(invoice_type_to_db(invoice.tipo_comprobante))
        .bind(invoice.punto_venta.as_u16() as i32)
        .bind(invoice.numero_comprobante as i32)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        let nc_total_cents: i64 = nc_total_row.get(0);
        let nc_total = Decimal::from(nc_total_cents) / Decimal::from(100);
        let remaining = invoice.importe_total.amount - nc_total;

        Ok(Money::ars(remaining))
    }

    async fn insert(&self, invoice: &Invoice) -> Result<Invoice, InvoiceError> {
        self.insert_invoice_row(invoice).await?;
        self.insert_invoice_lines(invoice.id, &invoice.items)
            .await?;
        Ok(invoice.clone())
    }

    async fn insert_nota_credito(
        &self,
        nc: &NotaCredito,
    ) -> Result<NotaCredito, InvoiceError> {
        self.insert_invoice_row(&nc.invoice).await?;
        self.insert_invoice_lines(nc.invoice.id, &nc.invoice.items)
            .await?;

        sqlx::query(
            r#"INSERT INTO notas_credito_debito (
                   id, version, consorcio_id, nota_type, invoice_id,
                   comprobante_asociado_tipo, comprobante_asociado_pv,
                   comprobante_asociado_numero, motivo, status, hash,
                   created_at, created_by, tombstone
               ) VALUES (
                   $1, $2, $3, 'CREDITO'::nota_type, $4, $5::invoice_type,
                   $6, $7, $8::adjustment_reason, $9::nota_status, $10,
                   $11, $12, $13
               )
               ON CONFLICT (id, version) DO NOTHING"#,
        )
        .bind(nc.invoice.id)
        .bind(nc.invoice.version as i32)
        .bind(nc.invoice.consorcio_id)
        .bind(nc.invoice.id)
        .bind(invoice_type_to_db(nc.comprobante_asociado_tipo))
        .bind(nc.comprobante_asociado_punto_venta.as_u16() as i32)
        .bind(nc.comprobante_asociado_numero as i32)
        .bind(adjustment_reason_to_db(nc.motivo))
        .bind(nota_status_to_db(nc.invoice.status))
        .bind(&nc.invoice.hash)
        .bind(nc.invoice.created_at)
        .bind(nc.invoice.created_by)
        .bind(nc.invoice.tombstone)
        .execute(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        Ok(nc.clone())
    }

    async fn insert_nota_debito(
        &self,
        nd: &NotaDebito,
    ) -> Result<NotaDebito, InvoiceError> {
        self.insert_invoice_row(&nd.invoice).await?;
        self.insert_invoice_lines(nd.invoice.id, &nd.invoice.items)
            .await?;

        sqlx::query(
            r#"INSERT INTO notas_credito_debito (
                   id, version, consorcio_id, nota_type, invoice_id,
                   comprobante_asociado_tipo, comprobante_asociado_pv,
                   comprobante_asociado_numero, motivo, status, hash,
                   created_at, created_by, tombstone
               ) VALUES (
                   $1, $2, $3, 'DEBITO'::nota_type, $4, $5::invoice_type,
                   $6, $7, $8::adjustment_reason, $9::nota_status, $10,
                   $11, $12, $13
               )
               ON CONFLICT (id, version) DO NOTHING"#,
        )
        .bind(nd.invoice.id)
        .bind(nd.invoice.version as i32)
        .bind(nd.invoice.consorcio_id)
        .bind(nd.invoice.id)
        .bind(invoice_type_to_db(nd.comprobante_asociado_tipo))
        .bind(nd.comprobante_asociado_punto_venta.as_u16() as i32)
        .bind(nd.comprobante_asociado_numero as i32)
        .bind(adjustment_reason_to_db(nd.motivo))
        .bind(nota_status_to_db(nd.invoice.status))
        .bind(&nd.invoice.hash)
        .bind(nd.invoice.created_at)
        .bind(nd.invoice.created_by)
        .bind(nd.invoice.tombstone)
        .execute(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        Ok(nd.clone())
    }

    async fn update(&self, invoice: &Invoice) -> Result<Invoice, InvoiceError> {
        self.insert_invoice_row(invoice).await?;
        Ok(invoice.clone())
    }

    async fn update_nota_credito(
        &self,
        nc: &NotaCredito,
    ) -> Result<NotaCredito, InvoiceError> {
        self.insert_invoice_row(&nc.invoice).await?;

        sqlx::query(
            r#"INSERT INTO notas_credito_debito (
                   id, version, consorcio_id, nota_type, invoice_id,
                   comprobante_asociado_tipo, comprobante_asociado_pv,
                   comprobante_asociado_numero, motivo, status, hash,
                   created_at, created_by, tombstone
               ) VALUES (
                   $1, $2, $3, 'CREDITO'::nota_type, $4, $5::invoice_type,
                   $6, $7, $8::adjustment_reason, $9::nota_status, $10,
                   $11, $12, $13
               )
               ON CONFLICT (id, version) DO NOTHING"#,
        )
        .bind(nc.invoice.id)
        .bind(nc.invoice.version as i32)
        .bind(nc.invoice.consorcio_id)
        .bind(nc.invoice.id)
        .bind(invoice_type_to_db(nc.comprobante_asociado_tipo))
        .bind(nc.comprobante_asociado_punto_venta.as_u16() as i32)
        .bind(nc.comprobante_asociado_numero as i32)
        .bind(adjustment_reason_to_db(nc.motivo))
        .bind(nota_status_to_db(nc.invoice.status))
        .bind(&nc.invoice.hash)
        .bind(nc.invoice.created_at)
        .bind(nc.invoice.created_by)
        .bind(nc.invoice.tombstone)
        .execute(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        Ok(nc.clone())
    }

    async fn update_nota_debito(
        &self,
        nd: &NotaDebito,
    ) -> Result<NotaDebito, InvoiceError> {
        self.insert_invoice_row(&nd.invoice).await?;

        sqlx::query(
            r#"INSERT INTO notas_credito_debito (
                   id, version, consorcio_id, nota_type, invoice_id,
                   comprobante_asociado_tipo, comprobante_asociado_pv,
                   comprobante_asociado_numero, motivo, status, hash,
                   created_at, created_by, tombstone
               ) VALUES (
                   $1, $2, $3, 'DEBITO'::nota_type, $4, $5::invoice_type,
                   $6, $7, $8::adjustment_reason, $9::nota_status, $10,
                   $11, $12, $13
               )
               ON CONFLICT (id, version) DO NOTHING"#,
        )
        .bind(nd.invoice.id)
        .bind(nd.invoice.version as i32)
        .bind(nd.invoice.consorcio_id)
        .bind(nd.invoice.id)
        .bind(invoice_type_to_db(nd.comprobante_asociado_tipo))
        .bind(nd.comprobante_asociado_punto_venta.as_u16() as i32)
        .bind(nd.comprobante_asociado_numero as i32)
        .bind(adjustment_reason_to_db(nd.motivo))
        .bind(nota_status_to_db(nd.invoice.status))
        .bind(&nd.invoice.hash)
        .bind(nd.invoice.created_at)
        .bind(nd.invoice.created_by)
        .bind(nd.invoice.tombstone)
        .execute(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        Ok(nd.clone())
    }

    async fn list(&self, query: &ListInvoicesQuery) -> Result<Vec<Invoice>, InvoiceError> {
        let mut builder = QueryBuilder::new(
            "SELECT DISTINCT ON (id) id, version, consorcio_id, tipo_comprobante, punto_venta, \
             numero_comprobante, cae, cae_vencimiento, fecha_emision, fecha_vencimiento, \
             emisor_cuit, emisor_razon_social, emisor_domicilio, emisor_condicion_iva, \
             emisor_iibb, emisor_inicio_actividades, receptor_cuit, receptor_razon_social, \
             receptor_domicilio, receptor_condicion_iva, neto_gravado_21_cents, iva_21_cents, \
             neto_gravado_105_cents, iva_105_cents, neto_gravado_27_cents, iva_27_cents, \
             neto_exento_cents, neto_no_gravado_cents, otros_impuestos, importe_total_cents, \
             iva_contenido_cents, qr_code, adicionales_rg, leyenda, status, hash, created_at, \
             created_by, tombstone \
             FROM invoices WHERE 1=1",
        );

        if let Some(consorcio_id) = query.consorcio_id {
            builder.push(" AND consorcio_id = ");
            builder.push_bind(consorcio_id);
        }

        if let Some(tipo) = query.tipo {
            builder.push(" AND tipo_comprobante = ");
            builder.push_bind(invoice_type_to_db(tipo));
        }

        if let Some(status) = query.status {
            builder.push(" AND status = ");
            builder.push_bind(invoice_status_to_db(status));
        }

        builder.push(" ORDER BY id, version DESC");

        let rows = builder
            .build_query_as::<InvoiceRow>()
            .fetch_all(&self.pool)
            .await
            .map_err(|e| InvoiceError::Database(e.to_string()))?;

        let mut invoices = Vec::with_capacity(rows.len());
        for row in &rows {
            let lines = self.fetch_invoice_lines(row.id).await?;
            invoices.push(row_to_invoice(row, lines));
        }
        Ok(invoices)
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgReciboRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgReciboRepository {
    pool: PgPool,
}

impl PgReciboRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ReciboRepository for PgReciboRepository {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Recibo>, InvoiceError> {
        let row = sqlx::query_as::<_, ReciboRow>(
            r#"SELECT id, version, consorcio_id, tipo_comprobante, punto_venta,
                      numero_comprobante, fecha_emision, fecha_pago,
                      importe_pagado_cents, medio_pago, factura_asociada_id,
                      liquidacion_ref, status, hash, created_at, tombstone
               FROM recibos
               WHERE id = $1
               ORDER BY version DESC
               LIMIT 1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_recibo))
    }

    async fn insert(&self, recibo: &Recibo) -> Result<Recibo, InvoiceError> {
        sqlx::query(
            r#"INSERT INTO recibos (
                   id, version, consorcio_id, tipo_comprobante, punto_venta,
                   numero_comprobante, fecha_emision, fecha_pago,
                   importe_pagado_cents, medio_pago, factura_asociada_id,
                   liquidacion_ref, status, hash, created_at, tombstone
               ) VALUES (
                   $1, $2, $3, $4::recibo_type, $5, $6, $7, $8, $9, $10,
                   $11, $12, $13::recibo_status, $14, $15, $16
               )
               ON CONFLICT (id, version) DO NOTHING"#,
        )
        .bind(recibo.id)
        .bind(recibo.version as i32)
        .bind(recibo.consorcio_id)
        .bind(recibo_type_to_db(recibo.tipo_comprobante))
        .bind(recibo.punto_venta.as_u16() as i32)
        .bind(recibo.numero_comprobante as i32)
        .bind(recibo.fecha_emision)
        .bind(recibo.fecha_pago)
        .bind(money_to_cents(&recibo.importe_pagado))
        .bind(&recibo.medio_pago)
        .bind(recibo.factura_asociada_id)
        .bind(recibo.liquidacion_ref)
        .bind(recibo_status_to_db(recibo.status))
        .bind(&recibo.hash)
        .bind(recibo.created_at)
        .bind(recibo.tombstone)
        .execute(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        Ok(recibo.clone())
    }

    async fn update(&self, recibo: &Recibo) -> Result<Recibo, InvoiceError> {
        sqlx::query(
            r#"INSERT INTO recibos (
                   id, version, consorcio_id, tipo_comprobante, punto_venta,
                   numero_comprobante, fecha_emision, fecha_pago,
                   importe_pagado_cents, medio_pago, factura_asociada_id,
                   liquidacion_ref, status, hash, created_at, tombstone
               ) VALUES (
                   $1, $2, $3, $4::recibo_type, $5, $6, $7, $8, $9, $10,
                   $11, $12, $13::recibo_status, $14, $15, $16
               )
               ON CONFLICT (id, version) DO NOTHING"#,
        )
        .bind(recibo.id)
        .bind(recibo.version as i32)
        .bind(recibo.consorcio_id)
        .bind(recibo_type_to_db(recibo.tipo_comprobante))
        .bind(recibo.punto_venta.as_u16() as i32)
        .bind(recibo.numero_comprobante as i32)
        .bind(recibo.fecha_emision)
        .bind(recibo.fecha_pago)
        .bind(money_to_cents(&recibo.importe_pagado))
        .bind(&recibo.medio_pago)
        .bind(recibo.factura_asociada_id)
        .bind(recibo.liquidacion_ref)
        .bind(recibo_status_to_db(recibo.status))
        .bind(&recibo.hash)
        .bind(recibo.created_at)
        .bind(recibo.tombstone)
        .execute(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        Ok(recibo.clone())
    }

    async fn next_numero_comprobante(
        &self,
        tipo: ReceiptType,
        punto_venta: PuntoVenta,
    ) -> Result<u32, InvoiceError> {
        let row = sqlx::query(
            r#"SELECT COALESCE(MAX(numero_comprobante), 0)
               FROM recibos
               WHERE tipo_comprobante = $1::recibo_type
                 AND punto_venta = $2"#,
        )
        .bind(recibo_type_to_db(tipo))
        .bind(punto_venta.as_u16() as i32)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| InvoiceError::Database(e.to_string()))?;

        let max: i32 = row.get(0);
        Ok((max + 1) as u32)
    }
}

// ─── Unit Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;
    use std::collections::HashMap;

    // ─── Money / cents roundtrip ──────────────────────────────────

    #[test]
    fn cents_to_money_positive() {
        let money = cents_to_money(15300_i64);
        assert_eq!(money.amount, dec!(153.00));
        assert_eq!(money.currency, "ARS");
    }

    #[test]
    fn cents_to_money_zero() {
        let money = cents_to_money(0);
        assert_eq!(money.amount, Decimal::ZERO);
    }

    #[test]
    fn money_to_cents_whole() {
        let money = Money::ars(dec!(15000));
        assert_eq!(money_to_cents(&money), 1_500_000);
    }

    #[test]
    fn money_to_cents_fractional() {
        let money = Money::ars(dec!(15300.50));
        assert_eq!(money_to_cents(&money), 1_530_050);
    }

    #[test]
    fn money_cents_roundtrip() {
        let original = Money::ars(dec!(9999.99));
        let cents = money_to_cents(&original);
        let roundtripped = cents_to_money(cents);
        assert_eq!(original.amount, roundtripped.amount);
    }

    // ─── Enum roundtrip tests ─────────────────────────────────────

    #[test]
    fn invoice_type_roundtrip() {
        let all = [
            InvoiceType::FacturaA,
            InvoiceType::FacturaB,
            InvoiceType::FacturaC,
            InvoiceType::FacturaARet,
        ];
        for t in all {
            let db_val = invoice_type_to_db(t);
            let parsed = invoice_type_from_db(db_val);
            assert_eq!(parsed, t, "roundtrip failed for {:?}", t);
        }
    }

    #[test]
    fn invoice_status_roundtrip() {
        assert_eq!(
            invoice_status_from_db(invoice_status_to_db(InvoiceStatus::Activa)),
            InvoiceStatus::Activa
        );
        assert_eq!(
            invoice_status_from_db(invoice_status_to_db(InvoiceStatus::Anulada)),
            InvoiceStatus::Anulada
        );
    }

    #[test]
    fn iva_rate_roundtrip() {
        let all = [
            IvaRate::Veintiuno,
            IvaRate::DiezComaCinco,
            IvaRate::Veintisiete,
            IvaRate::Cero,
            IvaRate::Exento,
        ];
        for r in all {
            let db_val = iva_rate_to_db(r);
            let parsed = iva_rate_from_db(db_val);
            assert_eq!(parsed, r, "roundtrip failed for {:?}", r);
        }
    }

    #[test]
    fn recibo_type_roundtrip() {
        assert_eq!(
            recibo_type_from_db(recibo_type_to_db(ReceiptType::ReciboB)),
            ReceiptType::ReciboB
        );
        assert_eq!(
            recibo_type_from_db(recibo_type_to_db(ReceiptType::ReciboC)),
            ReceiptType::ReciboC
        );
    }

    #[test]
    fn recibo_status_roundtrip() {
        assert_eq!(
            recibo_status_from_db(recibo_status_to_db(ReciboStatus::Activo)),
            ReciboStatus::Activo
        );
        assert_eq!(
            recibo_status_from_db(recibo_status_to_db(ReciboStatus::Anulado)),
            ReciboStatus::Anulado
        );
    }

    #[test]
    fn adjustment_reason_roundtrip() {
        let all = [
            AdjustmentReason::Return,
            AdjustmentReason::Discount,
            AdjustmentReason::Cancellation,
            AdjustmentReason::Error,
            AdjustmentReason::PostBillingDiscount,
            AdjustmentReason::AdditionalCharge,
            AdjustmentReason::PriceAdjustment,
            AdjustmentReason::Interest,
            AdjustmentReason::Other,
        ];
        for r in all {
            let db_val = adjustment_reason_to_db(r);
            let parsed = adjustment_reason_from_db(db_val);
            assert_eq!(parsed, r, "roundtrip failed for {:?}", r);
        }
    }

    // ─── TaxLine JSON roundtrip ───────────────────────────────────

    #[test]
    fn tax_lines_json_roundtrip() {
        let lines = vec![
            TaxLine::new("IIBB".into(), Money::ars(dec!(150.00))).unwrap(),
            TaxLine::new("Tasa municipal".into(), Money::ars(dec!(75.50))).unwrap(),
        ];
        let json = tax_lines_to_json(&lines);
        let parsed = parse_tax_lines(&json);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].concepto, "IIBB");
        assert_eq!(parsed[0].importe.amount, dec!(150.00));
        assert_eq!(parsed[1].concepto, "Tasa municipal");
        assert_eq!(parsed[1].importe.amount, dec!(75.50));
    }

    #[test]
    fn tax_lines_empty() {
        let json = tax_lines_to_json(&[]);
        let parsed = parse_tax_lines(&json);
        assert!(parsed.is_empty());
    }

    #[test]
    fn adicionales_rg_json_roundtrip() {
        let mut map = HashMap::new();
        map.insert("17".into(), "VAL1".into());
        map.insert("18.1".into(), "VAL2".into());
        let json = adicionales_rg_to_json(&map);
        let parsed = parse_adicionales_rg(&json);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed.get("17"), Some(&"VAL1".to_string()));
        assert_eq!(parsed.get("18.1"), Some(&"VAL2".to_string()));
    }

    #[test]
    fn adicionales_rg_empty() {
        let map = HashMap::new();
        let json = adicionales_rg_to_json(&map);
        let parsed = parse_adicionales_rg(&json);
        assert!(parsed.is_empty());
    }

    #[test]
    fn nota_type_to_db_mapping() {
        assert_eq!(nota_type_to_db(true), "CREDITO");
        assert_eq!(nota_type_to_db(false), "DEBITO");
    }
}
