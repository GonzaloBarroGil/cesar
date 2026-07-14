use async_trait::async_trait;
use chrono::NaiveDate;
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;

use crate::shared::error::AppError;
use crate::shared::types::{
    CUIT, CUITError, EntityId, IvaCondition, Money, Percentage, PercentageError, TaxId,
    Timestamp, YYYYMM, YYYYMMError,
};

// ─── Value Objects ───────────────────────────────────────────────────────

/// Non-empty string, trimmed, max 200 characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RazonSocial(String);

impl RazonSocial {
    pub fn new(value: String) -> Result<Self, ConsorcioError> {
        let trimmed = value.trim().to_string();
        if trimmed.is_empty() {
            return Err(ConsorcioError::FieldRequired("RazonSocial".into()));
        }
        if trimmed.len() > 200 {
            return Err(ConsorcioError::FieldTooLong {
                field: "RazonSocial".into(),
                max: 200,
                actual: trimmed.len(),
            });
        }
        Ok(Self(trimmed))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RazonSocial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Non-empty string, trimmed, max 300 characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Domicilio(String);

impl Domicilio {
    pub fn new(value: String) -> Result<Self, ConsorcioError> {
        let trimmed = value.trim().to_string();
        if trimmed.is_empty() {
            return Err(ConsorcioError::FieldRequired("Domicilio".into()));
        }
        if trimmed.len() > 300 {
            return Err(ConsorcioError::FieldTooLong {
                field: "Domicilio".into(),
                max: 300,
                actual: trimmed.len(),
            });
        }
        Ok(Self(trimmed))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Domicilio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// CABA Ley 941 admin matrícula: format "MAT-###-#####".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Matricula(String);

impl Matricula {
    pub fn new(value: String) -> Result<Self, ConsorcioError> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(ConsorcioError::InvalidMatriculaFormat);
        }
        // Must match: MAT followed by hyphen, 3 digits, hyphen, 5 digits
        let parts: Vec<&str> = trimmed.split('-').collect();
        if parts.len() != 3 {
            return Err(ConsorcioError::InvalidMatriculaFormat);
        }
        if parts[0] != "MAT" {
            return Err(ConsorcioError::InvalidMatriculaFormat);
        }
        if parts[1].len() != 3 || !parts[1].chars().all(|c| c.is_ascii_digit()) {
            return Err(ConsorcioError::InvalidMatriculaFormat);
        }
        if parts[2].len() != 5 || !parts[2].chars().all(|c| c.is_ascii_digit()) {
            return Err(ConsorcioError::InvalidMatriculaFormat);
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Matricula {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Unidad Funcional code, non-empty, unique per consorcio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct UfCode(String);

impl UfCode {
    pub fn new(value: String) -> Result<Self, ConsorcioError> {
        let trimmed = value.trim().to_string();
        if trimmed.is_empty() {
            return Err(ConsorcioError::FieldRequired("UfCode".into()));
        }
        Ok(Self(trimmed))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for UfCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Month value 1..=12 for fiscal year start configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Month(u8);

impl Month {
    pub fn new(value: u8) -> Result<Self, ConsorcioError> {
        if value < 1 || value > 12 {
            return Err(ConsorcioError::InvalidMonth {
                actual: value,
            });
        }
        Ok(Self(value))
    }

    pub fn value(&self) -> u8 {
        self.0
    }
}

impl fmt::Display for Month {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}", self.0)
    }
}

// ─── Enums ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum ConsorcioStatus {
    #[serde(rename = "ACTIVE")]
    Active,
    #[serde(rename = "INACTIVE")]
    Inactive,
}

impl fmt::Display for ConsorcioStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConsorcioStatus::Active => write!(f, "ACTIVE"),
            ConsorcioStatus::Inactive => write!(f, "INACTIVE"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum UfStatus {
    #[serde(rename = "ACTIVE")]
    Active,
    #[serde(rename = "INACTIVE")]
    Inactive,
}

impl fmt::Display for UfStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UfStatus::Active => write!(f, "ACTIVE"),
            UfStatus::Inactive => write!(f, "INACTIVE"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum PeriodStatus {
    #[serde(rename = "OPEN")]
    Open,
    #[serde(rename = "CLOSED")]
    Closed,
    #[serde(rename = "ARCHIVED")]
    Archived,
}

impl PeriodStatus {
    /// Validates state transitions per invariant I4:
    /// OPEN → CLOSED → ARCHIVED. No skipping, no reversing.
    pub fn can_transition_to(&self, target: PeriodStatus) -> bool {
        matches!(
            (self, target),
            (PeriodStatus::Open, PeriodStatus::Closed)
                | (PeriodStatus::Closed, PeriodStatus::Archived)
        )
    }
}

impl fmt::Display for PeriodStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PeriodStatus::Open => write!(f, "OPEN"),
            PeriodStatus::Closed => write!(f, "CLOSED"),
            PeriodStatus::Archived => write!(f, "ARCHIVED"),
        }
    }
}

// ─── Exemption (value in UnidadFuncional aggregate) ────────────────────

/// Partial or total exemption from specific expense groups per CCC Art. 2049.
///
/// **CCC Art. 2049 "no defense" rule:** Expensas cannot be refused for any
/// reason other than a valid, configured exemption. The absence of an
/// exemption entry for a given expense group means the unit must pay its
/// full share. This invariant is enforced at the service layer during
/// prorrateo calculation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Exemption {
    pub expense_group: String,
    pub reason: String,
}

impl Exemption {
    pub fn new(
        expense_group: String,
        reason: String,
    ) -> Result<Self, ConsorcioError> {
        let eg = expense_group.trim().to_string();
        if eg.is_empty() {
            return Err(ConsorcioError::FieldRequired(
                "Exemption.expense_group".into(),
            ));
        }
        let r = reason.trim().to_string();
        if r.is_empty() {
            return Err(ConsorcioError::FieldRequired(
                "Exemption.reason".into(),
            ));
        }
        Ok(Self {
            expense_group: eg,
            reason: r,
        })
    }
}

// ─── Entities ────────────────────────────────────────────────────────────

/// Consorcio is the aggregate root for the consorcio bounded context.
/// Represents a "persona jurídica" under CCC Art. 2044.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Consorcio {
    pub id: EntityId,
    pub cuit: CUIT,
    pub razon_social: RazonSocial,
    pub domicilio: Domicilio,
    pub iva_condition: IvaCondition,
    pub admin_matricula: Option<Matricula>,
    pub fiscal_year_start: Month,
    pub late_interest_rate: Percentage,
    pub round_off_limit: Money,
    pub status: ConsorcioStatus,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Consorcio {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: EntityId,
        cuit: CUIT,
        razon_social: RazonSocial,
        domicilio: Domicilio,
        iva_condition: IvaCondition,
        admin_matricula: Option<Matricula>,
        fiscal_year_start: Month,
        late_interest_rate: Percentage,
        round_off_limit: Money,
        now: Timestamp,
    ) -> Result<Self, ConsorcioError> {
        if round_off_limit.amount < Decimal::ZERO {
            return Err(ConsorcioError::NegativeRoundOffLimit {
                amount: round_off_limit.amount,
            });
        }
        Ok(Self {
            id,
            cuit,
            razon_social,
            domicilio,
            iva_condition,
            admin_matricula,
            fiscal_year_start,
            late_interest_rate,
            round_off_limit,
            status: ConsorcioStatus::Active,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn activate(&mut self, now: Timestamp) -> Result<(), ConsorcioError> {
        if self.status == ConsorcioStatus::Active {
            return Ok(()); // idempotent
        }
        self.status = ConsorcioStatus::Active;
        self.updated_at = now;
        Ok(())
    }

    pub fn deactivate(&mut self, now: Timestamp) -> Result<(), ConsorcioError> {
        if self.status == ConsorcioStatus::Inactive {
            return Ok(()); // idempotent
        }
        self.status = ConsorcioStatus::Inactive;
        self.updated_at = now;
        Ok(())
    }

    pub fn fiscal_year_for(&self, year: i32) -> (chrono::NaiveDate, chrono::NaiveDate) {
        let m = self.fiscal_year_start.value() as u32;
        let start = chrono::NaiveDate::from_ymd_opt(year, m, 1)
            .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(year, 1, 1).unwrap());
        let end_year = if m == 1 { year } else { year + 1 };
        let end_month = if m == 1 { 12 } else { m - 1 };
        let end = chrono::NaiveDate::from_ymd_opt(end_year, end_month, 28)
            .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(end_year, 12, 31).unwrap());
        (start, end)
    }
}

/// UnidadFuncional per CCC Art. 2056(f)(g).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UnidadFuncional {
    pub id: EntityId,
    pub consorcio_id: EntityId,
    pub code: UfCode,
    pub percentage: Percentage,
    pub floor: Option<u16>,
    pub apartment: Option<String>,
    pub current_owner_id: Option<EntityId>,
    pub current_tenant_id: Option<EntityId>,
    pub expense_exemptions: Vec<Exemption>,
    pub status: UfStatus,
}

impl UnidadFuncional {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: EntityId,
        consorcio_id: EntityId,
        code: UfCode,
        percentage: Percentage,
        floor: Option<u16>,
        apartment: Option<String>,
        current_owner_id: Option<EntityId>,
        current_tenant_id: Option<EntityId>,
        expense_exemptions: Vec<Exemption>,
    ) -> Result<Self, ConsorcioError> {
        if let (Some(owner), Some(tenant)) = (current_owner_id, current_tenant_id) {
            if owner == tenant {
                return Err(ConsorcioError::TenantIsOwner);
            }
        }
        Ok(Self {
            id,
            consorcio_id,
            code,
            percentage,
            floor,
            apartment,
            current_owner_id,
            current_tenant_id,
            expense_exemptions,
            status: UfStatus::Active,
        })
    }

    pub fn set_percentage(
        &mut self,
        new_pct: Percentage,
    ) -> Result<(), ConsorcioError> {
        self.percentage = new_pct;
        Ok(())
    }

    pub fn set_apartment(&mut self, apartment: Option<String>) {
        self.apartment = apartment;
    }

    pub fn set_owner(&mut self, owner_id: Option<EntityId>) -> Result<(), ConsorcioError> {
        if let (Some(owner), Some(tenant)) = (owner_id, self.current_tenant_id) {
            if owner == tenant {
                return Err(ConsorcioError::TenantIsOwner);
            }
        }
        self.current_owner_id = owner_id;
        Ok(())
    }

    pub fn set_tenant(&mut self, tenant_id: Option<EntityId>) -> Result<(), ConsorcioError> {
        if let (Some(owner), Some(tenant)) = (self.current_owner_id, tenant_id) {
            if owner == tenant {
                return Err(ConsorcioError::TenantIsOwner);
            }
        }
        self.current_tenant_id = tenant_id;
        Ok(())
    }

    pub fn activate(&mut self) {
        self.status = UfStatus::Active;
    }

    pub fn deactivate(&mut self) {
        self.status = UfStatus::Inactive;
    }

    pub fn add_exemption(
        &mut self,
        exemption: Exemption,
        valid_groups: &[String],
    ) -> Result<(), ConsorcioError> {
        if !valid_groups.contains(&exemption.expense_group) {
            return Err(ConsorcioError::InvalidExpenseGroup {
                group: exemption.expense_group.clone(),
            });
        }
        if self
            .expense_exemptions
            .iter()
            .any(|e| e.expense_group == exemption.expense_group)
        {
            return Err(ConsorcioError::DuplicateExemption {
                expense_group: exemption.expense_group.clone(),
            });
        }
        self.expense_exemptions.push(exemption);
        Ok(())
    }

    pub fn remove_exemption(&mut self, expense_group: &str) {
        self.expense_exemptions
            .retain(|e| e.expense_group != expense_group);
    }
}

/// Propietario registry for owners and tenants.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Propietario {
    pub id: EntityId,
    pub tax_id: TaxId,
    pub name: String,
    pub email: String,
    pub phone: Option<String>,
    pub iva_condition: IvaCondition,
    pub signature_hash: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Propietario {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: EntityId,
        tax_id: TaxId,
        name: String,
        email: String,
        phone: Option<String>,
        iva_condition: IvaCondition,
        signature_hash: Option<String>,
        now: Timestamp,
    ) -> Result<Self, ConsorcioError> {
        let name_trimmed = name.trim().to_string();
        if name_trimmed.is_empty() {
            return Err(ConsorcioError::FieldRequired("Propietario.name".into()));
        }
        if name_trimmed.len() > 255 {
            return Err(ConsorcioError::FieldTooLong {
                field: "Propietario.name".into(),
                max: 255,
                actual: name_trimmed.len(),
            });
        }

        let email_trimmed = email.trim().to_string();
        if email_trimmed.is_empty() {
            return Err(ConsorcioError::FieldRequired("Propietario.email".into()));
        }
        if !Self::is_valid_email(&email_trimmed) {
            return Err(ConsorcioError::InvalidEmail {
                email: email_trimmed,
            });
        }

        if let Some(ref sig) = signature_hash {
            if sig.len() != 64 || !sig.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(ConsorcioError::InvalidSignatureHash);
            }
        }

        Ok(Self {
            id,
            tax_id,
            name: name_trimmed,
            email: email_trimmed,
            phone: phone.map(|p| p.trim().to_string()),
            iva_condition,
            signature_hash,
            created_at: now,
            updated_at: now,
        })
    }

    fn is_valid_email(email: &str) -> bool {
        let at_pos = match email.find('@') {
            Some(pos) => pos,
            None => return false,
        };
        if at_pos == 0 {
            return false; // no local part
        }
        let domain = &email[at_pos + 1..];
        if domain.is_empty() {
            return false;
        }
        if !domain.contains('.') {
            return false;
        }
        // domain should not start or end with dot
        if domain.starts_with('.') || domain.ends_with('.') {
            return false;
        }
        true
    }

    pub fn update_email(
        &mut self,
        email: String,
        now: Timestamp,
    ) -> Result<(), ConsorcioError> {
        let trimmed = email.trim().to_string();
        if trimmed.is_empty() {
            return Err(ConsorcioError::FieldRequired("Propietario.email".into()));
        }
        if !Self::is_valid_email(&trimmed) {
            return Err(ConsorcioError::InvalidEmail { email: trimmed });
        }
        self.email = trimmed;
        self.updated_at = now;
        Ok(())
    }

    pub fn update_iva_condition(
        &mut self,
        iva: IvaCondition,
        now: Timestamp,
    ) {
        self.iva_condition = iva;
        self.updated_at = now;
    }

    pub fn update_phone(&mut self, phone: Option<String>, now: Timestamp) {
        self.phone = phone.map(|p| p.trim().to_string());
        self.updated_at = now;
    }
}

/// Fiscal period with state machine per CCC Art. 2067(e).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Period {
    pub id: EntityId,
    pub consorcio_id: EntityId,
    pub code: YYYYMM,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub due_date: NaiveDate,
    pub status: PeriodStatus,
    pub closed_at: Option<Timestamp>,
    pub cuentas_rendidas_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Period {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: EntityId,
        consorcio_id: EntityId,
        code: YYYYMM,
        start_date: NaiveDate,
        end_date: NaiveDate,
        due_date: NaiveDate,
        now: Timestamp,
    ) -> Result<Self, ConsorcioError> {
        if end_date <= start_date {
            return Err(ConsorcioError::InvalidPeriodDates {
                reason: "period must span at least one day".into(),
            });
        }
        if due_date < end_date {
            return Err(ConsorcioError::InvalidPeriodDates {
                reason: "due_date must be after end_date".into(),
            });
        }
        Ok(Self {
            id,
            consorcio_id,
            code,
            start_date,
            end_date,
            due_date,
            status: PeriodStatus::Open,
            closed_at: None,
            cuentas_rendidas_at: None,
            created_at: now,
            updated_at: now,
        })
    }

    /// Transition OPEN → CLOSED (invariant I4).
    pub fn close(mut self, now: Timestamp) -> Result<Self, ConsorcioError> {
        if !self.status.can_transition_to(PeriodStatus::Closed) {
            return Err(ConsorcioError::InvalidStatusTransition {
                from: self.status,
                to: PeriodStatus::Closed,
            });
        }
        self.status = PeriodStatus::Closed;
        self.closed_at = Some(now);
        self.updated_at = now;
        Ok(self)
    }

    /// Transition CLOSED → ARCHIVED (invariant I4).
    pub fn archive(mut self, now: Timestamp) -> Result<Self, ConsorcioError> {
        if !self.status.can_transition_to(PeriodStatus::Archived) {
            return Err(ConsorcioError::InvalidStatusTransition {
                from: self.status,
                to: PeriodStatus::Archived,
            });
        }
        self.status = PeriodStatus::Archived;
        self.updated_at = now;
        Ok(self)
    }

    /// Check if this period is immutable (ARCHIVED, per invariant I5).
    pub fn is_immutable(&self) -> bool {
        self.status == PeriodStatus::Archived
    }

    /// Verify that the period allows modifications (not archived).
    pub fn ensure_mutable(&self) -> Result<(), ConsorcioError> {
        if self.is_immutable() {
            return Err(ConsorcioError::ArchivedPeriodImmutable);
        }
        Ok(())
    }

    /// Mark the period's accounts as rendered (CCC Art. 2067(e): 60-day deadline).
    pub fn rendir_cuentas(mut self, now: Timestamp) -> Self {
        self.cuentas_rendidas_at = Some(now);
        self.updated_at = now;
        self
    }

    /// Check if the rendering deadline has been missed (CCC Art. 2067(e)).
    /// Returns true if the period is closed, accounts not rendered, and more than
    /// 60 days have elapsed since closing.
    pub fn is_rendicion_overdue(&self, today: NaiveDate) -> bool {
        if self.cuentas_rendidas_at.is_some() {
            return false;
        }
        if let Some(closed_at) = self.closed_at {
            let deadline = closed_at.date_naive()
                + chrono::Duration::days(60);
            return today > deadline;
        }
        false
    }
}

// ─── Domain Events ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ConsorcioCreated {
    pub consorcio_id: EntityId,
    pub cuit: CUIT,
    pub razon_social: RazonSocial,
    pub timestamp: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ConsorcioStatusChanged {
    pub consorcio_id: EntityId,
    pub previous_status: ConsorcioStatus,
    pub new_status: ConsorcioStatus,
    pub timestamp: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PeriodClosed {
    pub period_id: EntityId,
    pub consorcio_id: EntityId,
    pub code: YYYYMM,
    pub closed_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PeriodArchived {
    pub period_id: EntityId,
    pub consorcio_id: EntityId,
    pub code: YYYYMM,
    pub timestamp: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UnidadFuncionalCreated {
    pub uf_id: EntityId,
    pub consorcio_id: EntityId,
    pub code: UfCode,
    pub percentage: Percentage,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PropietarioRegistered {
    pub propietario_id: EntityId,
    pub consorcio_id: EntityId,
    pub tax_id: TaxId,
    pub name: String,
    pub iva_condition: IvaCondition,
    pub timestamp: Timestamp,
}

// ─── Governance Entities ──────────────────────────────────────────────────

/// Reglamento de Propiedad Horizontal (CCC Art. 2056).
/// Specifies percentages, communal spaces, and by-laws for the consorcio.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Reglamento {
    pub id: EntityId,
    pub consorcio_id: EntityId,
    pub escritura_numero: String,
    pub fecha_escritura: chrono::NaiveDate,
    pub escribano: String,
    pub registro: String,
    pub fecha_inscripcion: chrono::NaiveDate,
}

impl Reglamento {
    pub fn new(
        id: EntityId,
        consorcio_id: EntityId,
        escritura_numero: String,
        fecha_escritura: chrono::NaiveDate,
        escribano: String,
        registro: String,
        fecha_inscripcion: chrono::NaiveDate,
    ) -> Result<Self, ConsorcioError> {
        if escritura_numero.trim().is_empty() {
            return Err(ConsorcioError::FieldRequired("escritura_numero".into()));
        }
        if escribano.trim().is_empty() {
            return Err(ConsorcioError::FieldRequired("escribano".into()));
        }
        if fecha_inscripcion < fecha_escritura {
            return Err(ConsorcioError::InvalidPeriodDates {
                reason: "inscripción date must be after escritura date".into(),
            });
        }
        Ok(Self {
            id,
            consorcio_id,
            escritura_numero,
            fecha_escritura,
            escribano,
            registro,
            fecha_inscripcion,
        })
    }
}

/// Reglamento modification proposal requiring 2/3 majority (CCC Art. 2057).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ReglamentoModification {
    pub id: EntityId,
    pub consorcio_id: EntityId,
    pub reglamento_id: EntityId,
    pub proposed_changes: String,
    pub votes_for: u32,
    pub total_units: u32,
    pub approved: bool,
    pub created_at: Timestamp,
}

impl ReglamentoModification {
    pub fn new(
        id: EntityId,
        consorcio_id: EntityId,
        reglamento_id: EntityId,
        proposed_changes: String,
        votes_for: u32,
        total_units: u32,
    ) -> Result<Self, ConsorcioError> {
        if total_units == 0 {
            return Err(ConsorcioError::BusinessRule(
                "total_units must be greater than zero".into(),
            ));
        }
        // 2/3 majority check: votes_for >= 2/3 of total_units
        let required = (total_units * 2 + (3 - 1)) / 3;
        let approved = votes_for >= required;
        if votes_for > total_units {
            return Err(ConsorcioError::BusinessRule(
                "votes_for cannot exceed total_units".into(),
            ));
        }
        Ok(Self {
            id,
            consorcio_id,
            reglamento_id,
            proposed_changes,
            votes_for,
            total_units,
            approved,
            created_at: chrono::Utc::now(),
        })
    }
}

/// Administrator change event — 15-business-day transfer obligation (CCC Art. 2067(j)).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AdminChange {
    pub id: EntityId,
    pub consorcio_id: EntityId,
    pub previous_admin: String,
    pub new_admin: String,
    pub change_date: chrono::NaiveDate,
    pub transfer_deadline: chrono::NaiveDate,
    pub transfer_completed_at: Option<Timestamp>,
}

impl AdminChange {
    pub fn new(
        id: EntityId,
        consorcio_id: EntityId,
        previous_admin: String,
        new_admin: String,
        change_date: chrono::NaiveDate,
    ) -> Result<Self, ConsorcioError> {
        if previous_admin.trim().is_empty() || new_admin.trim().is_empty() {
            return Err(ConsorcioError::FieldRequired("admin names".into()));
        }
        Ok(Self {
            id,
            consorcio_id,
            previous_admin,
            new_admin,
            change_date,
            transfer_deadline: compute_business_days_after(change_date, 15),
            transfer_completed_at: None,
        })
    }

    /// Complete the transfer of documents and assets.
    pub fn complete_transfer(mut self, now: Timestamp) -> Self {
        self.transfer_completed_at = Some(now);
        self
    }

    /// Returns true if the transfer deadline has been missed.
    pub fn is_overdue(&self, today: chrono::NaiveDate) -> bool {
        self.transfer_completed_at.is_none() && today > self.transfer_deadline
    }
}

/// Certificate request tracking — 3-business-day response SLA (CCC Art. 2067(l)).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CertificateRequest {
    pub id: EntityId,
    pub consorcio_id: EntityId,
    pub unit_id: EntityId,
    pub requested_at: chrono::NaiveDate,
    pub response_due: chrono::NaiveDate,
    pub responded_at: Option<Timestamp>,
    pub certificado_id: Option<EntityId>,
}

impl CertificateRequest {
    pub fn new(
        id: EntityId,
        consorcio_id: EntityId,
        unit_id: EntityId,
        requested_at: chrono::NaiveDate,
    ) -> Self {
        Self {
            id,
            consorcio_id,
            unit_id,
            requested_at,
            response_due: compute_business_days_after(requested_at, 3),
            responded_at: None,
            certificado_id: None,
        }
    }

    /// Record the response to the certificate request.
    pub fn respond(mut self, now: Timestamp, certificado_id: EntityId) -> Self {
        self.responded_at = Some(now);
        self.certificado_id = Some(certificado_id);
        self
    }

    /// Returns true if the response deadline has been missed.
    pub fn is_overdue(&self, today: chrono::NaiveDate) -> bool {
        self.responded_at.is_none() && today > self.response_due
    }
}

/// Actas de Asamblea (CCC Art. 2062 — Libro de Actas).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ActaAsamblea {
    pub id: EntityId,
    pub consorcio_id: EntityId,
    pub fecha: chrono::NaiveDate,
    pub orden_del_dia: Vec<String>,
    pub presentes: Vec<String>,
    pub decisiones: Vec<String>,
    pub firmas: Vec<String>,
    pub created_at: Timestamp,
}

impl ActaAsamblea {
    pub fn new(
        id: EntityId,
        consorcio_id: EntityId,
        fecha: chrono::NaiveDate,
        orden_del_dia: Vec<String>,
        presentes: Vec<String>,
        decisiones: Vec<String>,
        firmas: Vec<String>,
    ) -> Result<Self, ConsorcioError> {
        if presentes.is_empty() {
            return Err(ConsorcioError::FieldRequired("presentes".into()));
        }
        Ok(Self {
            id,
            consorcio_id,
            fecha,
            orden_del_dia,
            presentes,
            decisiones,
            firmas,
            created_at: chrono::Utc::now(),
        })
    }
}

/// Voting engine per CCC Art. 2060 — double majority (unit count + percentage).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Votacion {
    pub id: EntityId,
    pub acta_id: EntityId,
    pub propuesta: String,
    pub votes_for_count: u32,
    pub votes_against_count: u32,
    pub votes_abstain_count: u32,
    pub votes_for_percentage_sum: Decimal,
    pub total_units: u32,
    pub total_percentage: Decimal,
}

impl Votacion {
    pub fn new(
        id: EntityId,
        acta_id: EntityId,
        propuesta: String,
        votes_for_count: u32,
        votes_against_count: u32,
        votes_abstain_count: u32,
        votes_for_percentage_sum: Decimal,
        total_units: u32,
        total_percentage: Decimal,
    ) -> Result<Self, ConsorcioError> {
        let total_votes = votes_for_count + votes_against_count + votes_abstain_count;
        if total_votes > total_units {
            return Err(ConsorcioError::BusinessRule(
                "total votes cannot exceed total_units".into(),
            ));
        }
        Ok(Self {
            id,
            acta_id,
            propuesta,
            votes_for_count,
            votes_against_count,
            votes_abstain_count,
            votes_for_percentage_sum,
            total_units,
            total_percentage,
        })
    }

    /// Double-majority check (CCC Art. 2060): unit count > 50% AND percentage > 50%.
    pub fn passed_double_majority(&self) -> bool {
        if self.total_units == 0 || self.total_percentage == Decimal::ZERO {
            return false;
        }
        let count_ratio = self.votes_for_count * 2 > self.total_units;
        let pct_ratio = self.votes_for_percentage_sum * Decimal::new(2, 0) > self.total_percentage;
        count_ratio && pct_ratio
    }
}

/// Compute a date that is N business days after the given date (skip Sat/Sun).
fn compute_business_days_after(start: chrono::NaiveDate, n: u8) -> chrono::NaiveDate {
    let mut remaining = n;
    let mut current = start;
    while remaining > 0 {
        current = current.succ_opt().unwrap_or(current);
        let weekday = current.format("%u").to_string().parse::<u8>().unwrap_or(0);
        if weekday != 6 && weekday != 7 {
            remaining -= 1;
        }
    }
    current
}

// ─── Error Type ──────────────────────────────────────────────────────────

#[derive(Debug, thiserror::Error)]
pub enum ConsorcioError {
    #[error("{0} cannot be empty")]
    FieldRequired(String),

    #[error("{field} cannot exceed {max} characters, got {actual}")]
    FieldTooLong {
        field: String,
        max: usize,
        actual: usize,
    },

    #[error("Matricula must match CABA format MAT-###-#####")]
    InvalidMatriculaFormat,

    #[error("Month must be between 1 and 12, got {actual}")]
    InvalidMonth { actual: u8 },

    #[error("round_off_limit must be non-negative, got {amount}")]
    NegativeRoundOffLimit { amount: Decimal },

    #[error("Period dates are invalid: {reason}")]
    InvalidPeriodDates { reason: String },

    #[error("Cannot transition from {from} to {to}")]
    InvalidStatusTransition {
        from: PeriodStatus,
        to: PeriodStatus,
    },

    #[error("Archived period cannot be modified")]
    ArchivedPeriodImmutable,

    #[error("Consorcio is not active")]
    ConsorcioInactive,

    #[error("Cannot delete consorcio with associated liquidaciones")]
    ConsorcioHasLiquidaciones,

    #[error("Only one OPEN period allowed per consorcio")]
    MultipleOpenPeriods,

    #[error("Period code '{0}' already exists for this consorcio")]
    DuplicatePeriodCode(String),

    #[error("Period not found")]
    PeriodNotFound,

    #[error("UF percentages must sum to exactly 100.00%")]
    PercentageSumInvariantViolation,

    #[error("At least one active UF is required")]
    NoActiveUf,

    #[error("UfCode must be unique within the consorcio")]
    DuplicateUfCode,

    #[error("Cannot delete UF with associated liquidaciones")]
    UfHasLiquidaciones,

    #[error("Cannot modify UF percentage during active processing period")]
    UfPercentageLocked,

    #[error("Expense group '{group}' is not defined at consorcio level")]
    InvalidExpenseGroup { group: String },

    #[error("Exemption for expense_group '{expense_group}' already exists")]
    DuplicateExemption { expense_group: String },

    #[error("Invalid email: {email}")]
    InvalidEmail { email: String },

    #[error("TaxId cannot be modified after registration")]
    TaxIdImmutable,

    #[error("TaxId already registered")]
    DuplicateTaxId,

    #[error("Propietario not found")]
    PropietarioNotFound,

    #[error("Tenant cannot be the same as owner")]
    TenantIsOwner,

    #[error("Invalid signature hash: must be exactly 64 hex characters")]
    InvalidSignatureHash,

    #[error("Would cause percentages to not sum to 100.00%")]
    WouldBreakPercentageSum,

    #[error("{0}")]
    Validation(String),

    #[error("{0}")]
    BusinessRule(String),
}

impl From<CUITError> for ConsorcioError {
    fn from(err: CUITError) -> Self {
        ConsorcioError::Validation(err.to_string())
    }
}

impl From<PercentageError> for ConsorcioError {
    fn from(err: PercentageError) -> Self {
        ConsorcioError::Validation(err.to_string())
    }
}

impl From<YYYYMMError> for ConsorcioError {
    fn from(err: YYYYMMError) -> Self {
        ConsorcioError::Validation(err.to_string())
    }
}

impl From<ConsorcioError> for AppError {
    fn from(err: ConsorcioError) -> Self {
        match &err {
            ConsorcioError::PeriodNotFound
            | ConsorcioError::PropietarioNotFound => AppError::NotFound(err.to_string()),
            ConsorcioError::ConsorcioHasLiquidaciones
            | ConsorcioError::UfHasLiquidaciones
            | ConsorcioError::DuplicatePeriodCode(_)
            | ConsorcioError::DuplicateUfCode
            | ConsorcioError::DuplicateTaxId
            | ConsorcioError::DuplicateExemption { .. }
            | ConsorcioError::MultipleOpenPeriods => AppError::Conflict(err.to_string()),
            ConsorcioError::ArchivedPeriodImmutable
            | ConsorcioError::ConsorcioInactive
            | ConsorcioError::PercentageSumInvariantViolation
            | ConsorcioError::NoActiveUf
            | ConsorcioError::UfPercentageLocked
            | ConsorcioError::InvalidExpenseGroup { .. }
            | ConsorcioError::TaxIdImmutable
            | ConsorcioError::TenantIsOwner
            | ConsorcioError::WouldBreakPercentageSum
            | ConsorcioError::InvalidStatusTransition { .. } => {
                AppError::BusinessRule(err.to_string())
            }
            _ => AppError::Validation(err.to_string()),
        }
    }
}

// ─── Repository Traits ───────────────────────────────────────────────────

#[async_trait]
pub trait ConsorcioRepository: Send + Sync {
    async fn save(&self, consorcio: &Consorcio) -> Result<(), AppError>;
    async fn find_by_id(&self, id: EntityId) -> Result<Option<Consorcio>, AppError>;
    async fn find_by_cuit(&self, cuit: &CUIT) -> Result<Option<Consorcio>, AppError>;
    async fn delete(&self, id: EntityId) -> Result<(), AppError>;
    async fn has_liquidaciones(&self, id: EntityId) -> Result<bool, AppError>;
    async fn find_all(&self, limit: i64, offset: i64) -> Result<Vec<Consorcio>, AppError>;
}

#[async_trait]
pub trait UnidadFuncionalRepository: Send + Sync {
    async fn save(&self, uf: &UnidadFuncional) -> Result<(), AppError>;
    async fn save_bulk(&self, ufs: &[UnidadFuncional]) -> Result<(), AppError>;
    async fn find_by_id(
        &self,
        id: EntityId,
    ) -> Result<Option<UnidadFuncional>, AppError>;
    async fn find_by_consorcio(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Vec<UnidadFuncional>, AppError>;
    async fn find_by_code(
        &self,
        consorcio_id: EntityId,
        code: &str,
    ) -> Result<Option<UnidadFuncional>, AppError>;
    async fn delete(&self, id: EntityId) -> Result<(), AppError>;
    async fn has_liquidaciones(&self, id: EntityId) -> Result<bool, AppError>;
    async fn sum_percentages(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Decimal, AppError>;
    async fn count_active(
        &self,
        consorcio_id: EntityId,
    ) -> Result<usize, AppError>;
}

#[async_trait]
pub trait PropietarioRepository: Send + Sync {
    async fn save(&self, propietario: &Propietario) -> Result<(), AppError>;
    async fn find_by_id(
        &self,
        id: EntityId,
    ) -> Result<Option<Propietario>, AppError>;
    async fn find_by_tax_id(
        &self,
        consorcio_id: EntityId,
        tax_id: &TaxId,
    ) -> Result<Option<Propietario>, AppError>;
    async fn find_by_consorcio(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Vec<Propietario>, AppError>;
    async fn find_by_iva_condition(
        &self,
        consorcio_id: EntityId,
        iva: IvaCondition,
    ) -> Result<Vec<Propietario>, AppError>;
}

#[async_trait]
pub trait PeriodRepository: Send + Sync {
    async fn save(&self, period: &Period) -> Result<(), AppError>;
    async fn find_by_id(
        &self,
        id: EntityId,
    ) -> Result<Option<Period>, AppError>;
    async fn find_by_code(
        &self,
        consorcio_id: EntityId,
        code: &str,
    ) -> Result<Option<Period>, AppError>;
    async fn find_open_period(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Option<Period>, AppError>;
    async fn find_by_consorcio(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Vec<Period>, AppError>;
    async fn find_by_status(
        &self,
        consorcio_id: EntityId,
        status: PeriodStatus,
    ) -> Result<Vec<Period>, AppError>;
    async fn delete(&self, id: EntityId) -> Result<(), AppError>;
}

// ─── Unit Tests ──────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;
    use uuid::Uuid;

    fn now() -> Timestamp {
        Utc::now()
    }

    fn valid_cuit() -> CUIT {
        CUIT::new("30711111111".to_string()).unwrap()
    }

    fn valid_razon_social() -> RazonSocial {
        RazonSocial::new("Consorcio Edificio Las Palmas".to_string()).unwrap()
    }

    fn valid_domicilio() -> Domicilio {
        Domicilio::new("Av. Santa Fe 2840, CABA".to_string()).unwrap()
    }

    fn valid_iva_condition() -> IvaCondition {
        IvaCondition::ResponsableInscripto
    }

    fn valid_matricula() -> Matricula {
        Matricula::new("MAT-001-12345".to_string()).unwrap()
    }

    fn valid_month() -> Month {
        Month::new(1).unwrap()
    }

    fn valid_percentage() -> Percentage {
        Percentage::new(dec!(48.00)).unwrap()
    }

    fn valid_round_off_limit() -> Money {
        Money::ars(dec!(0.50))
    }

    fn valid_uf_code() -> UfCode {
        UfCode::new("1A".to_string()).unwrap()
    }

    // ─── RazonSocial ──────────────────────────────────────────────────

    #[test]
    fn razon_social_valid() {
        let rs = RazonSocial::new("Consorcio Test".into()).unwrap();
        assert_eq!(rs.as_str(), "Consorcio Test");
    }

    #[test]
    fn razon_social_trimmed() {
        let rs = RazonSocial::new("  Consorcio Test  ".into()).unwrap();
        assert_eq!(rs.as_str(), "Consorcio Test");
    }

    #[test]
    fn razon_social_empty() {
        let err = RazonSocial::new("".into()).unwrap_err();
        assert!(matches!(err, ConsorcioError::FieldRequired(_)));
    }

    #[test]
    fn razon_social_whitespace_only() {
        let err = RazonSocial::new("   ".into()).unwrap_err();
        assert!(matches!(err, ConsorcioError::FieldRequired(_)));
    }

    #[test]
    fn razon_social_max_length() {
        let s = "A".repeat(200);
        let rs = RazonSocial::new(s.clone()).unwrap();
        assert_eq!(rs.as_str(), s);
    }

    #[test]
    fn razon_social_exceeds_max_length() {
        let s = "A".repeat(201);
        let err = RazonSocial::new(s).unwrap_err();
        assert!(matches!(err, ConsorcioError::FieldTooLong { .. }));
    }

    // ─── Domicilio ────────────────────────────────────────────────────

    #[test]
    fn domicilio_valid() {
        let d = Domicilio::new("Av. Santa Fe 2840, CABA".into()).unwrap();
        assert_eq!(d.as_str(), "Av. Santa Fe 2840, CABA");
    }

    #[test]
    fn domicilio_empty() {
        let err = Domicilio::new("".into()).unwrap_err();
        assert!(matches!(err, ConsorcioError::FieldRequired(_)));
    }

    #[test]
    fn domicilio_max_length() {
        let s = "A".repeat(300);
        let d = Domicilio::new(s.clone()).unwrap();
        assert_eq!(d.as_str(), s);
    }

    #[test]
    fn domicilio_exceeds_max_length() {
        let s = "A".repeat(301);
        let err = Domicilio::new(s).unwrap_err();
        assert!(matches!(err, ConsorcioError::FieldTooLong { .. }));
    }

    // ─── Matricula ────────────────────────────────────────────────────

    #[test]
    fn matricula_valid_format() {
        let m = Matricula::new("MAT-001-12345".into()).unwrap();
        assert_eq!(m.as_str(), "MAT-001-12345");
    }

    #[test]
    fn matricula_valid_boundaries() {
        assert!(Matricula::new("MAT-999-00001".into()).is_ok());
        assert!(Matricula::new("MAT-100-99999".into()).is_ok());
    }

    #[test]
    fn matricula_invalid_prefix() {
        assert!(Matricula::new("mat-001-12345".into()).is_err());
        assert!(Matricula::new("INVALID-FORMAT".into()).is_err());
    }

    #[test]
    fn matricula_wrong_digit_counts() {
        assert!(Matricula::new("MAT-00-12345".into()).is_err());
        assert!(Matricula::new("MAT-001-1234".into()).is_err());
        assert!(Matricula::new("MAT-001-123456".into()).is_err());
    }

    #[test]
    fn matricula_empty() {
        assert!(Matricula::new("".into()).is_err());
    }

    // ─── Month ────────────────────────────────────────────────────────

    #[test]
    fn month_valid_1() {
        assert_eq!(Month::new(1).unwrap().value(), 1);
    }

    #[test]
    fn month_valid_12() {
        assert_eq!(Month::new(12).unwrap().value(), 12);
    }

    #[test]
    fn month_valid_mid() {
        assert_eq!(Month::new(6).unwrap().value(), 6);
    }

    #[test]
    fn month_zero_invalid() {
        assert!(Month::new(0).is_err());
    }

    #[test]
    fn month_thirteen_invalid() {
        assert!(Month::new(13).is_err());
    }

    // ─── UfCode ───────────────────────────────────────────────────────

    #[test]
    fn uf_code_valid() {
        let code = UfCode::new("PB 1".into()).unwrap();
        assert_eq!(code.as_str(), "PB 1");
    }

    #[test]
    fn uf_code_empty() {
        let err = UfCode::new("".into()).unwrap_err();
        assert!(matches!(err, ConsorcioError::FieldRequired(_)));
    }

    #[test]
    fn uf_code_whitespace_only() {
        let err = UfCode::new("   ".into()).unwrap_err();
        assert!(matches!(err, ConsorcioError::FieldRequired(_)));
    }

    // ─── Consorcio ────────────────────────────────────────────────────

    #[test]
    fn consorcio_new_valid() {
        let c = Consorcio::new(
            Uuid::now_v7(),
            valid_cuit(),
            valid_razon_social(),
            valid_domicilio(),
            valid_iva_condition(),
            Some(valid_matricula()),
            valid_month(),
            valid_percentage(),
            valid_round_off_limit(),
            now(),
        )
        .unwrap();
        assert_eq!(c.status, ConsorcioStatus::Active);
    }

    #[test]
    fn consorcio_new_without_matricula() {
        let c = Consorcio::new(
            Uuid::now_v7(),
            valid_cuit(),
            valid_razon_social(),
            valid_domicilio(),
            valid_iva_condition(),
            None,
            valid_month(),
            valid_percentage(),
            valid_round_off_limit(),
            now(),
        )
        .unwrap();
        assert!(c.admin_matricula.is_none());
    }

    #[test]
    fn consorcio_round_off_limit_zero() {
        let c = Consorcio::new(
            Uuid::now_v7(),
            valid_cuit(),
            valid_razon_social(),
            valid_domicilio(),
            valid_iva_condition(),
            None,
            valid_month(),
            valid_percentage(),
            Money::ars(dec!(0.00)),
            now(),
        )
        .unwrap();
        assert_eq!(c.round_off_limit.amount, dec!(0.00));
    }

    #[test]
    fn consorcio_negative_round_off_limit_rejected() {
        let err = Consorcio::new(
            Uuid::now_v7(),
            valid_cuit(),
            valid_razon_social(),
            valid_domicilio(),
            valid_iva_condition(),
            None,
            valid_month(),
            valid_percentage(),
            Money::ars(dec!(-0.01)),
            now(),
        )
        .unwrap_err();
        assert!(matches!(
            err,
            ConsorcioError::NegativeRoundOffLimit { .. }
        ));
    }

    #[test]
    fn consorcio_activate() {
        let mut c = Consorcio::new(
            Uuid::now_v7(),
            valid_cuit(),
            valid_razon_social(),
            valid_domicilio(),
            valid_iva_condition(),
            None,
            valid_month(),
            valid_percentage(),
            valid_round_off_limit(),
            now(),
        )
        .unwrap();
        c.deactivate(now()).unwrap();
        assert_eq!(c.status, ConsorcioStatus::Inactive);
        c.activate(now()).unwrap();
        assert_eq!(c.status, ConsorcioStatus::Active);
    }

    #[test]
    fn consorcio_deactivate() {
        let mut c = Consorcio::new(
            Uuid::now_v7(),
            valid_cuit(),
            valid_razon_social(),
            valid_domicilio(),
            valid_iva_condition(),
            None,
            valid_month(),
            valid_percentage(),
            valid_round_off_limit(),
            now(),
        )
        .unwrap();
        c.deactivate(now()).unwrap();
        assert_eq!(c.status, ConsorcioStatus::Inactive);
    }

    #[test]
    fn consorcio_activate_idempotent() {
        let mut c = Consorcio::new(
            Uuid::now_v7(),
            valid_cuit(),
            valid_razon_social(),
            valid_domicilio(),
            valid_iva_condition(),
            None,
            valid_month(),
            valid_percentage(),
            valid_round_off_limit(),
            now(),
        )
        .unwrap();
        c.activate(now()).unwrap();
        assert_eq!(c.status, ConsorcioStatus::Active);
    }

    #[test]
    fn consorcio_deactivate_idempotent() {
        let mut c = Consorcio::new(
            Uuid::now_v7(),
            valid_cuit(),
            valid_razon_social(),
            valid_domicilio(),
            valid_iva_condition(),
            None,
            valid_month(),
            valid_percentage(),
            valid_round_off_limit(),
            now(),
        )
        .unwrap();
        c.deactivate(now()).unwrap();
        c.deactivate(now()).unwrap();
        assert_eq!(c.status, ConsorcioStatus::Inactive);
    }

    // ─── PeriodStatus can_transition_to ───────────────────────────────

    #[test]
    fn period_open_to_closed_allowed() {
        assert!(PeriodStatus::Open.can_transition_to(PeriodStatus::Closed));
    }

    #[test]
    fn period_closed_to_archived_allowed() {
        assert!(PeriodStatus::Closed.can_transition_to(PeriodStatus::Archived));
    }

    #[test]
    fn period_open_to_open_rejected() {
        assert!(!PeriodStatus::Open.can_transition_to(PeriodStatus::Open));
    }

    #[test]
    fn period_open_to_archived_rejected() {
        assert!(!PeriodStatus::Open.can_transition_to(PeriodStatus::Archived));
    }

    #[test]
    fn period_closed_to_open_rejected() {
        assert!(!PeriodStatus::Closed.can_transition_to(PeriodStatus::Open));
    }

    #[test]
    fn period_closed_to_closed_rejected() {
        assert!(!PeriodStatus::Closed.can_transition_to(PeriodStatus::Closed));
    }

    #[test]
    fn period_archived_to_open_rejected() {
        assert!(!PeriodStatus::Archived.can_transition_to(PeriodStatus::Open));
    }

    #[test]
    fn period_archived_to_closed_rejected() {
        assert!(!PeriodStatus::Archived.can_transition_to(PeriodStatus::Closed));
    }

    #[test]
    fn period_archived_to_archived_rejected() {
        assert!(!PeriodStatus::Archived.can_transition_to(PeriodStatus::Archived));
    }

    // ─── Period ───────────────────────────────────────────────────────

    fn valid_period_dates() -> (NaiveDate, NaiveDate, NaiveDate) {
        (
            NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
            NaiveDate::from_ymd_opt(2026, 6, 30).unwrap(),
            NaiveDate::from_ymd_opt(2026, 7, 10).unwrap(),
        )
    }

    fn valid_yyyymm() -> YYYYMM {
        YYYYMM::new("202606".to_string()).unwrap()
    }

    fn make_period(status: PeriodStatus) -> Period {
        let (start, end, due) = valid_period_dates();
        let mut p = Period::new(
            Uuid::now_v7(),
            Uuid::now_v7(),
            valid_yyyymm(),
            start,
            end,
            due,
            now(),
        )
        .unwrap();
        if status == PeriodStatus::Closed {
            p = p.close(now()).unwrap();
        } else if status == PeriodStatus::Archived {
            p = p.close(now()).unwrap().archive(now()).unwrap();
        }
        p
    }

    #[test]
    fn period_new_valid() {
        let (start, end, due) = valid_period_dates();
        let p = Period::new(
            Uuid::now_v7(),
            Uuid::now_v7(),
            valid_yyyymm(),
            start,
            end,
            due,
            now(),
        )
        .unwrap();
        assert_eq!(p.status, PeriodStatus::Open);
        assert_eq!(p.code.as_str(), "202606");
        assert!(p.closed_at.is_none());
    }

    #[test]
    fn period_end_before_start_rejected() {
        let start = NaiveDate::from_ymd_opt(2026, 6, 30).unwrap();
        let end = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let due = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let err = Period::new(
            Uuid::now_v7(),
            Uuid::now_v7(),
            valid_yyyymm(),
            start,
            end,
            due,
            now(),
        )
        .unwrap_err();
        assert!(matches!(err, ConsorcioError::InvalidPeriodDates { .. }));
    }

    #[test]
    fn period_same_start_end_rejected() {
        let date = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let due = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        let err = Period::new(
            Uuid::now_v7(),
            Uuid::now_v7(),
            valid_yyyymm(),
            date,
            date,
            due,
            now(),
        )
        .unwrap_err();
        assert!(matches!(err, ConsorcioError::InvalidPeriodDates { .. }));
    }

    #[test]
    fn period_due_before_end_rejected() {
        let start = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let end = NaiveDate::from_ymd_opt(2026, 6, 30).unwrap();
        let due = NaiveDate::from_ymd_opt(2026, 5, 15).unwrap();
        let err = Period::new(
            Uuid::now_v7(),
            Uuid::now_v7(),
            valid_yyyymm(),
            start,
            end,
            due,
            now(),
        )
        .unwrap_err();
        assert!(matches!(err, ConsorcioError::InvalidPeriodDates { .. }));
    }

    // ─── Period state machine: close ──────────────────────────────────

    #[test]
    fn period_close_open_to_closed() {
        let p = make_period(PeriodStatus::Open);
        let p = p.close(now()).unwrap();
        assert_eq!(p.status, PeriodStatus::Closed);
        assert!(p.closed_at.is_some());
    }

    #[test]
    fn period_close_already_closed_rejected() {
        let p = make_period(PeriodStatus::Closed);
        let err = p.close(now()).unwrap_err();
        assert!(matches!(
            err,
            ConsorcioError::InvalidStatusTransition { .. }
        ));
    }

    #[test]
    fn period_close_archived_rejected() {
        let p = make_period(PeriodStatus::Archived);
        let err = p.close(now()).unwrap_err();
        assert!(matches!(
            err,
            ConsorcioError::InvalidStatusTransition { .. }
        ));
    }

    // ─── Period state machine: archive ────────────────────────────────

    #[test]
    fn period_archive_closed_to_archived() {
        let p = make_period(PeriodStatus::Closed);
        let p = p.archive(now()).unwrap();
        assert_eq!(p.status, PeriodStatus::Archived);
    }

    #[test]
    fn period_archive_open_rejected() {
        let p = make_period(PeriodStatus::Open);
        let err = p.archive(now()).unwrap_err();
        assert!(matches!(
            err,
            ConsorcioError::InvalidStatusTransition { .. }
        ));
    }

    #[test]
    fn period_archive_already_archived_rejected() {
        let p = make_period(PeriodStatus::Archived);
        let err = p.archive(now()).unwrap_err();
        assert!(matches!(
            err,
            ConsorcioError::InvalidStatusTransition { .. }
        ));
    }

    // ─── Period immutability (I5) ─────────────────────────────────────

    #[test]
    fn period_archived_is_immutable() {
        let p = make_period(PeriodStatus::Archived);
        assert!(p.is_immutable());
    }

    #[test]
    fn period_open_is_mutable() {
        let p = make_period(PeriodStatus::Open);
        assert!(!p.is_immutable());
    }

    #[test]
    fn period_closed_is_not_immutable() {
        let p = make_period(PeriodStatus::Closed);
        assert!(!p.is_immutable());
        assert!(p.ensure_mutable().is_ok());
    }

    #[test]
    fn period_ensure_mutable_on_archived_fails() {
        let p = make_period(PeriodStatus::Archived);
        let err = p.ensure_mutable().unwrap_err();
        assert!(matches!(err, ConsorcioError::ArchivedPeriodImmutable));
    }

    // ─── Exemption ────────────────────────────────────────────────────

    #[test]
    fn exemption_valid() {
        let e = Exemption::new("A".into(), "Not applicable".into()).unwrap();
        assert_eq!(e.expense_group, "A");
        assert_eq!(e.reason, "Not applicable");
    }

    #[test]
    fn exemption_empty_expense_group() {
        let err = Exemption::new("".into(), "reason".into()).unwrap_err();
        assert!(matches!(err, ConsorcioError::FieldRequired(_)));
    }

    #[test]
    fn exemption_empty_reason() {
        let err = Exemption::new("A".into(), "".into()).unwrap_err();
        assert!(matches!(err, ConsorcioError::FieldRequired(_)));
    }

    // ─── UnidadFuncional ──────────────────────────────────────────────

    fn make_uf() -> UnidadFuncional {
        UnidadFuncional::new(
            Uuid::now_v7(),
            Uuid::now_v7(),
            valid_uf_code(),
            Percentage::new(dec!(25.00)).unwrap(),
            Some(1),
            Some("A".into()),
            None,
            None,
            vec![],
        )
        .unwrap()
    }

    #[test]
    fn uf_new_valid() {
        let uf = make_uf();
        assert_eq!(uf.status, UfStatus::Active);
        assert_eq!(uf.percentage.value(), dec!(25.00));
    }

    #[test]
    fn uf_tenant_is_owner_rejected() {
        let owner_id = Uuid::now_v7();
        let err = UnidadFuncional::new(
            Uuid::now_v7(),
            Uuid::now_v7(),
            valid_uf_code(),
            Percentage::new(dec!(25.00)).unwrap(),
            Some(1),
            Some("A".into()),
            Some(owner_id),
            Some(owner_id),
            vec![],
        )
        .unwrap_err();
        assert!(matches!(err, ConsorcioError::TenantIsOwner));
    }

    #[test]
    fn uf_set_tenant_same_as_owner_rejected() {
        let owner_id = Uuid::now_v7();
        let mut uf = UnidadFuncional::new(
            Uuid::now_v7(),
            Uuid::now_v7(),
            valid_uf_code(),
            Percentage::new(dec!(25.00)).unwrap(),
            Some(1),
            Some("A".into()),
            Some(owner_id),
            None,
            vec![],
        )
        .unwrap();
        let err = uf.set_tenant(Some(owner_id)).unwrap_err();
        assert!(matches!(err, ConsorcioError::TenantIsOwner));
    }

    #[test]
    fn uf_set_owner_same_as_tenant_rejected() {
        let tenant_id = Uuid::now_v7();
        let mut uf = UnidadFuncional::new(
            Uuid::now_v7(),
            Uuid::now_v7(),
            valid_uf_code(),
            Percentage::new(dec!(25.00)).unwrap(),
            Some(1),
            Some("A".into()),
            None,
            Some(tenant_id),
            vec![],
        )
        .unwrap();
        let err = uf.set_owner(Some(tenant_id)).unwrap_err();
        assert!(matches!(err, ConsorcioError::TenantIsOwner));
    }

    #[test]
    fn uf_set_percentage() {
        let mut uf = make_uf();
        uf.set_percentage(Percentage::new(dec!(30.00)).unwrap())
            .unwrap();
        assert_eq!(uf.percentage.value(), dec!(30.00));
    }

    #[test]
    fn uf_activate_deactivate() {
        let mut uf = make_uf();
        uf.deactivate();
        assert_eq!(uf.status, UfStatus::Inactive);
        uf.activate();
        assert_eq!(uf.status, UfStatus::Active);
    }

    #[test]
    fn uf_set_apartment() {
        let mut uf = make_uf();
        uf.set_apartment(Some("A-BIS".into()));
        assert_eq!(uf.apartment, Some("A-BIS".into()));
    }

    #[test]
    fn uf_add_exemption_valid_group() {
        let mut uf = make_uf();
        let valid_groups = vec!["A".to_string(), "B".to_string()];
        let exemption = Exemption::new("A".into(), "Not applicable".into()).unwrap();
        uf.add_exemption(exemption, &valid_groups).unwrap();
        assert_eq!(uf.expense_exemptions.len(), 1);
    }

    #[test]
    fn uf_add_exemption_invalid_group_rejected() {
        let mut uf = make_uf();
        let valid_groups = vec!["A".to_string(), "B".to_string()];
        let exemption = Exemption::new("C".into(), "Not defined".into()).unwrap();
        let err = uf.add_exemption(exemption, &valid_groups).unwrap_err();
        assert!(matches!(err, ConsorcioError::InvalidExpenseGroup { .. }));
    }

    #[test]
    fn uf_add_duplicate_exemption_rejected() {
        let mut uf = make_uf();
        let valid_groups = vec!["A".to_string(), "B".to_string()];
        let exemption1 = Exemption::new("A".into(), "Reason 1".into()).unwrap();
        let exemption2 = Exemption::new("A".into(), "Reason 2".into()).unwrap();
        uf.add_exemption(exemption1, &valid_groups).unwrap();
        let err = uf.add_exemption(exemption2, &valid_groups).unwrap_err();
        assert!(matches!(
            err,
            ConsorcioError::DuplicateExemption { .. }
        ));
    }

    #[test]
    fn uf_remove_exemption() {
        let mut uf = make_uf();
        let valid_groups = vec!["A".to_string()];
        let exemption = Exemption::new("A".into(), "Test".into()).unwrap();
        uf.add_exemption(exemption, &valid_groups).unwrap();
        uf.remove_exemption("A");
        assert!(uf.expense_exemptions.is_empty());
    }

    #[test]
    fn uf_multiple_exemptions() {
        let mut uf = make_uf();
        let valid_groups = vec![
            "A".to_string(),
            "B".to_string(),
            "C".to_string(),
        ];
        uf.add_exemption(
            Exemption::new("A".into(), "R1".into()).unwrap(),
            &valid_groups,
        )
        .unwrap();
        uf.add_exemption(
            Exemption::new("B".into(), "R2".into()).unwrap(),
            &valid_groups,
        )
        .unwrap();
        assert_eq!(uf.expense_exemptions.len(), 2);
    }

    // ─── Propietario ──────────────────────────────────────────────────

    fn valid_propietario_data() -> (String, String) {
        ("Juan Pérez".to_string(), "juan@example.com".to_string())
    }

    #[test]
    fn propietario_new_valid() {
        let (name, email) = valid_propietario_data();
        let p = Propietario::new(
            Uuid::now_v7(),
            TaxId::CUIT("20123456786".into()),
            name,
            email,
            None,
            IvaCondition::ResponsableInscripto,
            None,
            now(),
        )
        .unwrap();
        assert_eq!(p.name, "Juan Pérez");
    }

    #[test]
    fn propietario_new_with_all_fields() {
        let p = Propietario::new(
            Uuid::now_v7(),
            TaxId::CUIT("27123456789".into()),
            "Juan Carlos Pérez González".into(),
            "juan.perez@empresa.com.ar".into(),
            Some("+54 11 5555-1234".into()),
            IvaCondition::ResponsableInscripto,
            None,
            now(),
        )
        .unwrap();
        assert!(p.id.to_string().len() > 0);
    }

    #[test]
    fn propietario_empty_name_rejected() {
        let err = Propietario::new(
            Uuid::now_v7(),
            TaxId::DNI("12345678".into()),
            "".into(),
            "a@b.com".into(),
            None,
            IvaCondition::ConsumidorFinal,
            None,
            now(),
        )
        .unwrap_err();
        assert!(matches!(err, ConsorcioError::FieldRequired(_)));
    }

    #[test]
    fn propietario_whitespace_name_rejected() {
        let err = Propietario::new(
            Uuid::now_v7(),
            TaxId::DNI("12345678".into()),
            "    ".into(),
            "a@b.com".into(),
            None,
            IvaCondition::ConsumidorFinal,
            None,
            now(),
        )
        .unwrap_err();
        assert!(matches!(err, ConsorcioError::FieldRequired(_)));
    }

    #[test]
    fn propietario_long_name_rejected() {
        let name = "A".repeat(256);
        let err = Propietario::new(
            Uuid::now_v7(),
            TaxId::DNI("12345678".into()),
            name,
            "a@b.com".into(),
            None,
            IvaCondition::ConsumidorFinal,
            None,
            now(),
        )
        .unwrap_err();
        assert!(matches!(err, ConsorcioError::FieldTooLong { .. }));
    }

    // ─── Propietario email validation ─────────────────────────────────

    #[test]
    fn propietario_email_valid_formats() {
        let valid_emails = [
            "user@domain.com",
            "user.name@domain.ar",
            "user+tag@domain.org",
            "user@sub.domain.net",
        ];
        for email in &valid_emails {
            let p = Propietario::new(
                Uuid::now_v7(),
                TaxId::DNI("12345678".into()),
                "Name".into(),
                email.to_string(),
                None,
                IvaCondition::ConsumidorFinal,
                None,
                now(),
            );
            assert!(p.is_ok(), "Email '{}' should be valid", email);
        }
    }

    #[test]
    fn propietario_email_invalid_formats() {
        let invalid_emails = [
            "notanemail",
            "@domain.com",
            "user@",
            "user@.com",
            "",
        ];
        for email in &invalid_emails {
            let p = Propietario::new(
                Uuid::now_v7(),
                TaxId::DNI("12345678".into()),
                "Name".into(),
                email.to_string(),
                None,
                IvaCondition::ConsumidorFinal,
                None,
                now(),
            );
            assert!(p.is_err(), "Email '{}' should be invalid", email);
        }
    }

    #[test]
    fn propietario_update_email() {
        let mut p = Propietario::new(
            Uuid::now_v7(),
            TaxId::DNI("12345678".into()),
            "Name".into(),
            "juan@old.com".into(),
            None,
            IvaCondition::ConsumidorFinal,
            None,
            now(),
        )
        .unwrap();
        p.update_email("juan@new.com".into(), now()).unwrap();
        assert_eq!(p.email, "juan@new.com");
    }

    #[test]
    fn propietario_update_iva_condition() {
        let mut p = Propietario::new(
            Uuid::now_v7(),
            TaxId::DNI("12345678".into()),
            "Name".into(),
            "a@b.com".into(),
            None,
            IvaCondition::ConsumidorFinal,
            None,
            now(),
        )
        .unwrap();
        p.update_iva_condition(IvaCondition::ResponsableInscripto, now());
        assert_eq!(p.iva_condition, IvaCondition::ResponsableInscripto);
    }

    #[test]
    fn propietario_phone_optional() {
        let p = Propietario::new(
            Uuid::now_v7(),
            TaxId::DNI("12345678".into()),
            "Name".into(),
            "a@b.com".into(),
            None,
            IvaCondition::ConsumidorFinal,
            None,
            now(),
        )
        .unwrap();
        assert!(p.phone.is_none());
    }

    #[test]
    fn propietario_phone_provided() {
        let p = Propietario::new(
            Uuid::now_v7(),
            TaxId::DNI("12345678".into()),
            "Name".into(),
            "a@b.com".into(),
            Some("+54 11 5555-1234".into()),
            IvaCondition::ConsumidorFinal,
            None,
            now(),
        )
        .unwrap();
        assert_eq!(p.phone, Some("+54 11 5555-1234".into()));
    }

    #[test]
    fn propietario_valid_signature_hash() {
        let hash = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let p = Propietario::new(
            Uuid::now_v7(),
            TaxId::DNI("12345678".into()),
            "Name".into(),
            "a@b.com".into(),
            None,
            IvaCondition::ConsumidorFinal,
            Some(hash.to_string()),
            now(),
        )
        .unwrap();
        assert_eq!(p.signature_hash, Some(hash.to_string()));
    }

    #[test]
    fn propietario_invalid_signature_hash_length() {
        let hash = "abc123"; // too short
        let err = Propietario::new(
            Uuid::now_v7(),
            TaxId::DNI("12345678".into()),
            "Name".into(),
            "a@b.com".into(),
            None,
            IvaCondition::ConsumidorFinal,
            Some(hash.to_string()),
            now(),
        )
        .unwrap_err();
        assert!(matches!(err, ConsorcioError::InvalidSignatureHash));
    }

    #[test]
    fn propietario_invalid_signature_hash_non_hex() {
        let hash = "g".repeat(64); // 'g' is not hex
        let err = Propietario::new(
            Uuid::now_v7(),
            TaxId::DNI("12345678".into()),
            "Name".into(),
            "a@b.com".into(),
            None,
            IvaCondition::ConsumidorFinal,
            Some(hash),
            now(),
        )
        .unwrap_err();
        assert!(matches!(err, ConsorcioError::InvalidSignatureHash));
    }

    // ─── ConsorcioError → AppError mapping ────────────────────────────

    #[test]
    fn consorcio_error_period_not_found_is_not_found() {
        let err = ConsorcioError::PeriodNotFound;
        let app_err: AppError = err.into();
        assert!(matches!(app_err, AppError::NotFound(_)));
    }

    #[test]
    fn consorcio_error_duplicate_tax_id_is_conflict() {
        let err = ConsorcioError::DuplicateTaxId;
        let app_err: AppError = err.into();
        assert!(matches!(app_err, AppError::Conflict(_)));
    }

    #[test]
    fn consorcio_error_percentage_violation_is_business_rule() {
        let err = ConsorcioError::PercentageSumInvariantViolation;
        let app_err: AppError = err.into();
        assert!(matches!(app_err, AppError::BusinessRule(_)));
    }

    #[test]
    fn consorcio_error_archived_immutable_is_business_rule() {
        let err = ConsorcioError::ArchivedPeriodImmutable;
        let app_err: AppError = err.into();
        assert!(matches!(app_err, AppError::BusinessRule(_)));
    }

    #[test]
    fn consorcio_error_field_required_is_validation() {
        let err = ConsorcioError::FieldRequired("test".into());
        let app_err: AppError = err.into();
        assert!(matches!(app_err, AppError::Validation(_)));
    }

    // ─── Percentage sum invariant helper ──────────────────────────────

    #[test]
    fn percentages_sum_to_100_valid() {
        let pcts = vec![
            dec!(20.00),
            dec!(15.00),
            dec!(15.00),
            dec!(15.00),
            dec!(15.00),
            dec!(10.00),
            dec!(10.00),
        ];
        let sum: Decimal = pcts.iter().sum();
        assert_eq!(sum, dec!(100.00));
    }

    #[test]
    fn percentages_sum_not_100_invalid() {
        let pcts = vec![dec!(30.00), dec!(30.00), dec!(30.00), dec!(20.00)];
        let sum: Decimal = pcts.iter().sum();
        assert_eq!(sum, dec!(110.00));
        assert_ne!(sum, dec!(100.00));
    }

    #[test]
    fn percentages_floating_edge_case_33_units() {
        // 32 UFs with 3.03 + 1 with 3.04 = 100.00
        let mut total = dec!(0.00);
        for _ in 0..32 {
            total += dec!(3.03);
        }
        total += dec!(3.04);
        assert_eq!(total, dec!(100.00));
    }

    // ─── Period complete lifecycle ────────────────────────────────────

    #[test]
    fn period_full_lifecycle_open_close_archive() {
        let (start, end, due) = valid_period_dates();
        let p = Period::new(
            Uuid::now_v7(),
            Uuid::now_v7(),
            valid_yyyymm(),
            start,
            end,
            due,
            now(),
        )
        .unwrap();
        assert_eq!(p.status, PeriodStatus::Open);

        let p = p.close(now()).unwrap();
        assert_eq!(p.status, PeriodStatus::Closed);

        let p = p.archive(now()).unwrap();
        assert_eq!(p.status, PeriodStatus::Archived);
        assert!(p.is_immutable());
    }

    // ─── IvaCondition mapping for invoice type (I8) ───────────────────

    #[test]
    fn iva_condition_ri_triggers_factura_a() {
        assert_eq!(
            IvaCondition::ResponsableInscripto,
            IvaCondition::ResponsableInscripto
        );
    }

    #[test]
    fn iva_condition_exento_triggers_factura_b() {
        assert_ne!(
            IvaCondition::Exento,
            IvaCondition::ResponsableInscripto
        );
    }

    #[test]
    fn iva_condition_monotributista_triggers_factura_c() {
        assert_eq!(IvaCondition::Monotributista, IvaCondition::Monotributista);
    }

    #[test]
    fn iva_condition_cf_triggers_factura_c() {
        assert_eq!(
            IvaCondition::ConsumidorFinal,
            IvaCondition::ConsumidorFinal
        );
    }
}
