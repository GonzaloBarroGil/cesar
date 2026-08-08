use crate::shared::types::{CUIT, IvaCondition, Money, Timestamp};
use async_trait::async_trait;
use chrono::NaiveDate;
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fmt;
use uuid::Uuid;

// ─── Type aliases ───────────────────────────────────────────────────────────

pub type InvoiceId = Uuid;
pub type ReciboId = Uuid;

// ─── Enums ──────────────────────────────────────────────────────────────────

/// Invoice type per ARCA RG 4290/2018
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum InvoiceType {
    /// Factura A: RI → RI, discriminates IVA
    #[serde(rename = "001")]
    FacturaA = 1,
    /// Factura B: RI → CF/Exento/Mono, does NOT discriminate IVA
    #[serde(rename = "006")]
    FacturaB = 6,
    /// Factura C: Any → CF/Exento, does NOT discriminate IVA
    #[serde(rename = "011")]
    FacturaC = 11,
    /// Factura A con leyenda: RI con inconsistencias fiscales → RI, discriminates IVA
    #[serde(rename = "051")]
    FacturaARet = 51,
}

impl InvoiceType {
    /// Returns the ARCA numeric code
    pub fn as_code(&self) -> &'static str {
        match self {
            InvoiceType::FacturaA => "001",
            InvoiceType::FacturaB => "006",
            InvoiceType::FacturaC => "011",
            InvoiceType::FacturaARet => "051",
        }
    }

    /// Whether this invoice type discriminates IVA rates (Factura A / A con leyenda)
    pub fn discriminates_iva(&self) -> bool {
        matches!(self, InvoiceType::FacturaA | InvoiceType::FacturaARet)
    }

    /// Whether this type requires receptor CUIT by nature (Factura A always)
    pub fn always_requires_receptor_cuit(&self) -> bool {
        matches!(self, InvoiceType::FacturaA | InvoiceType::FacturaARet)
    }
}

impl fmt::Display for InvoiceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_code())
    }
}

/// Receipt type per ARCA
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum ReceiptType {
    /// Recibo B: for RI/Mono/Exento recipients
    #[serde(rename = "009")]
    ReciboB = 9,
    /// Recibo C: for CF/Exento recipients
    #[serde(rename = "015")]
    ReciboC = 15,
}

impl ReceiptType {
    pub fn as_code(&self) -> &'static str {
        match self {
            ReceiptType::ReciboB => "009",
            ReceiptType::ReciboC => "015",
        }
    }
}

impl fmt::Display for ReceiptType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_code())
    }
}

/// IVA rate per ARCA/ALICUOTAS
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum IvaRate {
    /// 21% — general rate
    Veintiuno,
    /// 10.5% — reduced rate
    DiezComaCinco,
    /// 27% — services / utilities
    Veintisiete,
    /// 0% — gravado at zero
    Cero,
    /// Exempt from IVA
    Exento,
}

impl IvaRate {
    /// Returns the IVA rate as a decimal multiplier (e.g. 0.21, 0.105, 0.27, 0.0)
    pub fn as_multiplier(&self) -> Decimal {
        match self {
            IvaRate::Veintiuno => Decimal::new(21, 2),    // 0.21
            IvaRate::DiezComaCinco => Decimal::new(105, 3), // 0.105
            IvaRate::Veintisiete => Decimal::new(27, 2),   // 0.27
            IvaRate::Cero => Decimal::ZERO,
            IvaRate::Exento => Decimal::ZERO,
        }
    }

    /// Returns the percentage value (21, 10.5, 27, 0, 0)
    pub fn as_percentage(&self) -> Decimal {
        match self {
            IvaRate::Veintiuno => Decimal::new(21, 0),
            IvaRate::DiezComaCinco => Decimal::new(105, 1), // 10.5
            IvaRate::Veintisiete => Decimal::new(27, 0),
            IvaRate::Cero => Decimal::ZERO,
            IvaRate::Exento => Decimal::ZERO,
        }
    }

    /// True if this rate generates taxable IVA (nonzero)
    pub fn is_taxable(&self) -> bool {
        matches!(self, IvaRate::Veintiuno | IvaRate::DiezComaCinco | IvaRate::Veintisiete)
    }
}

impl fmt::Display for IvaRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IvaRate::Veintiuno => write!(f, "21%"),
            IvaRate::DiezComaCinco => write!(f, "10.5%"),
            IvaRate::Veintisiete => write!(f, "27%"),
            IvaRate::Cero => write!(f, "0%"),
            IvaRate::Exento => write!(f, "EXENTO"),
        }
    }
}

/// Invoice status — follows P3 immutable audit
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum InvoiceStatus {
    Activa,
    Anulada,
}

impl fmt::Display for InvoiceStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InvoiceStatus::Activa => write!(f, "ACTIVA"),
            InvoiceStatus::Anulada => write!(f, "ANULADA"),
        }
    }
}

/// Recibo status — follows P3 immutable audit
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum ReciboStatus {
    Activo,
    Anulado,
}

/// Adjustment reason for Nota de Crédito / Nota de Débito
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum AdjustmentReason {
    // ── Nota de Crédito reasons ──
    Return,
    Discount,
    Cancellation,
    Error,
    PostBillingDiscount,
    // ── Nota de Débito reasons ──
    AdditionalCharge,
    PriceAdjustment,
    Interest,
    Other,
}

impl AdjustmentReason {
    /// Returns true if this reason is valid for a Nota de Crédito
    pub fn is_valid_for_nc(&self) -> bool {
        matches!(
            self,
            AdjustmentReason::Return
                | AdjustmentReason::Discount
                | AdjustmentReason::Cancellation
                | AdjustmentReason::Error
                | AdjustmentReason::PostBillingDiscount
        )
    }

    /// Returns true if this reason is valid for a Nota de Débito
    pub fn is_valid_for_nd(&self) -> bool {
        matches!(
            self,
            AdjustmentReason::AdditionalCharge
                | AdjustmentReason::PriceAdjustment
                | AdjustmentReason::Interest
                | AdjustmentReason::Other
        )
    }
}

// ─── Value Objects ──────────────────────────────────────────────────────────

/// CAE (Código de Autorización Electrónico) — RG 4291 Art. 12
/// Alphanumeric, non-empty, minimum 10 characters
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct CAE(String);

impl CAE {
    /// Creates a new CAE, validating alphanumeric format and non-emptiness.
    /// Minimum length: 10 characters.
    pub fn new(value: String) -> Result<Self, InvoiceError> {
        let trimmed = value.trim().to_string();
        if trimmed.is_empty() {
            return Err(InvoiceError::InvalidCaeFormat(
                "CAE must be non-empty".into(),
            ));
        }
        if trimmed.len() < 10 {
            return Err(InvoiceError::InvalidCaeFormat(
                "CAE must be at least 10 characters".into(),
            ));
        }
        if !trimmed.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(InvoiceError::InvalidCaeFormat(
                "CAE must be alphanumeric".into(),
            ));
        }
        Self::validate_arca_format(&trimmed)?;
        Ok(Self(trimmed))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[cfg(feature = "strict-cae")]
    fn validate_arca_format(value: &str) -> Result<(), InvoiceError> {
        if value.len() != 14 || !value.chars().all(|c| c.is_ascii_digit()) {
            return Err(InvoiceError::InvalidCaeFormat(
                "CAE must be exactly 14 digits (ARCA format)".into(),
            ));
        }
        Ok(())
    }

    #[cfg(not(feature = "strict-cae"))]
    fn validate_arca_format(_value: &str) -> Result<(), InvoiceError> {
        Ok(())
    }
}

impl fmt::Display for CAE {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Punto de Venta ARCA — 4-digit field (1..9999), zero-padded display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct PuntoVenta(u16);

impl PuntoVenta {
    pub fn new(value: u16) -> Result<Self, InvoiceError> {
        if value < 1 {
            return Err(InvoiceError::InvalidPuntoVenta(value));
        }
        Ok(Self(value))
    }

    pub fn as_u16(&self) -> u16 {
        self.0
    }
}

impl fmt::Display for PuntoVenta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}", self.0)
    }
}

/// A tax line item for "otros impuestos" (e.g. IIBB, municipal taxes)
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TaxLine {
    pub concepto: String,
    pub importe: Money,
}

impl TaxLine {
    pub fn new(concepto: String, importe: Money) -> Result<Self, InvoiceError> {
        if concepto.trim().is_empty() {
            return Err(InvoiceError::InvalidTaxLine("concepto must be non-empty".into()));
        }
        if importe.is_negative() {
            return Err(InvoiceError::InvalidTaxLine("importe must not be negative".into()));
        }
        Ok(Self { concepto, importe })
    }
}

// ─── InvoiceLine ────────────────────────────────────────────────────────────

/// A single line item in an invoice.
/// Invariant: subtotal = cantidad × precio_unitario (validated on construction)
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct InvoiceLine {
    pub id: Uuid,
    pub invoice_id: Uuid,
    pub orden: u16,
    pub descripcion: String,
    pub cantidad: Decimal,
    pub unidad_medida: String,
    pub precio_unitario: Money,
    pub subtotal: Money,
    pub alicuota_iva: IvaRate,
    pub importe_iva: Money,
}

impl InvoiceLine {
    /// Creates a new InvoiceLine, computing subtotal and IVA automatically.
    pub fn new(
        invoice_id: Uuid,
        orden: u16,
        descripcion: String,
        cantidad: Decimal,
        unidad_medida: String,
        precio_unitario: Money,
        alicuota_iva: IvaRate,
    ) -> Result<Self, InvoiceError> {
        // Validate non-empty descripcion
        if descripcion.trim().is_empty() {
            return Err(InvoiceError::InvalidInvoiceLine(
                "descripcion must be non-empty".into(),
            ));
        }
        // Validate cantidad >= 0
        if cantidad < Decimal::ZERO {
            return Err(InvoiceError::InvalidInvoiceLine(
                "cantidad must be non-negative".into(),
            ));
        }
        // Validate precio_unitario >= 0
        if precio_unitario.amount < Decimal::ZERO {
            return Err(InvoiceError::InvalidInvoiceLine(
                "precio_unitario must be non-negative".into(),
            ));
        }

        // subtotal = cantidad × precio_unitario (rounded to 2dp)
        let subtotal_amount = (cantidad * precio_unitario.amount).round_dp(2);
        let subtotal = Money::ars(subtotal_amount);

        // importe_iva = subtotal × rate (rounded to 2dp)
        let iva_amount = (subtotal_amount * alicuota_iva.as_multiplier()).round_dp(2);
        let importe_iva = Money::ars(iva_amount);

        Ok(Self {
            id: Uuid::now_v7(),
            invoice_id,
            orden,
            descripcion,
            cantidad,
            unidad_medida,
            precio_unitario,
            subtotal,
            alicuota_iva,
            importe_iva,
        })
    }

    /// Reconstructs an InvoiceLine from database, validating subtotal invariant.
    pub fn reconstruct(
        id: Uuid,
        invoice_id: Uuid,
        orden: u16,
        descripcion: String,
        cantidad: Decimal,
        unidad_medida: String,
        precio_unitario: Money,
        subtotal: Money,
        alicuota_iva: IvaRate,
        importe_iva: Money,
    ) -> Result<Self, InvoiceError> {
        // Validate subtotal invariant
        let expected_subtotal = (cantidad * precio_unitario.amount).round_dp(2);
        if subtotal.amount != expected_subtotal {
            return Err(InvoiceError::InvoiceLineSubtotalMismatch {
                expected: expected_subtotal,
                got: subtotal.amount,
            });
        }
        // Validate IVA
        let expected_iva = (subtotal.amount * alicuota_iva.as_multiplier()).round_dp(2);
        if importe_iva.amount != expected_iva {
            return Err(InvoiceError::InvoiceLineIvaMismatch {
                expected: expected_iva,
                got: importe_iva.amount,
            });
        }
        Ok(Self {
            id,
            invoice_id,
            orden,
            descripcion,
            cantidad,
            unidad_medida,
            precio_unitario,
            subtotal,
            alicuota_iva,
            importe_iva,
        })
    }

    /// The total of this line (subtotal + IVA)
    pub fn total_linea(&self) -> Money {
        Money::ars(self.subtotal.amount + self.importe_iva.amount)
    }

    /// The net amount (subtotal) before IVA
    pub fn neto(&self) -> Money {
        self.subtotal.clone()
    }
}

// ─── Invoice ────────────────────────────────────────────────────────────────

/// Aggregate root: ARCA-compliant electronic invoice (Factura A/B/C/A-ret)
///
/// Invariants enforced at construction:
/// - I1: FacturaA/051 requires receptor_cuit and receptor_condicion_iva = RI
/// - I2: FacturaB/C with importe_total >= $5,000 requires receptor_cuit
/// - I3: CAE required for all electronic invoices (Factura A/B/C/051)
/// - I5: importe_total = sum of all components
/// - I6: iva_contenido = sum of all iva_* fields (RG 5614/2024)
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Invoice {
    pub id: Uuid,
    pub consorcio_id: Uuid,
    pub tipo_comprobante: InvoiceType,
    pub punto_venta: PuntoVenta,
    pub numero_comprobante: u32,
    pub cae: CAE,
    pub cae_vencimiento: NaiveDate,
    pub fecha_emision: NaiveDate,
    pub fecha_vencimiento: Option<NaiveDate>,

    // Emisor
    pub emisor_cuit: CUIT,
    pub emisor_razon_social: String,
    pub emisor_domicilio: String,
    pub emisor_condicion_iva: IvaCondition,
    pub emisor_iibb: Option<String>,
    pub emisor_inicio_actividades: NaiveDate,

    // Receptor
    pub receptor_cuit: Option<CUIT>,
    pub receptor_razon_social: Option<String>,
    pub receptor_domicilio: Option<String>,
    pub receptor_condicion_iva: IvaCondition,

    // Items
    pub items: Vec<InvoiceLine>,

    // IVA breakdown (populated only for IVA-discriminating types)
    pub neto_gravado_21: Money,
    pub iva_21: Money,
    pub neto_gravado_105: Money,
    pub iva_105: Money,
    pub neto_gravado_27: Money,
    pub iva_27: Money,
    pub neto_exento: Money,
    pub neto_no_gravado: Money,

    // Other taxes
    pub otros_impuestos: Vec<TaxLine>,

    // Totals
    pub importe_total: Money,
    /// IVA Contenido — RG 5614/2024 (sum of all iva_* fields, always computed)
    pub iva_contenido: Money,

    // ARCA additional data
    pub qr_code: String,
    pub adicionales_rg: HashMap<String, String>,
    pub leyenda: Option<String>,

    // Audit fields (P3: Immutable Audit)
    pub status: InvoiceStatus,
    pub hash: String,
    pub version: u32,
    pub created_at: Timestamp,
    pub created_by: Uuid,
    pub tombstone: bool,
}

impl Invoice {
    /// Creates a new Invoice, computing all derived fields from items.
    /// Validates all structural invariants.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        consorcio_id: Uuid,
        tipo_comprobante: InvoiceType,
        punto_venta: PuntoVenta,
        numero_comprobante: u32,
        cae: CAE,
        cae_vencimiento: NaiveDate,
        fecha_emision: NaiveDate,
        fecha_vencimiento: Option<NaiveDate>,
        // Emisor
        emisor_cuit: CUIT,
        emisor_razon_social: String,
        emisor_domicilio: String,
        emisor_condicion_iva: IvaCondition,
        emisor_iibb: Option<String>,
        emisor_inicio_actividades: NaiveDate,
        // Receptor
        receptor_cuit: Option<CUIT>,
        receptor_razon_social: Option<String>,
        receptor_domicilio: Option<String>,
        receptor_condicion_iva: IvaCondition,
        // Items
        items: Vec<InvoiceLine>,
        // Other
        otros_impuestos: Vec<TaxLine>,
        adicionales_rg: HashMap<String, String>,
        leyenda: Option<String>,
        qr_code: String,
        created_by: Uuid,
        is_wholesale: bool,
        is_locacion_inmuebles: bool,
    ) -> Result<Self, InvoiceError> {
        let id = Uuid::now_v7();

        // ── I3: CAE required (all electronic invoices) ──
        // (cae is already validated as non-empty by CAE::new)

        // ── Validate CAE expiry ──
        if cae_vencimiento < fecha_emision {
            return Err(InvoiceError::CaeAlreadyExpired {
                cae_vencimiento,
                fecha_emision,
            });
        }

        // ── I1: FacturaA/051 requires receptor_cuit and receptor RI ──
        if tipo_comprobante.always_requires_receptor_cuit() {
            if receptor_cuit.is_none() {
                return Err(InvoiceError::FacturaARequiresReceptorCuit);
            }
            if receptor_condicion_iva != IvaCondition::ResponsableInscripto {
                return Err(InvoiceError::FacturaARequiresReceptorRi);
            }
        }

        // ── Compute IVA breakdown from items ──
        let mut neto_21 = Decimal::ZERO;
        let mut neto_105 = Decimal::ZERO;
        let mut neto_27 = Decimal::ZERO;
        let mut neto_exento = Decimal::ZERO;
        let mut neto_no_gravado = Decimal::ZERO;
        let mut iva_21 = Decimal::ZERO;
        let mut iva_105 = Decimal::ZERO;
        let mut iva_27 = Decimal::ZERO;

        for item in &items {
            match item.alicuota_iva {
                IvaRate::Veintiuno => {
                    neto_21 += item.subtotal.amount;
                    iva_21 += item.importe_iva.amount;
                }
                IvaRate::DiezComaCinco => {
                    neto_105 += item.subtotal.amount;
                    iva_105 += item.importe_iva.amount;
                }
                IvaRate::Veintisiete => {
                    neto_27 += item.subtotal.amount;
                    iva_27 += item.importe_iva.amount;
                }
                IvaRate::Cero => {
                    neto_no_gravado += item.subtotal.amount;
                }
                IvaRate::Exento => {
                    neto_exento += item.subtotal.amount;
                }
            }
        }

        // Round all to 2dp
        neto_21 = neto_21.round_dp(2);
        neto_105 = neto_105.round_dp(2);
        neto_27 = neto_27.round_dp(2);
        neto_exento = neto_exento.round_dp(2);
        neto_no_gravado = neto_no_gravado.round_dp(2);
        iva_21 = iva_21.round_dp(2);
        iva_105 = iva_105.round_dp(2);
        iva_27 = iva_27.round_dp(2);

        // ── I6: iva_contenido = sum of all iva_* (RG 5614/2024) ──
        let iva_contenido_amount = (iva_21 + iva_105 + iva_27).round_dp(2);

        // Sum others (otros_impuestos)
        let otros_impuestos_total: Decimal = otros_impuestos
            .iter()
            .map(|t| t.importe.amount)
            .sum();

        // ── I5: importe_total = sum of all components ──
        let importe_total_amount = (neto_21
            + iva_21
            + neto_105
            + iva_105
            + neto_27
            + iva_27
            + neto_exento
            + neto_no_gravado
            + otros_impuestos_total)
            .round_dp(2);

        // ── I2: FacturaB/C with importe >= $5,000 requires receptor_cuit ──
        if matches!(tipo_comprobante, InvoiceType::FacturaB | InvoiceType::FacturaC) {
            let cinco_mil = Decimal::new(5000, 0);
            if importe_total_amount >= cinco_mil && receptor_cuit.is_none() {
                let label = if tipo_comprobante == InvoiceType::FacturaB {
                    "FACTURA_B"
                } else {
                    "FACTURA_C"
                };
                return Err(InvoiceError::FacturaBCRequiresReceptorCuit {
                    invoice_type: label.into(),
                    importe_total: importe_total_amount,
                });
            }
        }

        // ── I2b: FacturaB mayorista requires receptor_cuit (RG 1415 AX II) ──
        if is_wholesale && tipo_comprobante == InvoiceType::FacturaB && receptor_cuit.is_none() {
            return Err(InvoiceError::FacturaBMayoristaRequiresReceptorCuit);
        }

        // ── I1a: Factura A requiere adicionales RG 4004 (locación inmuebles) ──
        if is_locacion_inmuebles && tipo_comprobante.discriminates_iva() {
            for required in &["17", "18.1", "18.2"] {
                if !adicionales_rg.contains_key(*required) {
                    return Err(InvoiceError::MissingAdicionalesRgField {
                        code: required.to_string(),
                    });
                }
            }
        }

        // ── Zero-out IVA breakdown for non-discriminating types ──
        let (display_neto_21, display_iva_21, display_neto_105, display_iva_105, display_neto_27, display_iva_27) =
            if tipo_comprobante.discriminates_iva() {
                (neto_21, iva_21, neto_105, iva_105, neto_27, iva_27)
            } else {
                // Factura B/C: IVA is embedded in the price, not broken out
                // We still compute iva_contenido for RG 5614 display
                (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO, Decimal::ZERO, Decimal::ZERO, Decimal::ZERO)
            };

        // ── Build the invoice ──
        let mut invoice = Self {
            id,
            consorcio_id,
            tipo_comprobante,
            punto_venta,
            numero_comprobante,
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
            receptor_condicion_iva,
            items,
            neto_gravado_21: Money::ars(display_neto_21),
            iva_21: Money::ars(display_iva_21),
            neto_gravado_105: Money::ars(display_neto_105),
            iva_105: Money::ars(display_iva_105),
            neto_gravado_27: Money::ars(display_neto_27),
            iva_27: Money::ars(display_iva_27),
            neto_exento: Money::ars(neto_exento),
            neto_no_gravado: Money::ars(neto_no_gravado),
            otros_impuestos,
            importe_total: Money::ars(importe_total_amount),
            iva_contenido: Money::ars(iva_contenido_amount),
            qr_code,
            adicionales_rg,
            leyenda,
            status: InvoiceStatus::Activa,
            hash: String::new(), // computed below
            version: 1,
            created_at: chrono::Utc::now(),
            created_by,
            tombstone: false,
        };

        // Compute hash on the fully built invoice
        invoice.hash = invoice.compute_hash();

        Ok(invoice)
    }

    /// Full reconstruction from database (e.g. for repository reads).
    /// Validates all invariants match the stored data.
    #[allow(clippy::too_many_arguments)]
    pub fn reconstruct(
        id: Uuid,
        consorcio_id: Uuid,
        tipo_comprobante: InvoiceType,
        punto_venta: PuntoVenta,
        numero_comprobante: u32,
        cae: CAE,
        cae_vencimiento: NaiveDate,
        fecha_emision: NaiveDate,
        fecha_vencimiento: Option<NaiveDate>,
        emisor_cuit: CUIT,
        emisor_razon_social: String,
        emisor_domicilio: String,
        emisor_condicion_iva: IvaCondition,
        emisor_iibb: Option<String>,
        emisor_inicio_actividades: NaiveDate,
        receptor_cuit: Option<CUIT>,
        receptor_razon_social: Option<String>,
        receptor_domicilio: Option<String>,
        receptor_condicion_iva: IvaCondition,
        items: Vec<InvoiceLine>,
        neto_gravado_21: Money,
        iva_21: Money,
        neto_gravado_105: Money,
        iva_105: Money,
        neto_gravado_27: Money,
        iva_27: Money,
        neto_exento: Money,
        neto_no_gravado: Money,
        otros_impuestos: Vec<TaxLine>,
        importe_total: Money,
        iva_contenido: Money,
        qr_code: String,
        adicionales_rg: HashMap<String, String>,
        leyenda: Option<String>,
        status: InvoiceStatus,
        hash: String,
        version: u32,
        created_at: Timestamp,
        created_by: Uuid,
        tombstone: bool,
    ) -> Result<Self, InvoiceError> {
        // ── Validate importe_total (I5) ──
        let computed_total = Self::compute_importe_total_from_parts(
            &neto_gravado_21,
            &iva_21,
            &neto_gravado_105,
            &iva_105,
            &neto_gravado_27,
            &iva_27,
            &neto_exento,
            &neto_no_gravado,
            &otros_impuestos,
        );
        if computed_total.amount != importe_total.amount {
            return Err(InvoiceError::ImporteTotalMismatch {
                computed: computed_total.amount,
                provided: importe_total.amount,
            });
        }

        // ── Validate iva_contenido (I6) ──
        let computed_iva_contenido =
            (iva_21.amount + iva_105.amount + iva_27.amount).round_dp(2);
        if computed_iva_contenido != iva_contenido.amount {
            return Err(InvoiceError::IvaContenidoMismatch {
                computed: computed_iva_contenido,
                provided: iva_contenido.amount,
            });
        }

        Ok(Self {
            id,
            consorcio_id,
            tipo_comprobante,
            punto_venta,
            numero_comprobante,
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
            receptor_condicion_iva,
            items,
            neto_gravado_21,
            iva_21,
            neto_gravado_105,
            iva_105,
            neto_gravado_27,
            iva_27,
            neto_exento,
            neto_no_gravado,
            otros_impuestos,
            importe_total,
            iva_contenido,
            qr_code,
            adicionales_rg,
            leyenda,
            status,
            hash,
            version,
            created_at,
            created_by,
            tombstone,
        })
    }

    /// Computes the SHA-256 hash of the invoice for audit trail (P3).
    fn compute_hash(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.id.as_bytes());
        hasher.update(self.consorcio_id.as_bytes());
        hasher.update(self.tipo_comprobante.as_code().as_bytes());
        hasher.update(self.punto_venta.as_u16().to_le_bytes());
        hasher.update(self.numero_comprobante.to_le_bytes());
        hasher.update(self.cae.as_str().as_bytes());
        hasher.update(self.cae_vencimiento.format("%Y-%m-%d").to_string().as_bytes());
        hasher.update(self.fecha_emision.format("%Y-%m-%d").to_string().as_bytes());
        if let Some(ref fv) = self.fecha_vencimiento {
            hasher.update(fv.format("%Y-%m-%d").to_string().as_bytes());
        }
        // Emisor
        hasher.update(self.emisor_cuit.as_str().as_bytes());
        hasher.update(self.emisor_razon_social.as_bytes());
        hasher.update(self.emisor_domicilio.as_bytes());
        hasher.update(self.emisor_condicion_iva.to_string().as_bytes());
        if let Some(ref iibb) = self.emisor_iibb {
            hasher.update(iibb.as_bytes());
        }
        hasher.update(self.emisor_inicio_actividades.format("%Y-%m-%d").to_string().as_bytes());
        // Receptor
        if let Some(ref cuit) = self.receptor_cuit {
            hasher.update(cuit.as_str().as_bytes());
        }
        if let Some(ref razon) = self.receptor_razon_social {
            hasher.update(razon.as_bytes());
        }
        if let Some(ref dom) = self.receptor_domicilio {
            hasher.update(dom.as_bytes());
        }
        hasher.update(self.receptor_condicion_iva.to_string().as_bytes());
        // Items
        hasher.update(self.items.len().to_le_bytes());
        for item in &self.items {
            hasher.update(item.cantidad.to_string().as_bytes());
            hasher.update(item.precio_unitario.amount.to_string().as_bytes());
            hasher.update(item.subtotal.amount.to_string().as_bytes());
            hasher.update(item.importe_iva.amount.to_string().as_bytes());
            hasher.update(item.descripcion.as_bytes());
            hasher.update(item.alicuota_iva.to_string().as_bytes());
        }
        // IVA breakdown
        hasher.update(self.neto_gravado_21.amount.to_string().as_bytes());
        hasher.update(self.iva_21.amount.to_string().as_bytes());
        hasher.update(self.neto_gravado_105.amount.to_string().as_bytes());
        hasher.update(self.iva_105.amount.to_string().as_bytes());
        hasher.update(self.neto_gravado_27.amount.to_string().as_bytes());
        hasher.update(self.iva_27.amount.to_string().as_bytes());
        hasher.update(self.neto_exento.amount.to_string().as_bytes());
        hasher.update(self.neto_no_gravado.amount.to_string().as_bytes());
        // Other taxes
        hasher.update(self.otros_impuestos.len().to_le_bytes());
        for tax in &self.otros_impuestos {
            hasher.update(tax.concepto.as_bytes());
            hasher.update(tax.importe.amount.to_string().as_bytes());
        }
        // Totals
        hasher.update(self.importe_total.amount.to_string().as_bytes());
        hasher.update(self.iva_contenido.amount.to_string().as_bytes());
        // ARCA extra
        if let Some(ref l) = self.leyenda {
            hasher.update(l.as_bytes());
        }
        // Status (for audit: active vs anulada changes hash)
        hasher.update(self.status.to_string().as_bytes());
        hasher.update(self.version.to_le_bytes());
        let result = hasher.finalize();
        hex::encode(result)
    }

    /// Computes importe_total from individual components (I5 validation helper).
    fn compute_importe_total_from_parts(
        neto_21: &Money,
        iva_21: &Money,
        neto_105: &Money,
        iva_105: &Money,
        neto_27: &Money,
        iva_27: &Money,
        neto_exento: &Money,
        neto_no_gravado: &Money,
        otros_impuestos: &[TaxLine],
    ) -> Money {
        let total = neto_21.amount
            + iva_21.amount
            + neto_105.amount
            + iva_105.amount
            + neto_27.amount
            + iva_27.amount
            + neto_exento.amount
            + neto_no_gravado.amount
            + otros_impuestos
                .iter()
                .map(|t| t.importe.amount)
                .sum::<Decimal>();
        Money::ars(total.round_dp(2))
    }

    /// Transition to ANULADA status (I12: Anulación via status change, not deletion).
    /// Returns a new Invoice instance with updated status/version/hash.
    pub fn anular(mut self) -> Result<Self, InvoiceError> {
        if self.status == InvoiceStatus::Anulada {
            return Err(InvoiceError::InvoiceAlreadyAnulada);
        }
        if self.tombstone {
            return Err(InvoiceError::CannotModifyAnuladaInvoice);
        }
        self.status = InvoiceStatus::Anulada;
        self.version += 1;
        self.hash = self.compute_hash();
        Ok(self)
    }

    /// Mark as tombstoned (soft delete). Only allowed for ANULADA invoices.
    pub fn tombstone(mut self) -> Result<Self, InvoiceError> {
        if self.status == InvoiceStatus::Activa {
            return Err(InvoiceError::CannotTombstoneActiveInvoice);
        }
        self.tombstone = true;
        self.version += 1;
        self.hash = self.compute_hash();
        Ok(self)
    }
}

// ─── NotaCredito ────────────────────────────────────────────────────────────

/// Nota de Crédito: extends Invoice with associated comprobante reference.
/// Invariants: I7 (reference must exist and be active), I8 (same punto_venta),
/// I9 (cannot exceed remaining amount).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct NotaCredito {
    /// The underlying invoice data (tipo_comprobante should be NC type)
    pub invoice: Invoice,

    // Associated comprobante
    pub comprobante_asociado_tipo: InvoiceType,
    pub comprobante_asociado_punto_venta: PuntoVenta,
    pub comprobante_asociado_numero: u32,
    pub motivo: AdjustmentReason,
}

impl NotaCredito {
    /// Creates a new NotaCredito. The `invoice` must already be constructed.
    /// Validates that motivo is valid for NC and that importe_total > 0.
    pub fn new(
        invoice: Invoice,
        comprobante_asociado_tipo: InvoiceType,
        comprobante_asociado_punto_venta: PuntoVenta,
        comprobante_asociado_numero: u32,
        motivo: AdjustmentReason,
    ) -> Result<Self, InvoiceError> {
        // Validate motivo is valid for NC
        if !motivo.is_valid_for_nc() {
            return Err(InvoiceError::InvalidAdjustmentReasonForNc);
        }
        // Validate importe_total > 0
        if invoice.importe_total.amount <= Decimal::ZERO {
            return Err(InvoiceError::ImporteTotalMustBePositive);
        }
        Ok(Self {
            invoice,
            comprobante_asociado_tipo,
            comprobante_asociado_punto_venta,
            comprobante_asociado_numero,
            motivo,
        })
    }

    /// Transition to ANULADA status
    pub fn anular(mut self) -> Result<Self, InvoiceError> {
        self.invoice = self.invoice.anular()?;
        Ok(self)
    }
}

// ─── NotaDebito ─────────────────────────────────────────────────────────────

/// Nota de Débito: extends Invoice with associated comprobante reference.
/// Invariants: I7 (reference must exist and be active), I8 (same punto_venta).
/// Unlike NC, ND is NOT constrained by original invoice amount.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct NotaDebito {
    /// The underlying invoice data
    pub invoice: Invoice,

    // Associated comprobante
    pub comprobante_asociado_tipo: InvoiceType,
    pub comprobante_asociado_punto_venta: PuntoVenta,
    pub comprobante_asociado_numero: u32,
    pub motivo: AdjustmentReason,
}

impl NotaDebito {
    /// Creates a new NotaDebito. Validates motivo is valid for ND and importe_total > 0.
    pub fn new(
        invoice: Invoice,
        comprobante_asociado_tipo: InvoiceType,
        comprobante_asociado_punto_venta: PuntoVenta,
        comprobante_asociado_numero: u32,
        motivo: AdjustmentReason,
    ) -> Result<Self, InvoiceError> {
        // Validate motivo is valid for ND
        if !motivo.is_valid_for_nd() {
            return Err(InvoiceError::InvalidAdjustmentReasonForNd);
        }
        // Validate importe_total > 0
        if invoice.importe_total.amount <= Decimal::ZERO {
            return Err(InvoiceError::ImporteTotalMustBePositive);
        }
        Ok(Self {
            invoice,
            comprobante_asociado_tipo,
            comprobante_asociado_punto_venta,
            comprobante_asociado_numero,
            motivo,
        })
    }

    /// Transition to ANULADA status
    pub fn anular(mut self) -> Result<Self, InvoiceError> {
        self.invoice = self.invoice.anular()?;
        Ok(self)
    }
}

// ─── Recibo ─────────────────────────────────────────────────────────────────

/// Recibo (payment receipt): documents payment against an invoice or liquidación.
/// I10: must reference an existing invoice or liquidación.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Recibo {
    pub id: Uuid,
    pub consorcio_id: Uuid,
    pub tipo_comprobante: ReceiptType,
    pub punto_venta: PuntoVenta,
    pub numero_comprobante: u32,
    pub fecha_emision: NaiveDate,
    pub fecha_pago: NaiveDate,
    pub importe_pagado: Money,
    pub medio_pago: String,
    pub factura_asociada_id: Option<Uuid>,
    pub liquidacion_ref: Option<Uuid>,
    pub status: ReciboStatus,
    pub hash: String,
    pub version: u32,
    pub created_at: Timestamp,
    pub tombstone: bool,
}

impl Recibo {
    /// Creates a new Recibo. Validates:
    /// - I10: must reference at least one of invoice or liquidación
    /// - importe_pagado > 0
    /// - medio_pago non-empty
    pub fn new(
        consorcio_id: Uuid,
        tipo_comprobante: ReceiptType,
        punto_venta: PuntoVenta,
        numero_comprobante: u32,
        fecha_emision: NaiveDate,
        fecha_pago: NaiveDate,
        importe_pagado: Money,
        medio_pago: String,
        factura_asociada_id: Option<Uuid>,
        liquidacion_ref: Option<Uuid>,
    ) -> Result<Self, InvoiceError> {
        // I10: must reference invoice or liquidación
        if factura_asociada_id.is_none() && liquidacion_ref.is_none() {
            return Err(InvoiceError::ReciboRequiresReference);
        }
        // importe_pagado > 0
        if importe_pagado.amount <= Decimal::ZERO {
            return Err(InvoiceError::ImportePagadoMustBePositive);
        }
        // medio_pago non-empty
        if medio_pago.trim().is_empty() {
            return Err(InvoiceError::MedioPagoRequired);
        }

        let id = Uuid::now_v7();

        let mut recibo = Self {
            id,
            consorcio_id,
            tipo_comprobante,
            punto_venta,
            numero_comprobante,
            fecha_emision,
            fecha_pago,
            importe_pagado,
            medio_pago,
            factura_asociada_id,
            liquidacion_ref,
            status: ReciboStatus::Activo,
            hash: String::new(),
            version: 1,
            created_at: chrono::Utc::now(),
            tombstone: false,
        };
        recibo.hash = recibo.compute_hash();
        Ok(recibo)
    }

    /// Reconstruct from database
    pub fn reconstruct(
        id: Uuid,
        consorcio_id: Uuid,
        tipo_comprobante: ReceiptType,
        punto_venta: PuntoVenta,
        numero_comprobante: u32,
        fecha_emision: NaiveDate,
        fecha_pago: NaiveDate,
        importe_pagado: Money,
        medio_pago: String,
        factura_asociada_id: Option<Uuid>,
        liquidacion_ref: Option<Uuid>,
        status: ReciboStatus,
        hash: String,
        version: u32,
        created_at: Timestamp,
        tombstone: bool,
    ) -> Self {
        Self {
            id,
            consorcio_id,
            tipo_comprobante,
            punto_venta,
            numero_comprobante,
            fecha_emision,
            fecha_pago,
            importe_pagado,
            medio_pago,
            factura_asociada_id,
            liquidacion_ref,
            status,
            hash,
            version,
            created_at,
            tombstone,
        }
    }

    fn compute_hash(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.id.as_bytes());
        hasher.update(self.tipo_comprobante.as_code().as_bytes());
        hasher.update(self.punto_venta.as_u16().to_le_bytes());
        hasher.update(self.numero_comprobante.to_le_bytes());
        hasher.update(
            self.fecha_emision
                .format("%Y-%m-%d")
                .to_string()
                .as_bytes(),
        );
        hasher.update(self.importe_pagado.amount.to_string().as_bytes());
        hasher.update(self.version.to_le_bytes());
        hex::encode(hasher.finalize())
    }

    /// Transition to ANULADO status
    pub fn anular(mut self) -> Result<Self, InvoiceError> {
        if self.status == ReciboStatus::Anulado {
            return Err(InvoiceError::ReciboAlreadyAnulado);
        }
        self.status = ReciboStatus::Anulado;
        self.version += 1;
        self.hash = self.compute_hash();
        Ok(self)
    }
}

// ─── Domain Events ──────────────────────────────────────────────────────────

/// Events emitted by the invoices module for inter-module communication.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub enum InvoiceEvent {
    InvoiceCreated {
        invoice_id: Uuid,
        tipo: InvoiceType,
        cae: CAE,
        importe_total: Money,
    },
    InvoiceAnulado {
        invoice_id: Uuid,
    },
    NotaCreditoIssued {
        nc_id: Uuid,
        original_invoice_id: Uuid,
        importe: Money,
    },
    NotaDebitoIssued {
        nd_id: Uuid,
        original_invoice_id: Uuid,
        importe: Money,
    },
    ReciboCreated {
        recibo_id: Uuid,
        invoice_id: Option<Uuid>,
        importe_pagado: Money,
    },
}

// ─── Error Type ─────────────────────────────────────────────────────────────

/// Comprehensive error enum for all invoice module operations.
#[derive(Debug, thiserror::Error)]
pub enum InvoiceError {
    #[error("CUIT inválido: {0}")]
    InvalidCuit(#[from] crate::shared::types::CUITError),

    #[error("CAE inválido: {0}")]
    InvalidCaeFormat(String),

    #[error("CAE es requerido para factura electrónica (RG 4291 Art. 12)")]
    CaeRequired,

    #[error("CAE duplicado: ya existe un comprobante con CAE '{cae}' (invoice_id: {existing_invoice_id})")]
    CaeDuplicate {
        cae: String,
        existing_invoice_id: Uuid,
    },

    #[error("CAE vencido: vencimiento {cae_vencimiento} es anterior a emisión {fecha_emision}")]
    CaeAlreadyExpired {
        cae_vencimiento: NaiveDate,
        fecha_emision: NaiveDate,
    },

    #[error("Factura A requiere CUIT del receptor (RG 4290 Art. 3)")]
    FacturaARequiresReceptorCuit,

    #[error("Factura A requiere receptor con condición IVA 'RI' (RG 4290 Art. 3)")]
    FacturaARequiresReceptorRi,

    #[error("{invoice_type} requiere CUIT del receptor para importes >= $5,000 (importe_total: {importe_total}) — RG 1415 AX II")]
    FacturaBCRequiresReceptorCuit {
        invoice_type: String,
        importe_total: Decimal,
    },

    #[error("Factura B mayorista requiere CUIT del receptor (RG 1415 AX II)")]
    FacturaBMayoristaRequiresReceptorCuit,

    #[error("Factura A para locación inmuebles requiere adicionales RG 4004: falta campo {code}")]
    MissingAdicionalesRgField { code: String },

    #[error("Punto de venta inválido: {0} (debe estar entre 1 y 99999)")]
    InvalidPuntoVenta(u16),

    #[error("Número de comprobante inválido: {0} (máximo 8 dígitos)")]
    InvalidNumeroComprobante(u32),

    #[error("Importe total no coincide: calculado {computed}, suministrado {provided}")]
    ImporteTotalMismatch { computed: Decimal, provided: Decimal },

    #[error("IVA Contenido (RG 5614/2024) no coincide: calculado {computed}, suministrado {provided}")]
    IvaContenidoMismatch { computed: Decimal, provided: Decimal },

    #[error("Línea de factura inválida: {0}")]
    InvalidInvoiceLine(String),

    #[error("Subtotal de línea no coincide: esperado {expected}, recibido {got}")]
    InvoiceLineSubtotalMismatch { expected: Decimal, got: Decimal },

    #[error("IVA de línea no coincide: esperado {expected}, recibido {got}")]
    InvoiceLineIvaMismatch { expected: Decimal, got: Decimal },

    #[error("Línea de impuesto inválida: {0}")]
    InvalidTaxLine(String),

    #[error("Factura no encontrada: {0}")]
    InvoiceNotFound(Uuid),

    #[error("Factura ya está ANULADA")]
    InvoiceAlreadyAnulada,

    #[error("No se puede modificar una factura ANULADA")]
    CannotModifyAnuladaInvoice,

    #[error("No se puede anular una factura ACTIVA (debe marcarse como tombstone)")]
    CannotTombstoneActiveInvoice,

    #[error("Factura referenciada no encontrada (RG 4291 Art. 8)")]
    ReferencedInvoiceNotFound,

    #[error("Factura referenciada está ANULADA (RG 4291 Art. 8)")]
    ReferencedInvoiceAnulada,

    #[error("El punto de venta debe coincidir con el de la factura referenciada (RG 4291 Art. 8)")]
    PuntoVentaMustMatchReferencedInvoice,

    #[error("Nota de Crédito excede el monto restante: restante {remaining_amount}, intentado {attempted}")]
    NotaCreditoExceedsRemainingAmount {
        remaining_amount: Decimal,
        attempted: Decimal,
    },

    #[error("Motivo de ajuste inválido para Nota de Crédito")]
    InvalidAdjustmentReasonForNc,

    #[error("Motivo de ajuste inválido para Nota de Débito")]
    InvalidAdjustmentReasonForNd,

    #[error("El importe total debe ser positivo")]
    ImporteTotalMustBePositive,

    #[error("El Recibo debe referenciar una factura o liquidación existente")]
    ReciboRequiresReference,

    #[error("Factura referenciada no encontrada para Recibo")]
    ReferencedInvoiceNotFoundForRecibo,

    #[error("Liquidación referenciada no encontrada para Recibo")]
    ReferencedLiquidacionNotFound,

    #[error("El importe pagado debe ser positivo")]
    ImportePagadoMustBePositive,

    #[error("Medio de pago es requerido")]
    MedioPagoRequired,

    #[error("Tipo de Recibo inválido")]
    InvalidReciboType,

    #[error("Recibo ya está ANULADO")]
    ReciboAlreadyAnulado,

    #[error("No se puede modificar un Recibo ANULADO")]
    CannotModifyAnuladoRecibo,

    #[error("La fecha de pago no puede ser futura")]
    FechaPagoCannotBeFuture,

    #[error("Error de base de datos: {0}")]
    Database(String),

    #[error("Número de comprobante no secuencial: esperado {expected}, recibido {got}")]
    NonSequentialNumeroComprobante { expected: u32, got: u32 },
}

impl From<InvoiceError> for crate::shared::error::AppError {
    fn from(e: InvoiceError) -> Self {
        match &e {
            InvoiceError::InvoiceNotFound(_)
            | InvoiceError::ReferencedInvoiceNotFound
            | InvoiceError::ReferencedInvoiceNotFoundForRecibo
            | InvoiceError::ReferencedLiquidacionNotFound => {
                crate::shared::error::AppError::NotFound(e.to_string())
            }
            InvoiceError::CaeDuplicate { .. }
            | InvoiceError::InvoiceAlreadyAnulada
            | InvoiceError::ReciboAlreadyAnulado => {
                crate::shared::error::AppError::Conflict(e.to_string())
            }
            InvoiceError::InvalidCuit(_)
            | InvoiceError::InvalidCaeFormat(_)
            | InvoiceError::CaeRequired
            | InvoiceError::CaeAlreadyExpired { .. }
            | InvoiceError::FacturaARequiresReceptorCuit
            | InvoiceError::FacturaARequiresReceptorRi
            | InvoiceError::FacturaBCRequiresReceptorCuit { .. }
            | InvoiceError::FacturaBMayoristaRequiresReceptorCuit
            | InvoiceError::MissingAdicionalesRgField { .. }
            | InvoiceError::InvalidPuntoVenta(_)
            | InvoiceError::InvalidNumeroComprobante(_)
            | InvoiceError::ImporteTotalMismatch { .. }
            | InvoiceError::IvaContenidoMismatch { .. }
            | InvoiceError::InvalidInvoiceLine(_)
            | InvoiceError::InvoiceLineSubtotalMismatch { .. }
            | InvoiceError::InvoiceLineIvaMismatch { .. }
            | InvoiceError::InvalidTaxLine(_)
            | InvoiceError::CannotModifyAnuladaInvoice
            | InvoiceError::CannotTombstoneActiveInvoice
            | InvoiceError::ReferencedInvoiceAnulada
            | InvoiceError::PuntoVentaMustMatchReferencedInvoice
            | InvoiceError::NotaCreditoExceedsRemainingAmount { .. }
            | InvoiceError::InvalidAdjustmentReasonForNc
            | InvoiceError::InvalidAdjustmentReasonForNd
            | InvoiceError::ImporteTotalMustBePositive
            | InvoiceError::ReciboRequiresReference
            | InvoiceError::ImportePagadoMustBePositive
            | InvoiceError::MedioPagoRequired
            | InvoiceError::InvalidReciboType
            | InvoiceError::CannotModifyAnuladoRecibo
            | InvoiceError::FechaPagoCannotBeFuture
            | InvoiceError::NonSequentialNumeroComprobante { .. } => {
                crate::shared::error::AppError::BusinessRule(e.to_string())
            }
            InvoiceError::Database(_) => {
                crate::shared::error::AppError::Internal(e.to_string())
            }
        }
    }
}

// ─── List Query ──────────────────────────────────────────────────────────────

/// Query parameters for listing invoices.
#[derive(Debug, Clone, Default)]
pub struct ListInvoicesQuery {
    pub consorcio_id: Option<Uuid>,
    pub tipo: Option<InvoiceType>,
    pub status: Option<InvoiceStatus>,
}

// ─── Repository Traits ──────────────────────────────────────────────────────

/// Repository for Invoice, NotaCredito, and NotaDebito persistence.
#[async_trait]
pub trait InvoiceRepository: Send + Sync {
    /// Find an invoice by ID
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Invoice>, InvoiceError>;

    /// Find an invoice by CAE (for uniqueness check)
    async fn find_by_cae(&self, cae: &CAE) -> Result<Option<Invoice>, InvoiceError>;

    /// Find an invoice by tipo + punto_venta + numero
    async fn find_by_tipo_pv_numero(
        &self,
        tipo: InvoiceType,
        punto_venta: PuntoVenta,
        numero: u32,
    ) -> Result<Option<Invoice>, InvoiceError>;

    /// Find a NotaCredito by ID
    async fn find_nota_credito_by_id(
        &self,
        id: Uuid,
    ) -> Result<Option<NotaCredito>, InvoiceError>;

    /// Find a NotaDebito by ID
    async fn find_nota_debito_by_id(
        &self,
        id: Uuid,
    ) -> Result<Option<NotaDebito>, InvoiceError>;

    /// Get the next sequential numero_comprobante for a given tipo and punto_venta
    async fn next_numero_comprobante(
        &self,
        tipo: InvoiceType,
        punto_venta: PuntoVenta,
    ) -> Result<u32, InvoiceError>;

    /// Calculate the remaining amount of an invoice (original - sum of active NCs)
    async fn calculate_remaining_amount(
        &self,
        invoice_id: Uuid,
    ) -> Result<Money, InvoiceError>;

    /// Insert a new invoice (returns the persisted invoice with DB-generated values)
    async fn insert(&self, invoice: &Invoice) -> Result<Invoice, InvoiceError>;

    /// Insert a NotaCredito
    async fn insert_nota_credito(
        &self,
        nc: &NotaCredito,
    ) -> Result<NotaCredito, InvoiceError>;

    /// Insert a NotaDebito
    async fn insert_nota_debito(
        &self,
        nd: &NotaDebito,
    ) -> Result<NotaDebito, InvoiceError>;

    /// Update an existing invoice (append new version)
    async fn update(&self, invoice: &Invoice) -> Result<Invoice, InvoiceError>;

    /// Update a NotaCredito
    async fn update_nota_credito(
        &self,
        nc: &NotaCredito,
    ) -> Result<NotaCredito, InvoiceError>;

    /// Update a NotaDebito
    async fn update_nota_debito(
        &self,
        nd: &NotaDebito,
    ) -> Result<NotaDebito, InvoiceError>;

    /// List invoices with optional filters. Returns latest version of each.
    async fn list(&self, query: &ListInvoicesQuery) -> Result<Vec<Invoice>, InvoiceError>;
}

/// Repository for Recibo persistence.
#[async_trait]
pub trait ReciboRepository: Send + Sync {
    /// Find a Recibo by ID
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Recibo>, InvoiceError>;

    /// Insert a new Recibo
    async fn insert(&self, recibo: &Recibo) -> Result<Recibo, InvoiceError>;

    /// Update an existing Recibo (append new version)
    async fn update(&self, recibo: &Recibo) -> Result<Recibo, InvoiceError>;

    /// Get next sequential numero_comprobante for a given tipo and punto_venta
    async fn next_numero_comprobante(
        &self,
        tipo: ReceiptType,
        punto_venta: PuntoVenta,
    ) -> Result<u32, InvoiceError>;
}

// ─── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;
    use std::collections::HashMap;

    fn make_line(invoice_id: Uuid, desc: &str, qty: Decimal, price: Decimal, rate: IvaRate) -> InvoiceLine {
        InvoiceLine::new(
            invoice_id,
            1,
            desc.into(),
            qty,
            "unidades".into(),
            Money::ars(price),
            rate,
        )
        .unwrap()
    }

    // ─── CAE tests ────────────────────────────────────────────────

    #[test]
    fn cae_valid_alphanumeric() {
        assert!(CAE::new("75321098765432109".into()).is_ok());
        assert!(CAE::new("75321098765432CAE".into()).is_ok());
        assert!(CAE::new("ABCDEFGHIJKLMNOP".into()).is_ok());
    }

    #[test]
    fn cae_invalid_too_short() {
        let err = CAE::new("12345".into()).unwrap_err();
        assert!(matches!(err, InvoiceError::InvalidCaeFormat(_)));
    }

    #[test]
    fn cae_invalid_empty() {
        let err = CAE::new("".into()).unwrap_err();
        assert!(matches!(err, InvoiceError::InvalidCaeFormat(_)));
    }

    #[test]
    fn cae_invalid_with_spaces() {
        let err = CAE::new("A B C D E".into()).unwrap_err();
        assert!(matches!(err, InvoiceError::InvalidCaeFormat(_)));
    }

    #[test]
    fn cae_invalid_with_special_chars() {
        let err = CAE::new("CAE-1234".into()).unwrap_err();
        assert!(matches!(err, InvoiceError::InvalidCaeFormat(_)));
    }

    // ─── InvoiceLine tests ────────────────────────────────────────

    #[test]
    fn invoice_line_subtotal_computation() {
        let line = make_line(Uuid::now_v7(), "Servicio", dec!(5), dec!(150.00), IvaRate::Veintiuno);
        assert_eq!(line.subtotal.amount, dec!(750.00));
        assert_eq!(line.importe_iva.amount, dec!(157.50));
    }

    #[test]
    fn invoice_line_zero_quantity() {
        let line = make_line(Uuid::now_v7(), "Item zero", Decimal::ZERO, dec!(100.00), IvaRate::Veintiuno);
        assert_eq!(line.subtotal.amount, dec!(0.00));
        assert_eq!(line.importe_iva.amount, dec!(0.00));
    }

    #[test]
    fn invoice_line_negative_quantity_rejected() {
        let err = InvoiceLine::new(
            Uuid::now_v7(), 1, "Negativo".into(),
            dec!(-1), "unidades".into(),
            Money::ars(dec!(100.00)),
            IvaRate::Veintiuno,
        )
        .unwrap_err();
        assert!(matches!(err, InvoiceError::InvalidInvoiceLine(_)));
    }

    #[test]
    fn invoice_line_negative_price_rejected() {
        let err = InvoiceLine::new(
            Uuid::now_v7(), 1, "Negativo".into(),
            dec!(1), "unidades".into(),
            Money::ars(dec!(-100.00)),
            IvaRate::Veintiuno,
        )
        .unwrap_err();
        assert!(matches!(err, InvoiceError::InvalidInvoiceLine(_)));
    }

    #[test]
    fn invoice_line_iva_computation_by_rate() {
        let cases = vec![
            (IvaRate::Veintiuno, dec!(10000.00), dec!(2100.00)),
            (IvaRate::DiezComaCinco, dec!(10000.00), dec!(1050.00)),
            (IvaRate::Veintisiete, dec!(10000.00), dec!(2700.00)),
            (IvaRate::Cero, dec!(10000.00), dec!(0.00)),
            (IvaRate::Exento, dec!(10000.00), dec!(0.00)),
        ];
        for (rate, neto, expected_iva) in cases {
            let line = make_line(Uuid::now_v7(), "Test", dec!(1), neto, rate);
            assert_eq!(line.importe_iva.amount, expected_iva, "Failed for rate {:?}", rate);
        }
    }

    // ─── Factura A tests (I1) ─────────────────────────────────────

    #[test]
    fn factura_a_requires_receptor_cuit() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Servicio", dec!(1), dec!(50000.00), IvaRate::Veintiuno)];
        let result = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 1,
            CAE::new("75321098765432109".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(), "Domicilio".into(),
            IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            None, // no receptor_cuit
            Some("Receptor SA".into()), Some("Domicilio".into()),
            IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,);
        assert!(result.is_err());
    }

    #[test]
    fn factura_a_requires_receptor_ri() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Servicio", dec!(1), dec!(50000.00), IvaRate::Veintiuno)];
        let err = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 1,
            CAE::new("75321098765432109".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(), "Domicilio".into(),
            IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("20112223348".into()).unwrap()),
            Some("Receptor".into()), Some("Domicilio".into()),
            IvaCondition::Monotributista, // NOT RI
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap_err();
        assert!(matches!(err, InvoiceError::FacturaARequiresReceptorRi));
    }

    #[test]
    fn factura_a_invalid_cuit_checksum() {
        let err = CUIT::new("30522345679".into());
        assert!(err.is_err());
    }

    #[test]
    fn factura_a_discriminates_iva_correctly() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Cuota expensas", dec!(1), dec!(50000.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 1,
            CAE::new("75321098765432109".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(), "Domicilio".into(),
            IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("Receptor SA".into()), Some("Domicilio".into()),
            IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert_eq!(invoice.tipo_comprobante, InvoiceType::FacturaA);
        assert_eq!(invoice.neto_gravado_21.amount, dec!(50000.00));
        assert_eq!(invoice.iva_21.amount, dec!(10500.00));
        assert_eq!(invoice.importe_total.amount, dec!(60500.00));
    }

    // ─── Factura B tests (I2) ─────────────────────────────────────

    #[test]
    fn factura_b_with_cf_no_cuit_under_5000() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Servicio menor", dec!(1), dec!(4000.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaB,
            PuntoVenta::new(4).unwrap(), 2,
            CAE::new("75321098765432113".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(), "Domicilio".into(),
            IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            None, None, None, // no receptor_cuit
            IvaCondition::ConsumidorFinal,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert_eq!(invoice.tipo_comprobante, InvoiceType::FacturaB);
        assert!(invoice.receptor_cuit.is_none());
    }

    #[test]
    fn factura_b_requires_cuit_at_5000_threshold() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Servicio", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];
        let err = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaB,
            PuntoVenta::new(4).unwrap(), 3,
            CAE::new("75321098765432112".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(), "Domicilio".into(),
            IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            None, None, None,
            IvaCondition::ConsumidorFinal,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap_err();
        assert!(matches!(err, InvoiceError::FacturaBCRequiresReceptorCuit { .. }));
    }

    #[test]
    fn factura_b_multi_item_total_exceeds_5000_requires_cuit() {
        let invoice_id = Uuid::now_v7();
        let items = vec![
            make_line(invoice_id, "Item 1", dec!(5), dec!(800.00), IvaRate::Veintiuno),
            make_line(invoice_id, "Item 2", dec!(2), dec!(600.00), IvaRate::Veintiuno),
        ];
        // Total = 5*800 + 2*600 = 4000 + 1200 = 5200. IVA 21% on both => 5200*1.21 = 6292
        let err = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaB,
            PuntoVenta::new(4).unwrap(), 4,
            CAE::new("75321098765432114".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(), "Domicilio".into(),
            IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            None, None, None,
            IvaCondition::ConsumidorFinal,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap_err();
        assert!(matches!(err, InvoiceError::FacturaBCRequiresReceptorCuit { .. }));
    }

    #[test]
    fn factura_b_with_cuit_above_5000_accepted() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Servicio", dec!(1), dec!(100000.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaB,
            PuntoVenta::new(4).unwrap(), 5,
            CAE::new("75321098765432115".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(), "Domicilio".into(),
            IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("20112223348".into()).unwrap()),
            Some("Receptor".into()), Some("Domicilio".into()),
            IvaCondition::Monotributista,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert!(invoice.receptor_cuit.is_some());
    }

    #[test]
    fn factura_b_no_iva_discrimination() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Servicio A", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaB,
            PuntoVenta::new(4).unwrap(), 6,
            CAE::new("75321098765432120".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(), "Domicilio".into(),
            IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("20112223348".into()).unwrap()),
            Some("Receptor".into()), Some("Domicilio".into()),
            IvaCondition::Monotributista,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        // Factura B: neto_gravado_21 and iva_21 should be zeroed
        assert_eq!(invoice.neto_gravado_21.amount, dec!(0.00));
        assert_eq!(invoice.iva_21.amount, dec!(0.00));
        // importe_total should include IVA
        assert_eq!(invoice.importe_total.amount, dec!(1210.00));
        // iva_contenido still computed (RG 5614)
        assert_eq!(invoice.iva_contenido.amount, dec!(210.00));
    }

    // ─── Factura C tests ──────────────────────────────────────────

    #[test]
    fn factura_c_for_consumidor_final() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Cuota expensas", dec!(1), dec!(4500.00), IvaRate::Exento)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaC,
            PuntoVenta::new(4).unwrap(), 7,
            CAE::new("75321098765432116".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(), "Domicilio".into(),
            IvaCondition::Exento,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            None, None, None,
            IvaCondition::ConsumidorFinal,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert_eq!(invoice.tipo_comprobante, InvoiceType::FacturaC);
        assert_eq!(invoice.importe_total.amount, dec!(4500.00));
    }

    #[test]
    fn factura_c_requires_cuit_at_5000() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Servicio", dec!(1), dec!(5000.00), IvaRate::Exento)];
        let err = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaC,
            PuntoVenta::new(4).unwrap(), 8,
            CAE::new("75321098765432118".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(), "Domicilio".into(),
            IvaCondition::Exento,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            None, None, None,
            IvaCondition::ConsumidorFinal,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap_err();
        assert!(matches!(err, InvoiceError::FacturaBCRequiresReceptorCuit { .. }));
    }

    #[test]
    fn factura_c_no_iva_discrimination() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Servicio X", dec!(1), dec!(4000.00), IvaRate::Exento)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaC,
            PuntoVenta::new(4).unwrap(), 9,
            CAE::new("75321098765432119".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(), "Domicilio".into(),
            IvaCondition::Exento,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            None, None, None,
            IvaCondition::ConsumidorFinal,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert_eq!(invoice.neto_gravado_21.amount, dec!(0.00));
        assert_eq!(invoice.iva_21.amount, dec!(0.00));
        assert_eq!(invoice.iva_contenido.amount, dec!(0.00));
        assert_eq!(invoice.importe_total.amount, dec!(4000.00));
    }

    // ─── I5: importe_total invariant ───────────────────────────────

    #[test]
    fn importe_total_computed_from_components() {
        let invoice_id = Uuid::now_v7();
        let items = vec![
            make_line(invoice_id, "Item 21%", dec!(2), dec!(1000.00), IvaRate::Veintiuno),
            make_line(invoice_id, "Item 10.5%", dec!(1), dec!(500.00), IvaRate::DiezComaCinco),
            make_line(invoice_id, "Item 27%", dec!(1), dec!(800.00), IvaRate::Veintisiete),
            make_line(invoice_id, "Item exento", dec!(3), dec!(200.00), IvaRate::Exento),
        ];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 10,
            CAE::new("75321098765432121".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "Consorcio".into(), "Domicilio".into(),
            IvaCondition::ResponsableInscripto,
            None,
            NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("Receptor SA".into()), Some("Domicilio".into()),
            IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert_eq!(invoice.neto_gravado_21.amount, dec!(2000.00));
        assert_eq!(invoice.iva_21.amount, dec!(420.00));
        assert_eq!(invoice.neto_gravado_105.amount, dec!(500.00));
        assert_eq!(invoice.iva_105.amount, dec!(52.50));
        assert_eq!(invoice.neto_gravado_27.amount, dec!(800.00));
        assert_eq!(invoice.iva_27.amount, dec!(216.00));
        assert_eq!(invoice.neto_exento.amount, dec!(600.00));
        // 2000 + 420 + 500 + 52.50 + 800 + 216 + 600 = 4588.50
        assert_eq!(invoice.importe_total.amount, dec!(4588.50));
    }

    #[test]
    fn importe_total_mismatch_rejected_in_reconstruct() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
        let err = Invoice::reconstruct(
            Uuid::now_v7(), Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 1,
            CAE::new("75321098765432109".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            Money::ars(dec!(1000.00)), Money::ars(dec!(210.00)),
            Money::ars(dec!(0)), Money::ars(dec!(0)),
            Money::ars(dec!(0)), Money::ars(dec!(0)),
            Money::ars(dec!(0)), Money::ars(dec!(0)),
            vec![],
            Money::ars(dec!(1000.00)), // WRONG: should be 1210
            Money::ars(dec!(210.00)),
            "QR".into(), HashMap::new(), None,
            InvoiceStatus::Activa, "hash".into(), 1,
            chrono::Utc::now(), Uuid::now_v7(), false,
        )
        .unwrap_err();
        assert!(matches!(err, InvoiceError::ImporteTotalMismatch { .. }));
    }

    // ─── I6: iva_contenido invariant (RG 5614/2024) ───────────────

    #[test]
    fn iva_contenido_computed_correctly_rg5614() {
        let invoice_id = Uuid::now_v7();
        let items = vec![
            make_line(invoice_id, "Item A", dec!(1), dec!(10000.00), IvaRate::Veintiuno),
            make_line(invoice_id, "Item B", dec!(1), dec!(5000.00), IvaRate::DiezComaCinco),
            make_line(invoice_id, "Item C", dec!(1), dec!(3000.00), IvaRate::Veintisiete),
        ];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 11,
            CAE::new("75321098765432122".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert_eq!(invoice.iva_21.amount, dec!(2100.00));
        assert_eq!(invoice.iva_105.amount, dec!(525.00));
        assert_eq!(invoice.iva_27.amount, dec!(810.00));
        assert_eq!(invoice.iva_contenido.amount, dec!(3435.00));
    }

    // ─── Factura A con Leyenda (051) ──────────────────────────────

    #[test]
    fn factura_a_ret_with_leyenda() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Servicio", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaARet,
            PuntoVenta::new(4).unwrap(), 12,
            CAE::new("75321098765432130".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            Some("OPERACIÓN SUJETA A RETENCIÓN".into()),
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert_eq!(invoice.tipo_comprobante, InvoiceType::FacturaARet);
        assert_eq!(invoice.leyenda.as_deref(), Some("OPERACIÓN SUJETA A RETENCIÓN"));
        // discriminates IVA
        assert_eq!(invoice.neto_gravado_21.amount, dec!(10000.00));
        assert_eq!(invoice.iva_21.amount, dec!(2100.00));
    }

    // ─── I12: Anulación via status change ─────────────────────────

    #[test]
    fn invoice_anulacion_changes_status_not_deletes() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 13,
            CAE::new("75321098765432131".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        let original_hash = invoice.hash.clone();
        let original_version = invoice.version;
        let anulado = invoice.anular().unwrap();
        assert_eq!(anulado.status, InvoiceStatus::Anulada);
        assert_eq!(anulado.version, original_version + 1);
        assert_ne!(anulado.hash, original_hash);
    }

    #[test]
    fn anulado_invoice_cannot_be_anulado_again() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 14,
            CAE::new("75321098765432132".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        let anulado = invoice.anular().unwrap();
        let err = anulado.anular().unwrap_err();
        assert!(matches!(err, InvoiceError::InvoiceAlreadyAnulada));
    }

    // ─── Tombstone ────────────────────────────────────────────────

    #[test]
    fn active_invoice_cannot_be_tombstoned() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 15,
            CAE::new("75321098765432133".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        let err = invoice.tombstone().unwrap_err();
        assert!(matches!(err, InvoiceError::CannotTombstoneActiveInvoice));
    }

    #[test]
    fn anulado_invoice_can_be_tombstoned() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 16,
            CAE::new("75321098765432134".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        let anulado = invoice.anular().unwrap();
        let tombstoned = anulado.tombstone().unwrap();
        assert!(tombstoned.tombstone);
        assert_eq!(tombstoned.status, InvoiceStatus::Anulada);
    }

    // ─── NotaCredito tests (I7, I9) ───────────────────────────────

    #[test]
    fn nota_credito_valid_motivo() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Devolución parcial", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let base_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 20,
            CAE::new("NC75321098765432".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        let nc = NotaCredito::new(
            base_invoice,
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(),
            1,
            AdjustmentReason::Return,
        )
        .unwrap();
        assert_eq!(nc.motivo, AdjustmentReason::Return);
    }

    #[test]
    fn nota_credito_rejects_invalid_motivo() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let base_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 21,
            CAE::new("NC75321098765433".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        for invalid in &[
            AdjustmentReason::AdditionalCharge,
            AdjustmentReason::PriceAdjustment,
            AdjustmentReason::Interest,
            AdjustmentReason::Other,
        ] {
            let err = NotaCredito::new(
                base_invoice.clone(),
                InvoiceType::FacturaA,
                PuntoVenta::new(4).unwrap(), 1,
                *invalid,
            )
            .unwrap_err();
            assert!(matches!(err, InvoiceError::InvalidAdjustmentReasonForNc));
        }
    }

    #[test]
    fn nota_credito_zero_amount_rejected() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Zero", dec!(0), dec!(100.00), IvaRate::Veintiuno)];
        // subtotal = 0, importe_total = 0
        let base_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 22,
            CAE::new("NCZERO12345678".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        let err = NotaCredito::new(
            base_invoice,
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 1,
            AdjustmentReason::Cancellation,
        )
        .unwrap_err();
        assert!(matches!(err, InvoiceError::ImporteTotalMustBePositive));
    }

    // ─── NotaDebito tests (I7) ────────────────────────────────────

    #[test]
    fn nota_debito_valid_motivo() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Cargo adicional", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];
        let base_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 23,
            CAE::new("ND75321098765433".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        let nd = NotaDebito::new(
            base_invoice,
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 1,
            AdjustmentReason::AdditionalCharge,
        )
        .unwrap();
        assert_eq!(nd.motivo, AdjustmentReason::AdditionalCharge);
    }

    #[test]
    fn nota_debito_rejects_nc_reasons() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let base_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 24,
            CAE::new("ND75321098765434".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        for invalid in &[
            AdjustmentReason::Return,
            AdjustmentReason::Discount,
            AdjustmentReason::Cancellation,
            AdjustmentReason::Error,
            AdjustmentReason::PostBillingDiscount,
        ] {
            let err = NotaDebito::new(
                base_invoice.clone(),
                InvoiceType::FacturaA,
                PuntoVenta::new(4).unwrap(), 1,
                *invalid,
            )
            .unwrap_err();
            assert!(matches!(err, InvoiceError::InvalidAdjustmentReasonForNd));
        }
    }

    #[test]
    fn nota_debito_interest_reason() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Interés punitorio", dec!(1), dec!(1275.00), IvaRate::Veintiuno)];
        let base_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 25,
            CAE::new("NDINTERES12345".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        let nd = NotaDebito::new(
            base_invoice,
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 1,
            AdjustmentReason::Interest,
        )
        .unwrap();
        assert_eq!(nd.motivo, AdjustmentReason::Interest);
    }

    // ─── Recibo tests (I10) ───────────────────────────────────────

    #[test]
    fn recibo_valid_creation() {
        let invoice_id = Uuid::now_v7();
        let recibo = Recibo::new(
            Uuid::now_v7(),
            ReceiptType::ReciboB,
            PuntoVenta::new(4).unwrap(), 1,
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            Money::ars(dec!(60500.00)),
            "TRANSFERENCIA".into(),
            Some(invoice_id),
            None,
        )
        .unwrap();
        assert_eq!(recibo.tipo_comprobante, ReceiptType::ReciboB);
        assert_eq!(recibo.status, ReciboStatus::Activo);
        assert!(!recibo.hash.is_empty());
    }

    #[test]
    fn recibo_requires_reference() {
        let err = Recibo::new(
            Uuid::now_v7(),
            ReceiptType::ReciboB,
            PuntoVenta::new(4).unwrap(), 1,
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            Money::ars(dec!(1000.00)),
            "EFECTIVO".into(),
            None, // no invoice
            None, // no liquidación
        )
        .unwrap_err();
        assert!(matches!(err, InvoiceError::ReciboRequiresReference));
    }

    #[test]
    fn recibo_with_liquidacion_ref() {
        let liquidacion_id = Uuid::now_v7();
        let recibo = Recibo::new(
            Uuid::now_v7(),
            ReceiptType::ReciboC,
            PuntoVenta::new(4).unwrap(), 2,
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            Money::ars(dec!(45000.00)),
            "EFECTIVO".into(),
            None,
            Some(liquidacion_id),
        )
        .unwrap();
        assert_eq!(recibo.tipo_comprobante, ReceiptType::ReciboC);
        assert_eq!(recibo.liquidacion_ref, Some(liquidacion_id));
    }

    #[test]
    fn recibo_importe_pagado_zero_rejected() {
        let err = Recibo::new(
            Uuid::now_v7(),
            ReceiptType::ReciboB,
            PuntoVenta::new(4).unwrap(), 1,
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            Money::ars(Decimal::ZERO),
            "EFECTIVO".into(),
            Some(Uuid::now_v7()),
            None,
        )
        .unwrap_err();
        assert!(matches!(err, InvoiceError::ImportePagadoMustBePositive));
    }

    #[test]
    fn recibo_importe_pagado_negative_rejected() {
        let err = Recibo::new(
            Uuid::now_v7(),
            ReceiptType::ReciboB,
            PuntoVenta::new(4).unwrap(), 1,
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            Money::ars(dec!(-1000.00)),
            "EFECTIVO".into(),
            Some(Uuid::now_v7()),
            None,
        )
        .unwrap_err();
        assert!(matches!(err, InvoiceError::ImportePagadoMustBePositive));
    }

    #[test]
    fn recibo_empty_medio_pago_rejected() {
        let err = Recibo::new(
            Uuid::now_v7(),
            ReceiptType::ReciboB,
            PuntoVenta::new(4).unwrap(), 1,
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            Money::ars(dec!(1000.00)),
            "".into(),
            Some(Uuid::now_v7()),
            None,
        )
        .unwrap_err();
        assert!(matches!(err, InvoiceError::MedioPagoRequired));
    }

    #[test]
    fn recibo_anulacion() {
        let recibo = Recibo::new(
            Uuid::now_v7(),
            ReceiptType::ReciboB,
            PuntoVenta::new(4).unwrap(), 1,
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            Money::ars(dec!(1000.00)),
            "DEPOSITO".into(),
            Some(Uuid::now_v7()),
            None,
        )
        .unwrap();
        let original_version = recibo.version;
        let anulado = recibo.anular().unwrap();
        assert_eq!(anulado.status, ReciboStatus::Anulado);
        assert_eq!(anulado.version, original_version + 1);
    }

    #[test]
    fn recibo_already_anulado_rejected() {
        let recibo = Recibo::new(
            Uuid::now_v7(),
            ReceiptType::ReciboB,
            PuntoVenta::new(4).unwrap(), 1,
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            Money::ars(dec!(1000.00)),
            "DEPOSITO".into(),
            Some(Uuid::now_v7()),
            None,
        )
        .unwrap();
        let anulado = recibo.anular().unwrap();
        let err = anulado.anular().unwrap_err();
        assert!(matches!(err, InvoiceError::ReciboAlreadyAnulado));
    }

    // ─── Audit trail (P3) ─────────────────────────────────────────

    #[test]
    fn invoice_creation_produces_hash() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 30,
            CAE::new("75321098765432140".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert!(!invoice.hash.is_empty());
        assert_eq!(invoice.version, 1);
    }

    #[test]
    fn invoice_anulacion_increments_version_and_rehashes() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 31,
            CAE::new("75321098765432141".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        let original_hash = invoice.hash.clone();
        let anulado = invoice.anular().unwrap();
        assert_eq!(anulado.version, 2);
        assert_ne!(anulado.hash, original_hash);
    }

    // ─── CAE expiry ───────────────────────────────────────────────

    #[test]
    fn cae_expiry_before_emission_rejected() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
        let err = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 32,
            CAE::new("ABC123DEF456".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 10).unwrap(), // vencimiento BEFORE emisión
            NaiveDate::from_ymd_opt(2025, 6, 20).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap_err();
        assert!(matches!(err, InvoiceError::CaeAlreadyExpired { .. }));
    }

    #[test]
    fn cae_expiry_same_day_as_emission_accepted() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 33,
            CAE::new("ABC123DEF456".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 20).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 20).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert_eq!(invoice.cae_vencimiento, NaiveDate::from_ymd_opt(2025, 6, 20).unwrap());
    }

    // ─── IvaRate ──────────────────────────────────────────────────

    #[test]
    fn iva_rate_valid_values() {
        assert_eq!(IvaRate::Veintiuno.as_percentage(), dec!(21));
        assert_eq!(IvaRate::DiezComaCinco.as_percentage(), dec!(10.5));
        assert_eq!(IvaRate::Veintisiete.as_percentage(), dec!(27));
        assert_eq!(IvaRate::Cero.as_percentage(), dec!(0));
        assert_eq!(IvaRate::Exento.as_percentage(), dec!(0));
    }

    #[test]
    fn iva_rate_discriminators() {
        assert!(InvoiceType::FacturaA.discriminates_iva());
        assert!(InvoiceType::FacturaARet.discriminates_iva());
        assert!(!InvoiceType::FacturaB.discriminates_iva());
        assert!(!InvoiceType::FacturaC.discriminates_iva());
    }

    // ─── InvoiceLine subtotal edge cases ──────────────────────────

    #[test]
    fn invoice_line_fractional_quantity() {
        let line = make_line(Uuid::now_v7(), "Fractional", dec!(1.5), dec!(100.00), IvaRate::Veintiuno);
        assert_eq!(line.subtotal.amount, dec!(150.00));
        assert_eq!(line.importe_iva.amount, dec!(31.50));
    }

    #[test]
    fn invoice_line_high_quantity() {
        let line = make_line(Uuid::now_v7(), "Many", dec!(100), dec!(1.00), IvaRate::Veintiuno);
        assert_eq!(line.subtotal.amount, dec!(100.00));
        assert_eq!(line.importe_iva.amount, dec!(21.00));
    }

    #[test]
    fn invoice_line_one_cent_price() {
        let line = make_line(Uuid::now_v7(), "Cheap", dec!(1), dec!(0.01), IvaRate::Veintiuno);
        assert_eq!(line.subtotal.amount, dec!(0.01));
        // 0.01 * 0.21 = 0.0021 → rounded to 0.00
        assert_eq!(line.importe_iva.amount, dec!(0.00));
    }

    // ─── TaxLine ──────────────────────────────────────────────────

    #[test]
    fn tax_line_valid() {
        let tax = TaxLine::new("IIBB CABA".into(), Money::ars(dec!(300.00))).unwrap();
        assert_eq!(tax.concepto, "IIBB CABA");
        assert_eq!(tax.importe.amount, dec!(300.00));
    }

    #[test]
    fn tax_line_empty_concepto_rejected() {
        let err = TaxLine::new("".into(), Money::ars(dec!(100.00))).unwrap_err();
        assert!(matches!(err, InvoiceError::InvalidTaxLine(_)));
    }

    #[test]
    fn tax_line_negative_rejected() {
        let err = TaxLine::new("IIBB".into(), Money::ars(dec!(-100.00))).unwrap_err();
        assert!(matches!(err, InvoiceError::InvalidTaxLine(_)));
    }

    // ─── Importe total with otros_impuestos ───────────────────────

    #[test]
    fn importe_total_includes_otros_impuestos() {
        let invoice_id = Uuid::now_v7();
        let items = vec![
            make_line(invoice_id, "Neto 21", dec!(1), dec!(10000.00), IvaRate::Veintiuno),
            make_line(invoice_id, "Neto 10.5", dec!(1), dec!(5000.00), IvaRate::DiezComaCinco),
            make_line(invoice_id, "Exento", dec!(1), dec!(1000.00), IvaRate::Exento),
        ];
        let otros_impuestos = vec![
            TaxLine::new("IIBB CABA".into(), Money::ars(dec!(300.00))).unwrap(),
        ];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 34,
            CAE::new("75321098765432150".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            otros_impuestos,
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        // neto_21=10000, iva_21=2100, neto_105=5000, iva_105=525, neto_exento=1000, IIBB=300
        // = 10000 + 2100 + 5000 + 525 + 1000 + 300 = 18925.00
        assert_eq!(invoice.importe_total.amount, dec!(18925.00));
    }

    // ─── Adicionales RG ───────────────────────────────────────────

    #[test]
    fn invoice_with_adicionales_rg() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let mut adicionales = HashMap::new();
        adicionales.insert("17".into(), "2025-06-01".into());
        adicionales.insert("18.1".into(), "UF 3, Piso 2, Depto A, Torre Norte".into());
        adicionales.insert("18.2".into(), "Av. Libertador 3500, CABA, CP 1425".into());
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 35,
            CAE::new("75321098765432160".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            adicionales,
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert_eq!(invoice.adicionales_rg.get("17").unwrap(), "2025-06-01");
        assert_eq!(invoice.adicionales_rg.get("18.1").unwrap(), "UF 3, Piso 2, Depto A, Torre Norte");
    }

    // ─── BDD boundary: $5000 CUIT threshold ───────────────────────

    #[test]
    fn factura_b_boundary_4999_99_accepted_without_cuit() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(4132.22), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaB,
            PuntoVenta::new(4).unwrap(), 40,
            CAE::new("BDDBOUNDARY001".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            None, None, None,
            IvaCondition::ConsumidorFinal,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert!(invoice.receptor_cuit.is_none());
    }

    #[test]
    fn factura_b_boundary_5000_00_rejected_without_cuit() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];
        let err = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaB,
            PuntoVenta::new(4).unwrap(), 41,
            CAE::new("BDDBOUNDARY002".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            None, None, None,
            IvaCondition::ConsumidorFinal,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap_err();
        assert!(matches!(err, InvoiceError::FacturaBCRequiresReceptorCuit { .. }));
    }

    #[test]
    fn factura_b_boundary_5000_01_rejected_without_cuit() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(5000.01), IvaRate::Veintiuno)];
        let err = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaB,
            PuntoVenta::new(4).unwrap(), 42,
            CAE::new("BDDBOUNDARY003".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            None, None, None,
            IvaCondition::ConsumidorFinal,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap_err();
        assert!(matches!(err, InvoiceError::FacturaBCRequiresReceptorCuit { .. }));
    }

    #[test]
    fn factura_b_boundary_5000_00_accepted_with_cuit() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaB,
            PuntoVenta::new(4).unwrap(), 43,
            CAE::new("BDDBOUNDARY004".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("20112223348".into()).unwrap()),
            Some("R".into()), Some("D".into()),
            IvaCondition::Monotributista,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert!(invoice.receptor_cuit.is_some());
    }

    #[test]
    fn factura_b_boundary_1_00_accepted_without_cuit() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(1.00), IvaRate::Veintiuno)];
        let invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaB,
            PuntoVenta::new(4).unwrap(), 44,
            CAE::new("BDDBOUNDARY005".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            None, None, None,
            IvaCondition::ConsumidorFinal,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        assert!(invoice.receptor_cuit.is_none());
    }

    // ─── NotaCredito/NotaDebito anulación ─────────────────────────

    #[test]
    fn nota_credito_anulacion() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let base_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 45,
            CAE::new("NCANULATETEST".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        let nc = NotaCredito::new(base_invoice, InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, AdjustmentReason::Return).unwrap();
        let anulado = nc.anular().unwrap();
        assert_eq!(anulado.invoice.status, InvoiceStatus::Anulada);
    }

    #[test]
    fn nota_debito_anulacion() {
        let invoice_id = Uuid::now_v7();
        let items = vec![make_line(invoice_id, "Item", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let base_invoice = Invoice::new(
            Uuid::now_v7(),
            InvoiceType::FacturaA,
            PuntoVenta::new(4).unwrap(), 46,
            CAE::new("NDANULATETEST".into()).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
            None,
            CUIT::new("30710230451".into()).unwrap(),
            "C".into(), "D".into(), IvaCondition::ResponsableInscripto,
            None, NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
            Some(CUIT::new("30522345675".into()).unwrap()),
            Some("R".into()), Some("D".into()), IvaCondition::ResponsableInscripto,
            items,
            vec![],
            HashMap::new(),
            None,
            "QR".into(),
            Uuid::now_v7(),
        false,false,)
        .unwrap();
        let nd = NotaDebito::new(base_invoice, InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, AdjustmentReason::AdditionalCharge).unwrap();
        let anulado = nd.anular().unwrap();
        assert_eq!(anulado.invoice.status, InvoiceStatus::Anulada);
    }

    // ─── Recibo with both invoice and liquidación ─────────────────

    #[test]
    fn recibo_with_both_references() {
        let invoice_id = Uuid::now_v7();
        let liquidacion_id = Uuid::now_v7();
        let recibo = Recibo::new(
            Uuid::now_v7(),
            ReceiptType::ReciboB,
            PuntoVenta::new(4).unwrap(), 3,
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            Money::ars(dec!(60500.00)),
            "TRANSFERENCIA".into(),
            Some(invoice_id),
            Some(liquidacion_id),
        )
        .unwrap();
        assert_eq!(recibo.factura_asociada_id, Some(invoice_id));
        assert_eq!(recibo.liquidacion_ref, Some(liquidacion_id));
    }
}
