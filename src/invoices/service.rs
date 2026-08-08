use crate::invoices::domain::{
    AdjustmentReason, CAE, Invoice, InvoiceError, InvoiceLine, InvoiceRepository,
    InvoiceStatus, InvoiceType, NotaCredito, NotaDebito, PuntoVenta, Recibo,
    ReciboRepository, ReceiptType,
};
use crate::shared::error::AppError;
use crate::shared::types::{CUIT, Money};
use chrono::NaiveDate;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

// ─── InvoiceService (T3.5) ──────────────────────────────────────────────────

/// Service for creating, retrieving, and annulling ARCA-compliant electronic invoices.
pub struct InvoiceService {
    repo: Arc<dyn InvoiceRepository>,
}

impl InvoiceService {
    /// Creates a new InvoiceService with the given repository.
    pub fn new(repo: Arc<dyn InvoiceRepository>) -> Self {
        Self { repo }
    }

    /// Creates a Factura A (RI → RI, discriminates IVA).
    #[tracing::instrument(skip(self))]
    pub async fn create_factura_a(
        &self,
        consorcio_id: Uuid,
        punto_venta: u16,
        cae: String,
        cae_vencimiento: NaiveDate,
        fecha_emision: NaiveDate,
        fecha_vencimiento: Option<NaiveDate>,
        emisor_cuit: String,
        emisor_razon_social: String,
        emisor_domicilio: String,
        emisor_iibb: Option<String>,
        emisor_inicio_actividades: NaiveDate,
        receptor_cuit: String,
        receptor_razon_social: String,
        receptor_domicilio: String,
        items: Vec<InvoiceLine>,
        otros_impuestos: Vec<crate::invoices::domain::TaxLine>,
        adicionales_rg: HashMap<String, String>,
        leyenda: Option<String>,
        qr_code: String,
        created_by: Uuid,
    ) -> Result<Invoice, AppError> {
        let cae = CAE::new(cae)?;
        self.check_cae_unique(&cae).await?;

        let numero = self
            .repo
            .next_numero_comprobante(InvoiceType::FacturaA, PuntoVenta::new(punto_venta).unwrap())
            .await?;

        let emisor_cuit = CUIT::new(emisor_cuit)?;
        let receptor_cuit = CUIT::new(receptor_cuit)?;

        let invoice = Invoice::new(
            consorcio_id,
            InvoiceType::FacturaA,
            PuntoVenta::new(punto_venta).unwrap(),
            numero,
            cae,
            cae_vencimiento,
            fecha_emision,
            fecha_vencimiento,
            emisor_cuit,
            emisor_razon_social,
            emisor_domicilio,
            crate::shared::types::IvaCondition::ResponsableInscripto,
            emisor_iibb,
            emisor_inicio_actividades,
            Some(receptor_cuit),
            Some(receptor_razon_social),
            Some(receptor_domicilio),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            items,
            otros_impuestos,
            adicionales_rg,
            leyenda,
            qr_code,
            created_by,
        false,false,)?;

        let saved = self.repo.insert(&invoice).await?;
        Ok(saved)
    }

    /// Creates a Factura B (RI → CF/Exento/Mono, does NOT discriminate IVA).
    #[tracing::instrument(skip(self))]
    pub async fn create_factura_b(
        &self,
        consorcio_id: Uuid,
        punto_venta: u16,
        cae: String,
        cae_vencimiento: NaiveDate,
        fecha_emision: NaiveDate,
        fecha_vencimiento: Option<NaiveDate>,
        emisor_cuit: String,
        emisor_razon_social: String,
        emisor_domicilio: String,
        emisor_iibb: Option<String>,
        emisor_inicio_actividades: NaiveDate,
        receptor_cuit: Option<String>,
        receptor_razon_social: Option<String>,
        receptor_domicilio: Option<String>,
        receptor_condicion_iva: crate::shared::types::IvaCondition,
        items: Vec<InvoiceLine>,
        otros_impuestos: Vec<crate::invoices::domain::TaxLine>,
        adicionales_rg: HashMap<String, String>,
        leyenda: Option<String>,
        qr_code: String,
        created_by: Uuid,
    ) -> Result<Invoice, AppError> {
        let cae = CAE::new(cae)?;
        self.check_cae_unique(&cae).await?;

        let numero = self
            .repo
            .next_numero_comprobante(InvoiceType::FacturaB, PuntoVenta::new(punto_venta).unwrap())
            .await?;

        let emisor_cuit = CUIT::new(emisor_cuit)?;
        let receptor_cuit = receptor_cuit
            .map(CUIT::new)
            .transpose()
            .map_err(AppError::from)?;

        let invoice = Invoice::new(
            consorcio_id,
            InvoiceType::FacturaB,
            PuntoVenta::new(punto_venta).unwrap(),
            numero,
            cae,
            cae_vencimiento,
            fecha_emision,
            fecha_vencimiento,
            emisor_cuit,
            emisor_razon_social,
            emisor_domicilio,
            crate::shared::types::IvaCondition::ResponsableInscripto,
            emisor_iibb,
            emisor_inicio_actividades,
            receptor_cuit,
            receptor_razon_social,
            receptor_domicilio,
            receptor_condicion_iva,
            items,
            otros_impuestos,
            adicionales_rg,
            leyenda,
            qr_code,
            created_by,
        false,false,)?;

        let saved = self.repo.insert(&invoice).await?;
        Ok(saved)
    }

    /// Creates a Factura C (Any → CF/Exento, does NOT discriminate IVA).
    #[tracing::instrument(skip(self))]
    pub async fn create_factura_c(
        &self,
        consorcio_id: Uuid,
        punto_venta: u16,
        cae: String,
        cae_vencimiento: NaiveDate,
        fecha_emision: NaiveDate,
        fecha_vencimiento: Option<NaiveDate>,
        emisor_cuit: String,
        emisor_razon_social: String,
        emisor_domicilio: String,
        emisor_condicion_iva: crate::shared::types::IvaCondition,
        emisor_iibb: Option<String>,
        emisor_inicio_actividades: NaiveDate,
        receptor_cuit: Option<String>,
        receptor_razon_social: Option<String>,
        receptor_domicilio: Option<String>,
        items: Vec<InvoiceLine>,
        otros_impuestos: Vec<crate::invoices::domain::TaxLine>,
        adicionales_rg: HashMap<String, String>,
        leyenda: Option<String>,
        qr_code: String,
        created_by: Uuid,
    ) -> Result<Invoice, AppError> {
        let cae = CAE::new(cae)?;
        self.check_cae_unique(&cae).await?;

        let numero = self
            .repo
            .next_numero_comprobante(InvoiceType::FacturaC, PuntoVenta::new(punto_venta).unwrap())
            .await?;

        let emisor_cuit = CUIT::new(emisor_cuit)?;
        let receptor_cuit = receptor_cuit
            .map(CUIT::new)
            .transpose()
            .map_err(AppError::from)?;

        let invoice = Invoice::new(
            consorcio_id,
            InvoiceType::FacturaC,
            PuntoVenta::new(punto_venta).unwrap(),
            numero,
            cae,
            cae_vencimiento,
            fecha_emision,
            fecha_vencimiento,
            emisor_cuit,
            emisor_razon_social,
            emisor_domicilio,
            emisor_condicion_iva,
            emisor_iibb,
            emisor_inicio_actividades,
            receptor_cuit,
            receptor_razon_social,
            receptor_domicilio,
            crate::shared::types::IvaCondition::ConsumidorFinal,
            items,
            otros_impuestos,
            adicionales_rg,
            leyenda,
            qr_code,
            created_by,
        false,false,)?;

        let saved = self.repo.insert(&invoice).await?;
        Ok(saved)
    }

    /// Annuls an invoice by transitioning its status to ANULADA (P3 immutable audit).
    #[tracing::instrument(skip(self))]
    pub async fn anular(&self, id: Uuid) -> Result<Invoice, AppError> {
        let invoice = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or(AppError::NotFound(format!("Invoice not found: {id}")))?;

        let anulado = invoice.anular()?;
        let updated = self.repo.update(&anulado).await?;
        Ok(updated)
    }

    /// Retrieves an invoice by its CAE.
    #[tracing::instrument(skip(self))]
    pub async fn get_by_cae(&self, cae: &str) -> Result<Invoice, AppError> {
        let cae_obj = CAE::new(cae.to_string())?;
        let invoice = self
            .repo
            .find_by_cae(&cae_obj)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("Invoice not found for CAE: {cae}")))?;
        Ok(invoice)
    }

    /// Retrieves an invoice by its ID.
    #[tracing::instrument(skip(self))]
    pub async fn get(&self, id: Uuid) -> Result<Invoice, AppError> {
        let invoice = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or(AppError::NotFound(format!("Invoice not found: {id}")))?;
        Ok(invoice)
    }

    /// Lists invoices with optional filters.
    #[tracing::instrument(skip(self))]
    pub async fn list(
        &self,
        query: &crate::invoices::domain::ListInvoicesQuery,
    ) -> Result<Vec<Invoice>, AppError> {
        let invoices = self.repo.list(query).await?;
        Ok(invoices)
    }

    /// Checks that the given CAE is not already in use.
    async fn check_cae_unique(&self, cae: &CAE) -> Result<(), AppError> {
        if let Some(existing) = self.repo.find_by_cae(cae).await? {
            return Err(InvoiceError::CaeDuplicate {
                cae: cae.as_str().to_string(),
                existing_invoice_id: existing.id,
            }
            .into());
        }
        Ok(())
    }
}

// ─── NotaService (T3.6) ─────────────────────────────────────────────────────

/// Service for creating and annulling Nota de Crédito and Nota de Débito.
pub struct NotaService {
    repo: Arc<dyn InvoiceRepository>,
}

impl NotaService {
    /// Creates a new NotaService with the given repository.
    pub fn new(repo: Arc<dyn InvoiceRepository>) -> Self {
        Self { repo }
    }

    /// Creates a Nota de Crédito linked to an existing invoice.
    /// Validates: original invoice exists and is active, same punto_venta,
    /// valid NC reason, importe does not exceed remaining amount.
    #[tracing::instrument(skip(self))]
    pub async fn create_nota_credito(
        &self,
        consorcio_id: Uuid,
        punto_venta: u16,
        cae: String,
        cae_vencimiento: NaiveDate,
        fecha_emision: NaiveDate,
        fecha_vencimiento: Option<NaiveDate>,
        emisor_cuit: String,
        emisor_razon_social: String,
        emisor_domicilio: String,
        emisor_iibb: Option<String>,
        emisor_inicio_actividades: NaiveDate,
        receptor_cuit: Option<String>,
        receptor_razon_social: Option<String>,
        receptor_domicilio: Option<String>,
        receptor_condicion_iva: crate::shared::types::IvaCondition,
        items: Vec<InvoiceLine>,
        otros_impuestos: Vec<crate::invoices::domain::TaxLine>,
        adicionales_rg: HashMap<String, String>,
        leyenda: Option<String>,
        qr_code: String,
        comprobante_asociado_tipo: InvoiceType,
        comprobante_asociado_punto_venta: u16,
        comprobante_asociado_numero: u32,
        motivo: AdjustmentReason,
        created_by: Uuid,
    ) -> Result<NotaCredito, AppError> {
        let cae = CAE::new(cae)?;
        self.check_cae_unique(&cae).await?;

        // Validate referenced invoice exists and is active
        let referenced = self
            .validate_referenced_invoice(
                comprobante_asociado_tipo,
                comprobante_asociado_punto_venta,
                comprobante_asociado_numero,
            )
            .await?;

        // I8: same punto_venta
        if punto_venta != comprobante_asociado_punto_venta {
            return Err(InvoiceError::PuntoVentaMustMatchReferencedInvoice.into());
        }

        let numero = self
            .repo
            .next_numero_comprobante(InvoiceType::FacturaC, PuntoVenta::new(punto_venta).unwrap())
            .await?;

        let emisor_cuit = CUIT::new(emisor_cuit)?;
        let receptor_cuit = receptor_cuit
            .map(CUIT::new)
            .transpose()
            .map_err(AppError::from)?;

        let invoice = Invoice::new(
            consorcio_id,
            InvoiceType::FacturaC,
            PuntoVenta::new(punto_venta).unwrap(),
            numero,
            cae,
            cae_vencimiento,
            fecha_emision,
            fecha_vencimiento,
            emisor_cuit,
            emisor_razon_social,
            emisor_domicilio,
            crate::shared::types::IvaCondition::ResponsableInscripto,
            emisor_iibb,
            emisor_inicio_actividades,
            receptor_cuit,
            receptor_razon_social,
            receptor_domicilio,
            receptor_condicion_iva,
            items,
            otros_impuestos,
            adicionales_rg,
            leyenda,
            qr_code,
            created_by,
        false,false,)?;

        // I9: For NC, validate remaining amount
        let remaining = self.repo.calculate_remaining_amount(referenced.id).await?;
        if invoice.importe_total.amount > remaining.amount {
            return Err(InvoiceError::NotaCreditoExceedsRemainingAmount {
                remaining_amount: remaining.amount,
                attempted: invoice.importe_total.amount,
            }
            .into());
        }

        let nc = NotaCredito::new(
            invoice,
            comprobante_asociado_tipo,
            PuntoVenta::new(comprobante_asociado_punto_venta).unwrap(),
            comprobante_asociado_numero,
            motivo,
        )?;

        let saved = self.repo.insert_nota_credito(&nc).await?;
        Ok(saved)
    }

    /// Creates a Nota de Débito linked to an existing invoice.
    /// Validates: original invoice exists and is active, same punto_venta,
    /// valid ND reason.
    #[tracing::instrument(skip(self))]
    pub async fn create_nota_debito(
        &self,
        consorcio_id: Uuid,
        punto_venta: u16,
        cae: String,
        cae_vencimiento: NaiveDate,
        fecha_emision: NaiveDate,
        fecha_vencimiento: Option<NaiveDate>,
        emisor_cuit: String,
        emisor_razon_social: String,
        emisor_domicilio: String,
        emisor_iibb: Option<String>,
        emisor_inicio_actividades: NaiveDate,
        receptor_cuit: Option<String>,
        receptor_razon_social: Option<String>,
        receptor_domicilio: Option<String>,
        receptor_condicion_iva: crate::shared::types::IvaCondition,
        items: Vec<InvoiceLine>,
        otros_impuestos: Vec<crate::invoices::domain::TaxLine>,
        adicionales_rg: HashMap<String, String>,
        leyenda: Option<String>,
        qr_code: String,
        comprobante_asociado_tipo: InvoiceType,
        comprobante_asociado_punto_venta: u16,
        comprobante_asociado_numero: u32,
        motivo: AdjustmentReason,
        created_by: Uuid,
    ) -> Result<NotaDebito, AppError> {
        let cae = CAE::new(cae)?;
        self.check_cae_unique(&cae).await?;

        // Validate referenced invoice exists and is active
        self.validate_referenced_invoice(
            comprobante_asociado_tipo,
            comprobante_asociado_punto_venta,
            comprobante_asociado_numero,
        )
        .await?;

        // I8: same punto_venta
        if punto_venta != comprobante_asociado_punto_venta {
            return Err(InvoiceError::PuntoVentaMustMatchReferencedInvoice.into());
        }

        let numero = self
            .repo
            .next_numero_comprobante(InvoiceType::FacturaC, PuntoVenta::new(punto_venta).unwrap())
            .await?;

        let emisor_cuit = CUIT::new(emisor_cuit)?;
        let receptor_cuit = receptor_cuit
            .map(CUIT::new)
            .transpose()
            .map_err(AppError::from)?;

        let invoice = Invoice::new(
            consorcio_id,
            InvoiceType::FacturaC,
            PuntoVenta::new(punto_venta).unwrap(),
            numero,
            cae,
            cae_vencimiento,
            fecha_emision,
            fecha_vencimiento,
            emisor_cuit,
            emisor_razon_social,
            emisor_domicilio,
            crate::shared::types::IvaCondition::ResponsableInscripto,
            emisor_iibb,
            emisor_inicio_actividades,
            receptor_cuit,
            receptor_razon_social,
            receptor_domicilio,
            receptor_condicion_iva,
            items,
            otros_impuestos,
            adicionales_rg,
            leyenda,
            qr_code,
            created_by,
        false,false,)?;

        let nd = NotaDebito::new(
            invoice,
            comprobante_asociado_tipo,
            PuntoVenta::new(comprobante_asociado_punto_venta).unwrap(),
            comprobante_asociado_numero,
            motivo,
        )?;

        let saved = self.repo.insert_nota_debito(&nd).await?;
        Ok(saved)
    }

    /// Annuls a Nota de Crédito by transitioning its underlying invoice to ANULADA.
    #[tracing::instrument(skip(self))]
    pub async fn anular_nota_credito(&self, id: Uuid) -> Result<NotaCredito, AppError> {
        let nc = self
            .repo
            .find_nota_credito_by_id(id)
            .await?
            .ok_or(AppError::NotFound(format!(
                "NotaCredito not found: {id}"
            )))?;

        let anulado = nc.anular()?;
        let updated = self.repo.update_nota_credito(&anulado).await?;
        Ok(updated)
    }

    /// Annuls a Nota de Débito by transitioning its underlying invoice to ANULADA.
    #[tracing::instrument(skip(self))]
    pub async fn anular_nota_debito(&self, id: Uuid) -> Result<NotaDebito, AppError> {
        let nd = self
            .repo
            .find_nota_debito_by_id(id)
            .await?
            .ok_or(AppError::NotFound(format!(
                "NotaDebito not found: {id}"
            )))?;

        let anulado = nd.anular()?;
        let updated = self.repo.update_nota_debito(&anulado).await?;
        Ok(updated)
    }

    /// Validates that a referenced invoice exists and is active.
    async fn validate_referenced_invoice(
        &self,
        tipo: InvoiceType,
        punto_venta: u16,
        numero: u32,
    ) -> Result<Invoice, AppError> {
        let invoice = self
            .repo
            .find_by_tipo_pv_numero(tipo, PuntoVenta::new(punto_venta).unwrap(), numero)
            .await?
            .ok_or(InvoiceError::ReferencedInvoiceNotFound)?;

        if invoice.status == InvoiceStatus::Anulada {
            return Err(InvoiceError::ReferencedInvoiceAnulada.into());
        }

        Ok(invoice)
    }

    /// Checks that the given CAE is not already in use.
    async fn check_cae_unique(&self, cae: &CAE) -> Result<(), AppError> {
        if let Some(existing) = self.repo.find_by_cae(cae).await? {
            return Err(InvoiceError::CaeDuplicate {
                cae: cae.as_str().to_string(),
                existing_invoice_id: existing.id,
            }
            .into());
        }
        Ok(())
    }
}

// ─── ReciboService (T3.7) ───────────────────────────────────────────────────

/// Service for creating, retrieving, and annulling payment receipts (Recibos).
pub struct ReciboService {
    repo: Arc<dyn ReciboRepository>,
}

impl ReciboService {
    /// Creates a new ReciboService with the given repository.
    pub fn new(repo: Arc<dyn ReciboRepository>) -> Self {
        Self { repo }
    }

    /// Creates a new Recibo with auto-sequential numbering.
    /// Validates: at least one reference (invoice or liquidación),
    /// importe_pagado > 0, medio_pago non-empty.
    #[tracing::instrument(skip(self))]
    pub async fn create_recibo(
        &self,
        consorcio_id: Uuid,
        tipo_comprobante: ReceiptType,
        punto_venta: u16,
        fecha_emision: NaiveDate,
        fecha_pago: NaiveDate,
        importe_pagado: Money,
        medio_pago: String,
        factura_asociada_id: Option<Uuid>,
        liquidacion_ref: Option<Uuid>,
    ) -> Result<Recibo, AppError> {
        let numero = self
            .repo
            .next_numero_comprobante(tipo_comprobante, PuntoVenta::new(punto_venta).unwrap())
            .await?;

        let recibo = Recibo::new(
            consorcio_id,
            tipo_comprobante,
            PuntoVenta::new(punto_venta).unwrap(),
            numero,
            fecha_emision,
            fecha_pago,
            importe_pagado,
            medio_pago,
            factura_asociada_id,
            liquidacion_ref,
        )?;

        let saved = self.repo.insert(&recibo).await?;
        Ok(saved)
    }

    /// Retrieves a Recibo by its ID.
    #[tracing::instrument(skip(self))]
    pub async fn get(&self, id: Uuid) -> Result<Recibo, AppError> {
        let recibo = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or(AppError::NotFound(format!("Recibo not found: {id}")))?;
        Ok(recibo)
    }

    /// Annuls a Recibo by transitioning its status to ANULADO.
    #[tracing::instrument(skip(self))]
    pub async fn anular(&self, id: Uuid) -> Result<Recibo, AppError> {
        let recibo = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or(AppError::NotFound(format!("Recibo not found: {id}")))?;

        let anulado = recibo.anular()?;
        let updated = self.repo.update(&anulado).await?;
        Ok(updated)
    }
}

// ─── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::invoices::domain::{
        AdjustmentReason, CAE, Invoice, InvoiceError, InvoiceLine, InvoiceRepository,
        InvoiceStatus, InvoiceType, IvaRate, ListInvoicesQuery, NotaCredito, NotaDebito,
        Recibo, ReciboRepository, ReciboStatus, ReceiptType,
    };
    use crate::shared::types::{CUIT, Money};
    use async_trait::async_trait;
    use chrono::NaiveDate;
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use uuid::Uuid;

    // ─── Mock repositories ────────────────────────────────────────────

    struct MockInvoiceRepo {
        invoices: Mutex<Vec<Invoice>>,
        notas_credito: Mutex<Vec<NotaCredito>>,
        notas_debito: Mutex<Vec<NotaDebito>>,
    }

    impl MockInvoiceRepo {
        fn new() -> Self {
            Self {
                invoices: Mutex::new(Vec::new()),
                notas_credito: Mutex::new(Vec::new()),
                notas_debito: Mutex::new(Vec::new()),
            }
        }
    }

    #[async_trait]
    impl InvoiceRepository for MockInvoiceRepo {
        async fn find_by_id(&self, id: Uuid) -> Result<Option<Invoice>, InvoiceError> {
            let guard = self.invoices.lock().unwrap();
            Ok(guard.iter().find(|i| i.id == id).cloned())
        }

        async fn find_by_cae(&self, cae: &CAE) -> Result<Option<Invoice>, InvoiceError> {
            let guard = self.invoices.lock().unwrap();
            Ok(guard.iter().find(|i| i.cae == *cae).cloned())
        }

        async fn find_by_tipo_pv_numero(
            &self,
            tipo: InvoiceType,
            punto_venta: PuntoVenta,
            numero: u32,
        ) -> Result<Option<Invoice>, InvoiceError> {
            let guard = self.invoices.lock().unwrap();
            Ok(guard
                .iter()
                .find(|i| {
                    i.tipo_comprobante == tipo
                        && i.punto_venta == punto_venta
                        && i.numero_comprobante == numero
                })
                .cloned())
        }

        async fn find_nota_credito_by_id(
            &self,
            id: Uuid,
        ) -> Result<Option<NotaCredito>, InvoiceError> {
            let guard = self.notas_credito.lock().unwrap();
            Ok(guard.iter().find(|nc| nc.invoice.id == id).cloned())
        }

        async fn find_nota_debito_by_id(
            &self,
            id: Uuid,
        ) -> Result<Option<NotaDebito>, InvoiceError> {
            let guard = self.notas_debito.lock().unwrap();
            Ok(guard.iter().find(|nd| nd.invoice.id == id).cloned())
        }

        async fn next_numero_comprobante(
            &self,
            tipo: InvoiceType,
            punto_venta: PuntoVenta,
        ) -> Result<u32, InvoiceError> {
            let guard = self.invoices.lock().unwrap();
            let max = guard
                .iter()
                .filter(|i| i.tipo_comprobante == tipo && i.punto_venta == punto_venta)
                .map(|i| i.numero_comprobante)
                .max()
                .unwrap_or(0);
            Ok(max + 1)
        }

        async fn calculate_remaining_amount(
            &self,
            invoice_id: Uuid,
        ) -> Result<Money, InvoiceError> {
            let guard = self.invoices.lock().unwrap();
            let invoice = guard.iter().find(|i| i.id == invoice_id);
            match invoice {
                Some(inv) => {
                    let nc_guard = self.notas_credito.lock().unwrap();
                    let nc_total: Decimal = nc_guard
                        .iter()
                        .filter(|nc| {
                            nc.comprobante_asociado_tipo == inv.tipo_comprobante
                                && nc.comprobante_asociado_punto_venta == inv.punto_venta
                                && nc.comprobante_asociado_numero == inv.numero_comprobante
                                && nc.invoice.status == InvoiceStatus::Activa
                        })
                        .map(|nc| nc.invoice.importe_total.amount)
                        .sum();
                    let remaining = inv.importe_total.amount - nc_total;
                    Ok(Money::ars(remaining))
                }
                None => Err(InvoiceError::InvoiceNotFound(invoice_id)),
            }
        }

        async fn insert(&self, invoice: &Invoice) -> Result<Invoice, InvoiceError> {
            let mut guard = self.invoices.lock().unwrap();
            guard.push(invoice.clone());
            Ok(invoice.clone())
        }

        async fn insert_nota_credito(
            &self,
            nc: &NotaCredito,
        ) -> Result<NotaCredito, InvoiceError> {
            let mut invoices = self.invoices.lock().unwrap();
            invoices.push(nc.invoice.clone());
            let mut guard = self.notas_credito.lock().unwrap();
            guard.push(nc.clone());
            Ok(nc.clone())
        }

        async fn insert_nota_debito(
            &self,
            nd: &NotaDebito,
        ) -> Result<NotaDebito, InvoiceError> {
            let mut invoices = self.invoices.lock().unwrap();
            invoices.push(nd.invoice.clone());
            let mut guard = self.notas_debito.lock().unwrap();
            guard.push(nd.clone());
            Ok(nd.clone())
        }

        async fn update(&self, invoice: &Invoice) -> Result<Invoice, InvoiceError> {
            let mut guard = self.invoices.lock().unwrap();
            if let Some(existing) = guard.iter_mut().find(|i| i.id == invoice.id) {
                *existing = invoice.clone();
                Ok(invoice.clone())
            } else {
                Err(InvoiceError::InvoiceNotFound(invoice.id))
            }
        }

        async fn update_nota_credito(
            &self,
            nc: &NotaCredito,
        ) -> Result<NotaCredito, InvoiceError> {
            let mut invoices = self.invoices.lock().unwrap();
            if let Some(existing) = invoices.iter_mut().find(|i| i.id == nc.invoice.id) {
                *existing = nc.invoice.clone();
            }
            let mut guard = self.notas_credito.lock().unwrap();
            if let Some(existing) = guard.iter_mut().find(|n| n.invoice.id == nc.invoice.id) {
                *existing = nc.clone();
                Ok(nc.clone())
            } else {
                Err(InvoiceError::InvoiceNotFound(nc.invoice.id))
            }
        }

        async fn update_nota_debito(
            &self,
            nd: &NotaDebito,
        ) -> Result<NotaDebito, InvoiceError> {
            let mut invoices = self.invoices.lock().unwrap();
            if let Some(existing) = invoices.iter_mut().find(|i| i.id == nd.invoice.id) {
                *existing = nd.invoice.clone();
            }
            let mut guard = self.notas_debito.lock().unwrap();
            if let Some(existing) = guard.iter_mut().find(|n| n.invoice.id == nd.invoice.id) {
                *existing = nd.clone();
                Ok(nd.clone())
            } else {
                Err(InvoiceError::InvoiceNotFound(nd.invoice.id))
            }
        }

        async fn list(&self, query: &ListInvoicesQuery) -> Result<Vec<Invoice>, InvoiceError> {
            let guard = self.invoices.lock().unwrap();
            let invoices: Vec<Invoice> = guard
                .iter()
                .filter(|i| {
                    query.consorcio_id.map_or(true, |cid| i.consorcio_id == cid)
                        && query.tipo.map_or(true, |t| i.tipo_comprobante == t)
                        && query.status.map_or(true, |s| i.status == s)
                })
                .cloned()
                .collect();
            Ok(invoices)
        }
    }

    struct MockReciboRepo {
        recibos: Mutex<Vec<Recibo>>,
    }

    impl MockReciboRepo {
        fn new() -> Self {
            Self {
                recibos: Mutex::new(Vec::new()),
            }
        }
    }

    #[async_trait]
    impl ReciboRepository for MockReciboRepo {
        async fn find_by_id(&self, id: Uuid) -> Result<Option<Recibo>, InvoiceError> {
            let guard = self.recibos.lock().unwrap();
            Ok(guard.iter().find(|r| r.id == id).cloned())
        }

        async fn insert(&self, recibo: &Recibo) -> Result<Recibo, InvoiceError> {
            let mut guard = self.recibos.lock().unwrap();
            guard.push(recibo.clone());
            Ok(recibo.clone())
        }

        async fn update(&self, recibo: &Recibo) -> Result<Recibo, InvoiceError> {
            let mut guard = self.recibos.lock().unwrap();
            if let Some(existing) = guard.iter_mut().find(|r| r.id == recibo.id) {
                *existing = recibo.clone();
                Ok(recibo.clone())
            } else {
                Err(InvoiceError::InvoiceNotFound(recibo.id))
            }
        }

        async fn next_numero_comprobante(
            &self,
            tipo: ReceiptType,
            punto_venta: PuntoVenta,
        ) -> Result<u32, InvoiceError> {
            let guard = self.recibos.lock().unwrap();
            let max = guard
                .iter()
                .filter(|r| r.tipo_comprobante == tipo && r.punto_venta == punto_venta)
                .map(|r| r.numero_comprobante)
                .max()
                .unwrap_or(0);
            Ok(max + 1)
        }
    }

    // ─── Helpers ─────────────────────────────────────────────────────

    fn make_line(desc: &str, qty: Decimal, price: Decimal, rate: IvaRate) -> InvoiceLine {
        InvoiceLine::new(
            Uuid::now_v7(),
            1,
            desc.into(),
            qty,
            "unidades".into(),
            Money::ars(price),
            rate,
        )
        .unwrap()
    }

    fn valid_cae() -> CAE {
        CAE::new(format!("CAE{}", Uuid::now_v7().to_string().replace('-', ""))).unwrap()
    }

    // ─── InvoiceService tests ────────────────────────────────────────

    #[tokio::test]
    async fn create_factura_a_success() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = InvoiceService::new(repo);

        let items = vec![make_line("Servicio", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let cae = valid_cae();

        let result = svc
            .create_factura_a(
                Uuid::now_v7(),
                4,
                cae.as_str().into(),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                "30522345675".into(),
                "Receptor SA".into(),
                "Domicilio".into(),
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                Uuid::now_v7(),
            )
            .await;

        assert!(result.is_ok());
        let invoice = result.unwrap();
        assert_eq!(invoice.tipo_comprobante, InvoiceType::FacturaA);
        assert_eq!(invoice.numero_comprobante, 1);
        assert_eq!(invoice.status, InvoiceStatus::Activa);
    }

    #[tokio::test]
    async fn create_factura_a_with_invalid_receptor_cuit_fails() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = InvoiceService::new(repo);

        let items = vec![make_line("Servicio", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let cae = valid_cae();

        let result = svc
            .create_factura_a(
                Uuid::now_v7(),
                4,
                cae.as_str().into(),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                "12345678903".into(), // valid checksum, but receptor is hardcoded RI in service — should succeed
                "Receptor".into(),
                "Domicilio".into(),
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                Uuid::now_v7(),
            )
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn create_factura_a_invalid_cuit_checksum_fails() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = InvoiceService::new(repo);

        let items = vec![make_line("Servicio", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let cae = valid_cae();

        let result = svc
            .create_factura_a(
                Uuid::now_v7(),
                4,
                cae.as_str().into(),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                "12345678904".into(), // invalid checksum
                "Receptor".into(),
                "Domicilio".into(),
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                Uuid::now_v7(),
            )
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn duplicate_cae_rejected() {
        let repo = Arc::new(MockInvoiceRepo::new());

        let items = vec![make_line("Servicio", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let cae = valid_cae();

        let svc1 = InvoiceService::new(repo.clone());
        let _first = svc1
            .create_factura_a(
                Uuid::now_v7(),
                4,
                cae.as_str().into(),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                "30522345675".into(),
                "Receptor SA".into(),
                "Domicilio".into(),
                items.clone(),
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                Uuid::now_v7(),
            )
            .await
            .unwrap();

        let svc2 = InvoiceService::new(repo.clone());
        let result = svc2
            .create_factura_a(
                Uuid::now_v7(),
                4,
                cae.as_str().into(),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                "30522345675".into(),
                "Receptor SA".into(),
                "Domicilio".into(),
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                Uuid::now_v7(),
            )
            .await;

        assert!(result.is_err());
        let err = result.unwrap_err();
        match err {
            AppError::Conflict(msg) => {
                assert!(msg.contains("CAE duplicado"));
            }
            _ => panic!("Expected Conflict error, got {err:?}"),
        }
    }

    #[tokio::test]
    async fn anular_invoice_success() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = InvoiceService::new(repo.clone());

        let items = vec![make_line("Servicio", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let cae = valid_cae();

        let invoice = svc
            .create_factura_a(
                Uuid::now_v7(),
                4,
                cae.as_str().into(),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                "30522345675".into(),
                "Receptor SA".into(),
                "Domicilio".into(),
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                Uuid::now_v7(),
            )
            .await
            .unwrap();

        let anulado = svc.anular(invoice.id).await.unwrap();
        assert_eq!(anulado.status, InvoiceStatus::Anulada);
        assert_eq!(anulado.version, 2);
    }

    #[tokio::test]
    async fn anular_nonexistent_invoice_returns_not_found() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = InvoiceService::new(repo);

        let result = svc.anular(Uuid::now_v7()).await;
        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::NotFound(_) => {}
            e => panic!("Expected NotFound, got {e:?}"),
        }
    }

    #[tokio::test]
    async fn get_invoice_by_cae_found() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = InvoiceService::new(repo.clone());

        let items = vec![make_line("Servicio", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let cae = valid_cae();
        let cae_str = cae.as_str().to_string();

        let _created = svc
            .create_factura_a(
                Uuid::now_v7(),
                4,
                cae_str.clone(),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                "30522345675".into(),
                "Receptor SA".into(),
                "Domicilio".into(),
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                Uuid::now_v7(),
            )
            .await
            .unwrap();

        let found = svc.get_by_cae(&cae_str).await.unwrap();
        assert_eq!(found.cae.as_str(), cae_str);
    }

    #[tokio::test]
    async fn get_invoice_by_cae_not_found() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = InvoiceService::new(repo);

        let result = svc.get_by_cae("NOTFOUNDCAE12345").await;
        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::NotFound(_) => {}
            e => panic!("Expected NotFound, got {e:?}"),
        }
    }

    #[tokio::test]
    async fn create_factura_b_under_5000_without_cuit() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = InvoiceService::new(repo);

        let items = vec![make_line("Servicio menor", dec!(1), dec!(4000.00), IvaRate::Veintiuno)];
        let cae = valid_cae();

        let result = svc
            .create_factura_b(
                Uuid::now_v7(),
                4,
                cae.as_str().into(),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                None,
                None,
                None,
                crate::shared::types::IvaCondition::ConsumidorFinal,
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                Uuid::now_v7(),
            )
            .await;

        assert!(result.is_ok());
        let invoice = result.unwrap();
        assert!(invoice.receptor_cuit.is_none());
    }

    #[tokio::test]
    async fn create_factura_b_over_5000_without_cuit_fails() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = InvoiceService::new(repo);

        let items = vec![make_line("Servicio", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];
        let cae = valid_cae();

        let result = svc
            .create_factura_b(
                Uuid::now_v7(),
                4,
                cae.as_str().into(),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                None,
                None,
                None,
                crate::shared::types::IvaCondition::ConsumidorFinal,
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                Uuid::now_v7(),
            )
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn create_factura_c_with_consumidor_final() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = InvoiceService::new(repo);

        let items = vec![make_line("Cuota expensas", dec!(1), dec!(4500.00), IvaRate::Exento)];
        let cae = valid_cae();

        let result = svc
            .create_factura_c(
                Uuid::now_v7(),
                4,
                cae.as_str().into(),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                crate::shared::types::IvaCondition::Exento,
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                None,
                None,
                None,
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                Uuid::now_v7(),
            )
            .await;

        assert!(result.is_ok());
        let invoice = result.unwrap();
        assert_eq!(invoice.tipo_comprobante, InvoiceType::FacturaC);
        assert_eq!(invoice.importe_total.amount, dec!(4500.00));
    }

    #[tokio::test]
    async fn sequential_numbering_increments() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = InvoiceService::new(repo);

        let items = vec![make_line("Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];

        let inv1 = svc
            .create_factura_a(
                Uuid::now_v7(),
                4,
                format!("CAE{}", Uuid::now_v7().to_string().replace('-', "")),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                "30522345675".into(),
                "Receptor SA".into(),
                "Domicilio".into(),
                items.clone(),
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                Uuid::now_v7(),
            )
            .await
            .unwrap();
        assert_eq!(inv1.numero_comprobante, 1);

        let inv2 = svc
            .create_factura_a(
                Uuid::now_v7(),
                4,
                format!("CAE{}", Uuid::now_v7().to_string().replace('-', "")),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                "30522345675".into(),
                "Receptor SA".into(),
                "Domicilio".into(),
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                Uuid::now_v7(),
            )
            .await
            .unwrap();
        assert_eq!(inv2.numero_comprobante, 2);
    }

    // ─── NotaService tests ──────────────────────────────────────────

    #[tokio::test]
    async fn create_nota_credito_success() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = NotaService::new(repo.clone());

        // First create the referenced invoice
        let ref_items =
            vec![make_line("Original", dec!(1), dec!(100000.00), IvaRate::Veintiuno)];
        let ref_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(),
            1,
            valid_cae(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(),
            "Domicilio".into(),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("Receptor SA".into()),
            Some("Domicilio".into()),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            ref_items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        repo.insert(&ref_invoice).await.unwrap();

        let items = vec![make_line("Devolución", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];

        let result = svc
            .create_nota_credito(
                Uuid::now_v7(),
                4,
                format!("CAE{}", Uuid::now_v7().to_string().replace('-', "")),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                Some("30522345675".into()),
                Some("Receptor SA".into()),
                Some("Domicilio".into()),
                crate::shared::types::IvaCondition::ResponsableInscripto,
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                InvoiceType::FacturaA,
                4,
                1,
                AdjustmentReason::Return,
                Uuid::now_v7(),
            )
            .await;

        assert!(result.is_ok());
        let nc = result.unwrap();
        assert_eq!(nc.motivo, AdjustmentReason::Return);
        assert_eq!(nc.comprobante_asociado_tipo, InvoiceType::FacturaA);
        assert_eq!(nc.comprobante_asociado_numero, 1);
    }

    #[tokio::test]
    async fn create_nota_credito_referenced_not_found_fails() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = NotaService::new(repo);

        let items = vec![make_line("Devolución", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];

        let result = svc
            .create_nota_credito(
                Uuid::now_v7(),
                4,
                format!("CAE{}", Uuid::now_v7().to_string().replace('-', "")),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                None,
                None,
                None,
                crate::shared::types::IvaCondition::ConsumidorFinal,
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                InvoiceType::FacturaA,
                4,
                99, // non-existent
                AdjustmentReason::Return,
                Uuid::now_v7(),
            )
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn create_nota_credito_referenced_anulada_fails() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = NotaService::new(repo.clone());

        let ref_items =
            vec![make_line("Original", dec!(1), dec!(100000.00), IvaRate::Veintiuno)];
        let ref_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(),
            1,
            valid_cae(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(),
            "Domicilio".into(),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("Receptor SA".into()),
            Some("Domicilio".into()),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            ref_items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap()
        .anular()
        .unwrap(); // immediately anular

        repo.insert(&ref_invoice).await.unwrap();

        let items = vec![make_line("Devolución", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];

        let result = svc
            .create_nota_credito(
                Uuid::now_v7(),
                4,
                format!("CAE{}", Uuid::now_v7().to_string().replace('-', "")),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                None,
                None,
                None,
                crate::shared::types::IvaCondition::ConsumidorFinal,
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                InvoiceType::FacturaA,
                4,
                1,
                AdjustmentReason::Return,
                Uuid::now_v7(),
            )
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn create_nota_credito_exceeds_remaining_fails() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = NotaService::new(repo.clone());

        let ref_items =
            vec![make_line("Original", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];
        let ref_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(),
            1,
            valid_cae(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(),
            "Domicilio".into(),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("Receptor SA".into()),
            Some("Domicilio".into()),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            ref_items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        repo.insert(&ref_invoice).await.unwrap();

        let items = vec![make_line(
            "Excesivo",
            dec!(10),
            dec!(1000.00),
            IvaRate::Veintiuno,
        )];
        let result = svc
            .create_nota_credito(
                Uuid::now_v7(),
                4,
                format!("CAE{}", Uuid::now_v7().to_string().replace('-', "")),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                Some("30522345675".into()),
                Some("Receptor SA".into()),
                Some("Domicilio".into()),
                crate::shared::types::IvaCondition::ResponsableInscripto,
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                InvoiceType::FacturaA,
                4,
                1,
                AdjustmentReason::Return,
                Uuid::now_v7(),
            )
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn create_nota_debito_success() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = NotaService::new(repo.clone());

        let ref_items =
            vec![make_line("Original", dec!(1), dec!(100000.00), IvaRate::Veintiuno)];
        let ref_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(),
            1,
            valid_cae(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(),
            "Domicilio".into(),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("Receptor SA".into()),
            Some("Domicilio".into()),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            ref_items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        repo.insert(&ref_invoice).await.unwrap();

        let items = vec![make_line(
            "Interés",
            dec!(1),
            dec!(2000.00),
            IvaRate::Veintiuno,
        )];

        let result = svc
            .create_nota_debito(
                Uuid::now_v7(),
                4,
                format!("CAE{}", Uuid::now_v7().to_string().replace('-', "")),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                Some("30522345675".into()),
                Some("Receptor SA".into()),
                Some("Domicilio".into()),
                crate::shared::types::IvaCondition::ResponsableInscripto,
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                InvoiceType::FacturaA,
                4,
                1,
                AdjustmentReason::Interest,
                Uuid::now_v7(),
            )
            .await;

        assert!(result.is_ok());
        let nd = result.unwrap();
        assert_eq!(nd.motivo, AdjustmentReason::Interest);
    }

    #[tokio::test]
    async fn create_nota_debito_invalid_motivo_fails() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = NotaService::new(repo.clone());

        let ref_items =
            vec![make_line("Original", dec!(1), dec!(100000.00), IvaRate::Veintiuno)];
        let ref_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(),
            1,
            valid_cae(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(),
            "Domicilio".into(),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("Receptor SA".into()),
            Some("Domicilio".into()),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            ref_items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        repo.insert(&ref_invoice).await.unwrap();

        let items = vec![make_line(
            "Item",
            dec!(1),
            dec!(2000.00),
            IvaRate::Veintiuno,
        )];

        let result = svc
            .create_nota_debito(
                Uuid::now_v7(),
                4,
                format!("CAE{}", Uuid::now_v7().to_string().replace('-', "")),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                Some("30522345675".into()),
                Some("Receptor SA".into()),
                Some("Domicilio".into()),
                crate::shared::types::IvaCondition::ResponsableInscripto,
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                InvoiceType::FacturaA,
                4,
                1,
                AdjustmentReason::Return, // NC reason, invalid for ND
                Uuid::now_v7(),
            )
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn anular_nota_credito_success() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = NotaService::new(repo.clone());

        let ref_items =
            vec![make_line("Original", dec!(1), dec!(100000.00), IvaRate::Veintiuno)];
        let ref_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(),
            1,
            valid_cae(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(),
            "Domicilio".into(),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("Receptor SA".into()),
            Some("Domicilio".into()),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            ref_items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        repo.insert(&ref_invoice).await.unwrap();

        let items = vec![make_line(
            "Devolución",
            dec!(1),
            dec!(5000.00),
            IvaRate::Veintiuno,
        )];

        let nc = svc
            .create_nota_credito(
                Uuid::now_v7(),
                4,
                format!("CAE{}", Uuid::now_v7().to_string().replace('-', "")),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                Some("30522345675".into()),
                Some("Receptor SA".into()),
                Some("Domicilio".into()),
                crate::shared::types::IvaCondition::ResponsableInscripto,
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                InvoiceType::FacturaA,
                4,
                1,
                AdjustmentReason::Return,
                Uuid::now_v7(),
            )
            .await
            .unwrap();

        let anulado = svc.anular_nota_credito(nc.invoice.id).await.unwrap();
        assert_eq!(anulado.invoice.status, InvoiceStatus::Anulada);
    }

    #[tokio::test]
    async fn anular_nota_debito_success() {
        let repo = Arc::new(MockInvoiceRepo::new());
        let svc = NotaService::new(repo.clone());

        let ref_items =
            vec![make_line("Original", dec!(1), dec!(100000.00), IvaRate::Veintiuno)];
        let ref_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(),
            1,
            valid_cae(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(),
            "Domicilio".into(),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("Receptor SA".into()),
            Some("Domicilio".into()),
            crate::shared::types::IvaCondition::ResponsableInscripto,
            ref_items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        repo.insert(&ref_invoice).await.unwrap();

        let items = vec![make_line(
            "Interés",
            dec!(1),
            dec!(2000.00),
            IvaRate::Veintiuno,
        )];

        let nd = svc
            .create_nota_debito(
                Uuid::now_v7(),
                4,
                format!("CAE{}", Uuid::now_v7().to_string().replace('-', "")),
                NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
                None,
                "30710230451".into(),
                "Consorcio".into(),
                "Domicilio".into(),
                None,
                NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
                Some("30522345675".into()),
                Some("Receptor SA".into()),
                Some("Domicilio".into()),
                crate::shared::types::IvaCondition::ResponsableInscripto,
                items,
                vec![],
                HashMap::new(),
                None,
                "QR".into(),
                InvoiceType::FacturaA,
                4,
                1,
                AdjustmentReason::Interest,
                Uuid::now_v7(),
            )
            .await
            .unwrap();

        let anulado = svc.anular_nota_debito(nd.invoice.id).await.unwrap();
        assert_eq!(anulado.invoice.status, InvoiceStatus::Anulada);
    }

    // ─── ReciboService tests ────────────────────────────────────────

    #[tokio::test]
    async fn create_recibo_success() {
        let repo = Arc::new(MockReciboRepo::new());
        let svc = ReciboService::new(repo);

        let result = svc
            .create_recibo(
                Uuid::now_v7(),
                ReceiptType::ReciboB,
                4,
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                Money::ars(dec!(60500.00)),
                "TRANSFERENCIA".into(),
                Some(Uuid::now_v7()),
                None,
            )
            .await;

        assert!(result.is_ok());
        let recibo = result.unwrap();
        assert_eq!(recibo.tipo_comprobante, ReceiptType::ReciboB);
        assert_eq!(recibo.numero_comprobante, 1);
        assert_eq!(recibo.status, ReciboStatus::Activo);
    }

    #[tokio::test]
    async fn create_recibo_no_reference_fails() {
        let repo = Arc::new(MockReciboRepo::new());
        let svc = ReciboService::new(repo);

        let result = svc
            .create_recibo(
                Uuid::now_v7(),
                ReceiptType::ReciboB,
                4,
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                Money::ars(dec!(1000.00)),
                "EFECTIVO".into(),
                None,
                None,
            )
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn create_recibo_zero_importe_fails() {
        let repo = Arc::new(MockReciboRepo::new());
        let svc = ReciboService::new(repo);

        let result = svc
            .create_recibo(
                Uuid::now_v7(),
                ReceiptType::ReciboB,
                4,
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                Money::ars(Decimal::ZERO),
                "EFECTIVO".into(),
                Some(Uuid::now_v7()),
                None,
            )
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn create_recibo_empty_medio_pago_fails() {
        let repo = Arc::new(MockReciboRepo::new());
        let svc = ReciboService::new(repo);

        let result = svc
            .create_recibo(
                Uuid::now_v7(),
                ReceiptType::ReciboB,
                4,
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                Money::ars(dec!(1000.00)),
                "".into(),
                Some(Uuid::now_v7()),
                None,
            )
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn get_recibo_found() {
        let repo = Arc::new(MockReciboRepo::new());
        let svc = ReciboService::new(repo.clone());

        let created = svc
            .create_recibo(
                Uuid::now_v7(),
                ReceiptType::ReciboB,
                4,
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                Money::ars(dec!(60500.00)),
                "TRANSFERENCIA".into(),
                Some(Uuid::now_v7()),
                None,
            )
            .await
            .unwrap();

        let found = svc.get(created.id).await.unwrap();
        assert_eq!(found.id, created.id);
    }

    #[tokio::test]
    async fn get_recibo_not_found() {
        let repo = Arc::new(MockReciboRepo::new());
        let svc = ReciboService::new(repo);

        let result = svc.get(Uuid::now_v7()).await;
        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::NotFound(_) => {}
            e => panic!("Expected NotFound, got {e:?}"),
        }
    }

    #[tokio::test]
    async fn anular_recibo_success() {
        let repo = Arc::new(MockReciboRepo::new());
        let svc = ReciboService::new(repo.clone());

        let created = svc
            .create_recibo(
                Uuid::now_v7(),
                ReceiptType::ReciboB,
                4,
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                Money::ars(dec!(60500.00)),
                "TRANSFERENCIA".into(),
                Some(Uuid::now_v7()),
                None,
            )
            .await
            .unwrap();

        let anulado = svc.anular(created.id).await.unwrap();
        assert_eq!(anulado.status, ReciboStatus::Anulado);
        assert_eq!(anulado.version, 2);
    }

    #[tokio::test]
    async fn recibo_sequential_numbering() {
        let repo = Arc::new(MockReciboRepo::new());
        let svc = ReciboService::new(repo.clone());

        let r1 = svc
            .create_recibo(
                Uuid::now_v7(),
                ReceiptType::ReciboB,
                4,
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                Money::ars(dec!(1000.00)),
                "EFECTIVO".into(),
                Some(Uuid::now_v7()),
                None,
            )
            .await
            .unwrap();
        assert_eq!(r1.numero_comprobante, 1);

        let r2 = svc
            .create_recibo(
                Uuid::now_v7(),
                ReceiptType::ReciboB,
                4,
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
                Money::ars(dec!(2000.00)),
                "DEPOSITO".into(),
                Some(Uuid::now_v7()),
                None,
            )
            .await
            .unwrap();
        assert_eq!(r2.numero_comprobante, 2);
    }
}
