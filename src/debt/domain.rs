use crate::shared::types::{EntityId, Money, Percentage, Timestamp, YYYYMM};
use async_trait::async_trait;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

// ─── Value Objects & Enums ───────────────────────────────────────────────────

/// How an expense is distributed across units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DistributionType {
    /// Distributed by unit's prorrateo percentage (default).
    Percentage,
    /// Split equally across all non-exempt units.
    Equal,
    /// Charged to specific unit(s) only.
    Individual,
}

impl Default for DistributionType {
    fn default() -> Self {
        Self::Percentage
    }
}

impl fmt::Display for DistributionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Percentage => write!(f, "PERCENTAGE"),
            Self::Equal => write!(f, "EQUAL"),
            Self::Individual => write!(f, "INDIVIDUAL"),
        }
    }
}

/// Lifecycle of a Liquidación.
///
/// State machine:
///   Draft ──► Issued ──► Settled
///   Draft ──► Cancelled
///   Issued ──► Cancelled
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LiquidacionStatus {
    Draft,
    Issued,
    Settled,
    Cancelled,
}

impl LiquidacionStatus {
    /// Whether the liquidación can be recalculated.
    pub fn can_recalculate(&self) -> bool {
        matches!(self, Self::Draft)
    }

    /// Whether the liquidación is in an active (non-terminal) state.
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Draft | Self::Issued)
    }

    /// Valid transitions from this status.
    pub fn can_transition_to(&self, target: Self) -> bool {
        match (self, target) {
            (Self::Draft, Self::Issued | Self::Cancelled) => true,
            (Self::Issued, Self::Settled | Self::Cancelled) => true,
            (Self::Settled, _) | (Self::Cancelled, _) => false,
            _ => false,
        }
    }
}

impl fmt::Display for LiquidacionStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Draft => write!(f, "DRAFT"),
            Self::Issued => write!(f, "ISSUED"),
            Self::Settled => write!(f, "SETTLED"),
            Self::Cancelled => write!(f, "CANCELLED"),
        }
    }
}

/// Status of a Certificado de Deuda.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CertStatus {
    Vigente,
    Vencido,
    Ejecutado,
}

impl CertStatus {
    pub fn is_vigente(&self) -> bool {
        matches!(self, Self::Vigente)
    }
}

impl fmt::Display for CertStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Vigente => write!(f, "VIGENTE"),
            Self::Vencido => write!(f, "VENCIDO"),
            Self::Ejecutado => write!(f, "EJECUTADO"),
        }
    }
}

// ─── Embedded Types ──────────────────────────────────────────────────────────

/// Allocation of one expense to one unit within a liquidación breakdown.
///
/// Per-unit unit_share = total_cost × (unit_percentage_applied / 100).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExpenseAllocation {
    pub expense_id: EntityId,
    pub expense_group: String,
    pub description: String,
    pub total_cost: Money,
    pub distribution_type: DistributionType,
    pub unit_percentage_applied: Percentage,
    pub unit_share: Money,
}

/// One period's debt contribution within a Certificado de Deuda breakdown.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PeriodBreakdownItem {
    pub period_code: YYYYMM,
    pub amount: Money,
}

// ─── Aggregate Root: Liquidacion ─────────────────────────────────────────────

/// The core financial document — one unit's debt calculation for a period.
///
/// Invariants (enforced at compile-time where possible):
///   I1 — total_unit_expenses = SUM(expenses_breakdown[].unit_share)
///   I5 — total_debt = previous_bal + total_unit_expenses + comp_int + pun_int + round_off
///   I6 — current_balance = total_debt - payments_applied
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Liquidacion {
    pub id: EntityId,
    pub consorcio_id: EntityId,
    pub period_code: YYYYMM,
    pub unit_id: EntityId,

    pub previous_balance: Money,
    pub expenses_breakdown: Vec<ExpenseAllocation>,
    pub total_unit_expenses: Money,
    pub compensatory_interest: Money,
    pub punitive_interest: Money,
    pub round_off: Money,         // ± small amount for rounding (signed)
    pub total_debt: Money,
    pub payments_applied: Money,
    pub current_balance: Money,

    pub liquidacion_number: String,
    pub qr_code: String,
    pub status: LiquidacionStatus,
    pub hash: String,
    pub version: u32,
    pub generated_at: Timestamp,
    pub issued_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub tombstone: bool,
}

impl Liquidacion {
    /// Whether this liquidación is still in DRAFT and can be recalculated.
    pub fn can_recalculate(&self) -> bool {
        self.status.can_recalculate()
    }

    /// Whether this liquidación is active (not SETTLED, not CANCELLED).
    pub fn is_active(&self) -> bool {
        self.status.is_active()
    }

    /// The raw total before rounding: previous_balance + expenses + interests
    /// (without round_off). Used for verification.
    pub fn raw_total(&self) -> Money {
        Money::ars(
            self.previous_balance.amount
                + self.total_unit_expenses.amount
                + self.punitive_interest.amount
                + self.compensatory_interest.amount,
        )
    }

    /// Validate that the total_debt invariant (I5) holds.
    pub fn validate_total_debt(&self) -> Result<(), DebtError> {
        let recomputed = Money::ars(
            self.previous_balance.amount
                + self.total_unit_expenses.amount
                + self.punitive_interest.amount
                + self.compensatory_interest.amount
                + self.round_off.amount,
        );
        if recomputed.amount != self.total_debt.amount {
            return Err(DebtError::InvariantViolation(
                "I5: total_debt != previous_balance + total_unit_expenses + interests + round_off".into(),
            ));
        }
        Ok(())
    }

    /// Validate that total_unit_expenses matches the sum of breakdown shares (I1).
    pub fn validate_expenses_breakdown_sum(&self) -> Result<(), DebtError> {
        let sum: Decimal = self
            .expenses_breakdown
            .iter()
            .map(|a| a.unit_share.amount)
            .sum();
        let rounded = sum.round_dp(2);
        if rounded != self.total_unit_expenses.amount {
            return Err(DebtError::InvariantViolation(format!(
                "I1: total_unit_expenses {} != sum of breakdown shares {}",
                self.total_unit_expenses.amount, rounded
            )));
        }
        Ok(())
    }

    /// Validate that current_balance = total_debt - payments_applied (I6).
    pub fn validate_current_balance(&self) -> Result<(), DebtError> {
        let computed = (self.total_debt.amount - self.payments_applied.amount).round_dp(2);
        if computed != self.current_balance.amount {
            return Err(DebtError::InvariantViolation(format!(
                "I6: current_balance {} != total_debt {} - payments_applied {}",
                self.current_balance.amount, self.total_debt.amount, self.payments_applied.amount
            )));
        }
        Ok(())
    }

    /// Transition to Issued. Only valid from Draft.
    pub fn issue(&mut self, now: Timestamp) -> Result<(), DebtError> {
        if !self.status.can_transition_to(LiquidacionStatus::Issued) {
            return Err(DebtError::InvalidStatusTransition {
                from: self.status,
                to: LiquidacionStatus::Issued,
            });
        }
        if self.qr_code.trim().is_empty() {
            return Err(DebtError::QrCodeRequired);
        }
        self.status = LiquidacionStatus::Issued;
        self.issued_at = Some(now);
        Ok(())
    }

    /// Transition to Settled. Only valid from Issued.
    pub fn settle(&mut self) -> Result<(), DebtError> {
        if !self.status.can_transition_to(LiquidacionStatus::Settled) {
            return Err(DebtError::InvalidStatusTransition {
                from: self.status,
                to: LiquidacionStatus::Settled,
            });
        }
        self.status = LiquidacionStatus::Settled;
        Ok(())
    }

    /// Transition to Cancelled. Valid from Draft or Issued.
    pub fn cancel(&mut self) -> Result<(), DebtError> {
        if !self.status.can_transition_to(LiquidacionStatus::Cancelled) {
            return Err(DebtError::InvalidStatusTransition {
                from: self.status,
                to: LiquidacionStatus::Cancelled,
            });
        }
        self.status = LiquidacionStatus::Cancelled;
        Ok(())
    }

    /// Bump version and recalculate the hash.
    pub fn bump_version(&mut self) {
        self.version += 1;
        self.hash = compute_hash(self);
    }
}

/// Compute a deterministic hash for a Liquidacion.
fn compute_hash(_l: &Liquidacion) -> String {
    // In production this would be a SHA-256 of serialized canonical JSON.
    // For the domain model we provide a placeholder.
    Uuid::new_v4().to_string()
}

// ─── Entity: InterestTable ───────────────────────────────────────────────────

/// Punitive interest rate applicable from a given period.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct InterestTable {
    pub id: EntityId,
    pub consorcio_id: EntityId,
    pub period_code: YYYYMM,
    pub annual_percentage: Percentage,
    pub created_at: Timestamp,
    pub created_by: EntityId,
}

impl InterestTable {
    /// Monthly interest rate = annual_percentage / 12.
    pub fn monthly_rate(&self) -> Decimal {
        self.annual_percentage.value() / dec!(12)
    }

    /// Compute punitive interest on a given principal.
    /// Punitive interest = principal × (monthly_rate / 100)
    /// Only applied when principal > 0 (I8).
    pub fn compute_interest(&self, principal: &Money) -> Money {
        if !principal.is_positive() {
            return Money::zero();
        }
        let monthly_rate = self.monthly_rate();
        let interest = principal.amount * monthly_rate / dec!(100);
        Money::ars(interest.round_dp(2))
    }
}

// ─── Entity: CompensatoryInterest ────────────────────────────────────────────

/// Per-unit compensatory interest for a specific period.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CompensatoryInterest {
    pub id: EntityId,
    pub consorcio_id: EntityId,
    pub period_code: YYYYMM,
    pub unit_id: EntityId,
    pub percentage: Percentage,
    pub description: String,
    pub comments: Option<String>,
    pub created_at: Timestamp,
    pub created_by: EntityId,
}

impl CompensatoryInterest {
    /// Compute compensatory interest on total_unit_expenses.
    /// I9: compensatory_interest = total_unit_expenses × (percentage / 100)
    pub fn compute_interest(&self, total_unit_expenses: &Money) -> Money {
        if self.percentage.value() == Decimal::ZERO {
            return Money::zero();
        }
        let interest = total_unit_expenses.amount * self.percentage.value() / dec!(100);
        Money::ars(interest.round_dp(2))
    }
}

// ─── Aggregate Root: CertificadoDeuda ────────────────────────────────────────

/// A debt certificate that can serve as an executive title (CCC Art. 2048 ¶4).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CertificadoDeuda {
    pub id: EntityId,
    pub consorcio_id: EntityId,
    pub unit_id: EntityId,
    pub total_debt: Money,
    pub period_breakdown: Vec<PeriodBreakdownItem>,
    pub issue_date: chrono::NaiveDate,
    pub expires_at: chrono::NaiveDate,
    pub administrator_signature: String,
    pub consejo_approval: Option<String>,
    pub status: CertStatus,
    pub is_executive_title: bool,
    pub consejo_required: bool,
    /// Source liquidación hashes for auditability.
    pub source_liquidacion_hashes: Vec<String>,
    /// Tamper-evidence hash of this certificado.
    pub hash: String,
}

impl CertificadoDeuda {
    /// Whether the certificado is still valid (not expired, not executed).
    pub fn is_vigente(&self) -> bool {
        self.status.is_vigente()
    }

    /// Whether this certificado is a legally enforceable executive title.
    /// I14: Requires administrator signature (and consejo approval if consejo exists).
    pub fn has_executive_title(&self) -> bool {
        self.is_executive_title
            && (!self.consejo_required || self.consejo_approval.is_some())
    }

    /// Compute the 3-business-day expiry deadline from a request date.
    /// Skips Saturdays and Sundays (CCC Art. 2067(l)).
    pub fn compute_expiry(request_date: chrono::NaiveDate) -> chrono::NaiveDate {
        let mut remaining = 3u8;
        let mut current = request_date;
        while remaining > 0 {
            current = current.succ_opt().unwrap_or(current);
            let weekday = current.format("%u").to_string().parse::<u8>().unwrap_or(0);
            if weekday != 6 && weekday != 7 {
                remaining -= 1;
            }
        }
        current
    }

    /// Check if the certificado has expired (past expires_at).
    pub fn check_expiry(&mut self, today: chrono::NaiveDate) {
        if self.status == CertStatus::Vigente && today > self.expires_at {
            self.status = CertStatus::Vencido;
        }
    }

    /// Mark the certificado as executed (when presented for judicial enforcement).
    pub fn execute(&mut self) -> Result<(), DebtError> {
        if !self.has_executive_title() {
            return Err(DebtError::NotExecutiveTitle);
        }
        if self.status != CertStatus::Vigente {
            return Err(DebtError::InvalidCertStatus {
                current: self.status,
                message: "Only VIGENTE certificados can be executed".into(),
            });
        }
        self.status = CertStatus::Ejecutado;
        Ok(())
    }
}

// ─── Domain Events ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type")]
pub enum DebtEvent {
    LiquidacionCalculated {
        liquidacion_id: EntityId,
        period_code: YYYYMM,
        unit_id: EntityId,
        total_debt: Money,
        current_balance: Money,
    },
    LiquidacionIssued {
        liquidacion_id: EntityId,
    },
    LiquidacionCancelled {
        liquidacion_id: EntityId,
    },
    LiquidacionSettled {
        liquidacion_id: EntityId,
    },
    CertificadoDeudaGenerated {
        cert_id: EntityId,
        unit_id: EntityId,
        total_debt: Money,
    },
    InterestRateSet {
        consorcio_id: EntityId,
        period_code: YYYYMM,
        annual_percentage: Percentage,
    },
    InterestRateUpdated {
        consorcio_id: EntityId,
        period_code: YYYYMM,
        annual_percentage: Percentage,
    },
    CompensationSet {
        consorcio_id: EntityId,
        period_code: YYYYMM,
        unit_id: EntityId,
        percentage: Percentage,
    },
    CompensationUpdated {
        consorcio_id: EntityId,
        period_code: YYYYMM,
        unit_id: EntityId,
        percentage: Percentage,
    },
}

// ─── Error Type ──────────────────────────────────────────────────────────────

#[derive(Debug, thiserror::Error)]
pub enum DebtError {
    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Invariant violation: {0}")]
    InvariantViolation(String),

    #[error("Invalid status transition from {from} to {to}")]
    InvalidStatusTransition {
        from: LiquidacionStatus,
        to: LiquidacionStatus,
    },

    #[error("Liquidación already issued and immutable")]
    LiquidacionImmutable,

    #[error("Cannot issue a cancelled liquidación")]
    LiquidacionCancelled,

    #[error("Settled liquidación cannot be modified")]
    LiquidacionSettled,

    #[error("Liquidación is not in DRAFT status; cannot recalculate")]
    LiquidacionNotDraft,

    #[error("Previous balance not found for unit {unit_id} period {period_code}")]
    PreviousBalanceNotFound {
        unit_id: EntityId,
        period_code: YYYYMM,
    },

    #[error("Interest table not found for consorcio {consorcio_id} period {period_code}")]
    InterestTableNotFound {
        consorcio_id: EntityId,
        period_code: YYYYMM,
    },

    #[error("Round-off exceeds limit: round_off={round_off}, limit={limit}")]
    RoundOffExceedsLimit { round_off: Money, limit: Money },

    #[error("Percentage sum for group {group:?} is {sum}, must be 100")]
    GroupPercentageInvalidSum { group: String, sum: Decimal },

    #[error("Unit has no outstanding debt")]
    NoOutstandingDebt,

    #[error("Unit is in credit — no debt to certify")]
    UnitInCredit,

    #[error("Certificado is not an executive title — requires administrator signature")]
    NotExecutiveTitle,

    #[error("Invalid certificado status: {message} (current: {current})")]
    InvalidCertStatus {
        current: CertStatus,
        message: String,
    },

    #[error("Certificate exceeded 3-business-day issuance deadline")]
    CertificateExpired,

    #[error("Cannot modify signed/issued certificado")]
    CertificadoImmutable,

    #[error("QR code is required for liquidación issuance (DI-1146/24)")]
    QrCodeRequired,

    #[error("Database error: {0}")]
    Database(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

impl From<DebtError> for crate::shared::error::AppError {
    fn from(e: DebtError) -> Self {
        match &e {
            DebtError::NotFound(msg) => Self::NotFound(msg.clone()),
            DebtError::Validation(msg) => Self::Validation(msg.clone()),
            DebtError::InvariantViolation(msg) => Self::BusinessRule(msg.clone()),
            DebtError::InvalidStatusTransition { from, to } => {
                Self::BusinessRule(format!("Invalid transition {from} -> {to}"))
            }
            DebtError::LiquidacionImmutable => {
                Self::BusinessRule("Liquidación already issued and immutable".into())
            }
            DebtError::LiquidacionCancelled => {
                Self::BusinessRule("Cannot issue a cancelled liquidación".into())
            }
            DebtError::LiquidacionSettled => {
                Self::BusinessRule("Settled liquidación cannot be modified".into())
            }
            DebtError::LiquidacionNotDraft => {
                Self::BusinessRule("Liquidación is not in DRAFT status".into())
            }
            DebtError::PreviousBalanceNotFound { .. } => {
                Self::NotFound(e.to_string())
            }
            DebtError::InterestTableNotFound { .. } => {
                Self::NotFound(e.to_string())
            }
            DebtError::RoundOffExceedsLimit { .. } => {
                Self::Validation(e.to_string())
            }
            DebtError::GroupPercentageInvalidSum { .. } => {
                Self::Validation(e.to_string())
            }
            DebtError::NoOutstandingDebt => {
                Self::BusinessRule("Unit has no outstanding debt".into())
            }
            DebtError::UnitInCredit => {
                Self::BusinessRule("Unit is in credit — no debt to certify".into())
            }
            DebtError::NotExecutiveTitle => {
                Self::BusinessRule("Certificado is not an executive title".into())
            }
            DebtError::InvalidCertStatus { message, .. } => {
                Self::BusinessRule(message.clone())
            }
            DebtError::CertificateExpired => {
                Self::BusinessRule("Certificate expired".into())
            }
            DebtError::CertificadoImmutable => {
                Self::BusinessRule("Cannot modify signed certificado".into())
            }
            DebtError::QrCodeRequired => {
                Self::Validation("QR code is required for liquidación issuance (DI-1146/24)".into())
            }
            DebtError::Database(msg) => Self::Internal(format!("Database error: {msg}")),
            DebtError::Internal(msg) => Self::Internal(msg.clone()),
        }
    }
}

// ─── Repository Traits ───────────────────────────────────────────────────────

/// Repository for Liquidacion aggregate.
#[async_trait]
pub trait LiquidacionRepository: Send + Sync {
    /// Find a liquidación by its ID.
    async fn find_by_id(&self, id: EntityId) -> Result<Option<Liquidacion>, DebtError>;

    /// Find liquidaciones for a consorcio, optionally filtered by period and unit.
    async fn find_by_consorcio(
        &self,
        consorcio_id: EntityId,
        period_code: Option<&YYYYMM>,
        unit_id: Option<EntityId>,
        status: Option<LiquidacionStatus>,
    ) -> Result<Vec<Liquidacion>, DebtError>;

    /// Find the previous balance for a unit before a given period.
    /// I17/I18: cascade — searches for the latest ISSUED liquidación for this unit
    /// whose period < given period_code.
    async fn find_previous_balance(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
        before_period: &YYYYMM,
    ) -> Result<Option<Money>, DebtError>;

    /// Find liquidaciones by period and unit (unique). Used for idempotent recalculation.
    async fn find_by_period_and_unit(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
        unit_id: EntityId,
    ) -> Result<Option<Liquidacion>, DebtError>;

    /// List all liquidaciones for a consorcio for a given period.
    async fn find_by_period(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<Vec<Liquidacion>, DebtError>;

    /// Upsert (insert or append new version) of a liquidación.
    /// Returns the saved liquidación with updated version and hash.
    async fn save(&self, liquidacion: &Liquidacion) -> Result<Liquidacion, DebtError>;
}

/// Repository for InterestTable.
#[async_trait]
pub trait InterestTableRepository: Send + Sync {
    async fn find_by_id(&self, id: EntityId) -> Result<Option<InterestTable>, DebtError>;

    async fn find_by_consorcio_and_period(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<Option<InterestTable>, DebtError>;

    /// Get the effective interest rate for a consorcio at a given period.
    /// Returns the most recent rate that is <= period_code.
    async fn find_effective_rate(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<Option<InterestTable>, DebtError>;

    async fn list_by_consorcio(
        &self,
        consorcio_id: EntityId,
    ) -> Result<Vec<InterestTable>, DebtError>;

    async fn save(&self, table: &InterestTable) -> Result<InterestTable, DebtError>;
}

/// Repository for CompensatoryInterest.
#[async_trait]
pub trait CompensatoryInterestRepository: Send + Sync {
    async fn find_by_id(&self, id: EntityId) -> Result<Option<CompensatoryInterest>, DebtError>;

    async fn find_by_unit_and_period(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<Option<CompensatoryInterest>, DebtError>;

    async fn find_by_consorcio_and_period(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<Vec<CompensatoryInterest>, DebtError>;

    async fn save(&self, comp: &CompensatoryInterest) -> Result<CompensatoryInterest, DebtError>;
}

/// Repository for CertificadoDeuda.
#[async_trait]
pub trait CertificadoDeudaRepository: Send + Sync {
    async fn find_by_id(&self, id: EntityId) -> Result<Option<CertificadoDeuda>, DebtError>;

    async fn find_by_unit(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
    ) -> Result<Vec<CertificadoDeuda>, DebtError>;

    /// Find the latest VIGENTE certificado for a unit (if any).
    async fn find_latest_vigente(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
    ) -> Result<Option<CertificadoDeuda>, DebtError>;

    async fn save(&self, cert: &CertificadoDeuda) -> Result<CertificadoDeuda, DebtError>;
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

/// Calculate round-off for a raw decimal amount to achieve whole cents (2 dp).
/// round_off = rounded(raw_amount, 2) - raw_amount
/// Must be within ±limit.
pub fn compute_round_off(raw_amount: Decimal, limit: &Money) -> Result<Money, DebtError> {
    let rounded = raw_amount.round_dp(2);
    let round_off = rounded - raw_amount;
    let round_off_money = Money::ars(round_off);
    if round_off.abs() > limit.amount {
        return Err(DebtError::RoundOffExceedsLimit {
            round_off: round_off_money,
            limit: limit.clone(),
        });
    }
    Ok(round_off_money)
}

/// Compute the total debt from its components including round-off.
/// I5: total_debt = previous_balance + total_unit_expenses + punitive_interest + compensatory_interest + round_off
pub fn compute_total_debt(
    previous_balance: &Money,
    total_unit_expenses: &Money,
    punitive_interest: &Money,
    compensatory_interest: &Money,
    round_off_limit: &Money,
) -> Result<(Money, Money), DebtError> {
    let raw_amount = previous_balance.amount
        + total_unit_expenses.amount
        + punitive_interest.amount
        + compensatory_interest.amount;
    let round_off = compute_round_off(raw_amount, round_off_limit)?;
    let total_debt = Money::ars(raw_amount + round_off.amount);
    Ok((total_debt, round_off))
}

/// I6: current_balance = total_debt - payments_applied
pub fn compute_current_balance(total_debt: &Money, payments_applied: &Money) -> Money {
    Money::ars(total_debt.amount - payments_applied.amount)
}

/// Compute unit_share for a percentage-based distribution (I3).
/// unit_share = total_cost × (unit_percentage / 100)
pub fn compute_percentage_share(
    total_cost: &Money,
    unit_percentage: &Percentage,
) -> Money {
    let share = total_cost.amount * unit_percentage.value() / dec!(100);
    Money::ars(share.round_dp(2))
}

/// Compute unit_share for equal distribution across N non-exempt units.
pub fn compute_equal_share(total_cost: &Money, num_units: u32) -> Money {
    if num_units == 0 {
        return Money::zero();
    }
    let share = total_cost.amount / Decimal::from(num_units);
    Money::ars(share.round_dp(2))
}

/// Compute the normalized percentage for a unit within a group,
/// considering exemptions. Returns the effective percentage factor (0.0-1.0)
/// that should be applied. If all units are exempt, returns 0.
pub fn effective_percentage_factor(
    unit_percentage: Decimal,
    total_non_exempt_percentage: Decimal,
) -> Decimal {
    if total_non_exempt_percentage == Decimal::ZERO {
        Decimal::ZERO
    } else {
        unit_percentage / total_non_exempt_percentage
    }
}

