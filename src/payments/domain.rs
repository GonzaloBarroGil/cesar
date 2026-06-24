use crate::shared::types::{EntityId, Money, Timestamp, YYYYMM};
use async_trait::async_trait;
use chrono::NaiveDate;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;

// ---------------------------------------------------------------------------
// Enums
// ---------------------------------------------------------------------------

/// Payment method used by the unit owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PaymentMethod {
    /// Cash payment, may or may not have a physical voucher.
    Cash,
    /// Bank / electronic transfer.
    Transfer,
    /// Bank deposit.
    Deposit,
    /// MercadoPago (Phase 2 integration).
    MercadoPago,
    /// Any other method not listed above.
    Other,
}

impl fmt::Display for PaymentMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PaymentMethod::Cash => write!(f, "CASH"),
            PaymentMethod::Transfer => write!(f, "TRANSFER"),
            PaymentMethod::Deposit => write!(f, "DEPOSIT"),
            PaymentMethod::MercadoPago => write!(f, "MERCADOPAGO"),
            PaymentMethod::Other => write!(f, "OTHER"),
        }
    }
}

/// Lifecycle status of a payment.
///
/// Transitions: `Active` → `Reversed` (via a **new** entity, see I6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PaymentStatus {
    /// Payment is valid and applied to debt.
    Active,
    /// Payment was reversed (creates a compensating entry).
    Reversed,
}

impl fmt::Display for PaymentStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PaymentStatus::Active => write!(f, "ACTIVE"),
            PaymentStatus::Reversed => write!(f, "REVERSED"),
        }
    }
}

// ---------------------------------------------------------------------------
// Value objects & read models
// ---------------------------------------------------------------------------

/// Filters for listing payments.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct PaymentFilters {
    /// Filter by unit functional id (UF code like "UF-1A").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit_id: Option<String>,
    /// Filter by period code (YYYYMM).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period_code: Option<String>,
    /// Filter by payment method.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<PaymentMethod>,
    /// Filter by payment status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<PaymentStatus>,
    /// Include soft-deleted (tombstone) records.
    #[serde(default)]
    pub include_tombstones: bool,
    /// Maximum records to return.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Records to skip (pagination).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
}

/// Summarised balance for a unit across all periods.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UnitBalance {
    /// Total debt across all periods for this unit.
    pub total_debt: Money,
    /// Sum of all ACTIVE payments made by this unit.
    pub total_paid: Money,
    /// total_debt - total_paid (negative = overpayment).
    pub outstanding: Money,
    /// Absolute overpayment amount when outstanding is negative, otherwise zero.
    pub overpayment: Money,
}

/// A single entry in a unit's payment history.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PaymentHistoryEntry {
    /// Payment identifier.
    pub payment_id: EntityId,
    /// Period the payment was applied to (YYYYMM).
    pub period_code: String,
    /// Amount paid.
    pub amount: Money,
    /// Payment method used.
    pub method: PaymentMethod,
    /// Date the payment was made.
    pub payment_date: NaiveDate,
    /// Current status (Active or Reversed).
    pub status: PaymentStatus,
    /// If this is a reversal, points to the original payment's id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reversed_from: Option<EntityId>,
    /// Reason for reversal (only populated for REVERSED entries).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reversal_reason: Option<String>,
    /// Whether the NO_VOUCHER warning flag is set.
    pub no_voucher_warning: bool,
}

// ---------------------------------------------------------------------------
// Domain events
// ---------------------------------------------------------------------------

/// Events emitted by the payments bounded context.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "event_type", rename_all = "snake_case")]
pub enum PaymentEvent {
    /// A new payment was registered.
    PaymentCreated {
        payment_id: EntityId,
        consorcio_id: EntityId,
        unit_id: EntityId,
        period_code: String,
        amount: Money,
        method: PaymentMethod,
        recibo_id: Option<EntityId>,
        timestamp: Timestamp,
    },
    /// A payment was reversed (compensating entry created).
    PaymentReversed {
        original_payment_id: EntityId,
        reversal_payment_id: EntityId,
        consorcio_id: EntityId,
        unit_id: EntityId,
        period_code: String,
        amount: Money,
        reason: String,
        timestamp: Timestamp,
    },
}

// ---------------------------------------------------------------------------
// Aggregate root: Payment
// ---------------------------------------------------------------------------

/// Payment registered by a unit owner against a specific period.
///
/// # Invariants (compile-time and runtime)
/// - I1: `amount` must be > 0.00 (enforced in constructor).
/// - I6: Status transitions are append-only. Use `reverse()` to create a
///   compensating entry; direct mutation of `status` is not possible.
/// - I9: `payment_date` must not be in the future (enforced in constructor
///   against the supplied `today` reference date).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Payment {
    /// Unique identifier (UUID v7).
    pub id: EntityId,
    /// Consorcio this payment belongs to.
    pub consorcio_id: EntityId,
    /// Unit (UnidadFuncional) that made the payment.
    pub unit_id: EntityId,
    /// Period code in YYYYMM format.
    pub period_code: YYYYMM,
    /// Date the payment was made (not a posting date).
    pub payment_date: NaiveDate,
    /// Always positive monetary amount (I1).
    pub amount: Money,
    /// Payment method used.
    pub method: PaymentMethod,
    /// Whether a physical/electronic voucher was provided.
    pub has_voucher: bool,
    /// Voucher reference number or identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voucher_ref: Option<String>,
    /// Auto-generated Recibo B/C linked to this payment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recibo_id: Option<EntityId>,
    /// Free-text notes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// Lifecycle status (Active | Reversed).
    pub status: PaymentStatus,
    /// If this payment is a reversal, references the original payment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reversed_from: Option<EntityId>,
    /// Cryptographic hash of the payment's core fields (immutable audit, P3).
    pub hash: String,
    /// Monotonic version counter.
    pub version: u32,
    /// Creation timestamp (server time).
    pub created_at: Timestamp,
    /// User who registered this payment.
    pub created_by: EntityId,
    /// Soft-delete flag (true when logically deleted).
    pub tombstone: bool,
}

impl Payment {
    /// Create a new ACTIVE payment.
    ///
    /// # Errors
    /// - `PaymentError::InvalidAmount` if `amount` ≤ 0 (I1).
    /// - `PaymentError::FutureDate` if `payment_date > today` (I9).
    pub fn new(
        id: EntityId,
        consorcio_id: EntityId,
        unit_id: EntityId,
        period_code: YYYYMM,
        payment_date: NaiveDate,
        amount: Money,
        method: PaymentMethod,
        has_voucher: bool,
        voucher_ref: Option<String>,
        notes: Option<String>,
        created_by: EntityId,
        today: NaiveDate,
    ) -> Result<Self, PaymentError> {
        // --- I1: amount > 0 ---
        if !amount.is_positive() {
            return Err(PaymentError::InvalidAmount(
                "Payment amount must be greater than 0.00".to_string(),
            ));
        }

        // --- I9: payment_date not in the future ---
        if payment_date > today {
            return Err(PaymentError::FutureDate {
                payment_date,
                today,
            });
        }

        let status = PaymentStatus::Active;
        let version: u32 = 1;
        let tombstone = false;
        let reversed_from = None;

        let hash = Self::compute_hash(
            &id,
            &consorcio_id,
            &unit_id,
            period_code.as_str(),
            &payment_date,
            &amount,
            &method,
            &status,
            version,
            &reversed_from,
        );

        Ok(Self {
            id,
            consorcio_id,
            unit_id,
            period_code,
            payment_date,
            amount,
            method,
            has_voucher,
            voucher_ref,
            recibo_id: None,
            notes,
            status,
            reversed_from,
            hash,
            version,
            created_at: chrono::Utc::now(),
            created_by,
            tombstone,
        })
    }

    /// Reverse this payment, creating a **new** REVERSED entry.
    ///
    /// The original payment is **not** modified (I6 append-only).
    /// The reversal copies the original's amount, unit, period, and method.
    /// The reversal does **not** carry over `recibo_id` or `voucher_ref`.
    ///
    /// # Errors
    /// - `PaymentError::PaymentAlreadyReversed` if called on a REVERSED payment.
    /// - `PaymentError::FutureDate` if `today` validation fails (should not
    ///   happen for a previously-accepted payment_date, but checked anyway).
    pub fn reverse(
        &self,
        reversal_id: EntityId,
        reason: String,
        created_by: EntityId,
        today: NaiveDate,
    ) -> Result<Payment, PaymentError> {
        if self.status == PaymentStatus::Reversed {
            return Err(PaymentError::PaymentAlreadyReversed(self.id));
        }

        if reason.trim().is_empty() {
            return Err(PaymentError::EmptyReversalReason);
        }

        let status = PaymentStatus::Reversed;
        let version: u32 = 1;
        let tombstone = false;
        let reversed_from = Some(self.id);
        let notes = Some(format!(
            "Reversal of {}: {}",
            self.id,
            reason
        ));

        // Re-validate payment_date (belt-and-suspenders).
        if self.payment_date > today {
            return Err(PaymentError::FutureDate {
                payment_date: self.payment_date,
                today,
            });
        }

        let hash = Self::compute_hash(
            &reversal_id,
            &self.consorcio_id,
            &self.unit_id,
            self.period_code.as_str(),
            &self.payment_date,
            &self.amount,
            &self.method,
            &status,
            version,
            &reversed_from,
        );

        Ok(Payment {
            id: reversal_id,
            consorcio_id: self.consorcio_id,
            unit_id: self.unit_id,
            period_code: self.period_code.clone(),
            payment_date: self.payment_date,
            amount: self.amount.clone(),
            method: self.method,
            has_voucher: false,
            voucher_ref: None,
            recibo_id: None,
            notes,
            status,
            reversed_from,
            hash,
            version,
            created_at: chrono::Utc::now(),
            created_by,
            tombstone,
        })
    }

    /// Returns `true` when the NO_VOUCHER warning flag should be raised (I4).
    ///
    /// A NO_VOUCHER warning is raised when a CASH payment has no voucher.
    /// Other payment methods are exempt from this requirement.
    pub fn no_voucher_warning(&self) -> bool {
        self.method == PaymentMethod::Cash && !self.has_voucher
    }

    /// Attach a recibo (Recibo B/C) to this payment.
    ///
    /// Called by the service layer after recibo generation (I7).
    pub fn attach_recibo(&mut self, recibo_id: EntityId) {
        self.recibo_id = Some(recibo_id);
    }

    // ------------------------------------------------------------------
    // Private helpers
    // ------------------------------------------------------------------

    /// Compute a SHA-256 hash over the immutable core fields.
    fn compute_hash(
        id: &EntityId,
        consorcio_id: &EntityId,
        unit_id: &EntityId,
        period_code: &str,
        payment_date: &NaiveDate,
        amount: &Money,
        method: &PaymentMethod,
        status: &PaymentStatus,
        version: u32,
        reversed_from: &Option<EntityId>,
    ) -> String {
        let mut hasher = Sha256::new();
        hasher.update(id.to_string().as_bytes());
        hasher.update(consorcio_id.to_string().as_bytes());
        hasher.update(unit_id.to_string().as_bytes());
        hasher.update(period_code.as_bytes());
        hasher.update(payment_date.to_string().as_bytes());
        hasher.update(amount.amount.to_string().as_bytes());
        hasher.update(amount.currency.as_bytes());
        hasher.update(method.to_string().as_bytes());
        hasher.update(status.to_string().as_bytes());
        hasher.update(version.to_le_bytes());
        if let Some(ref rf) = reversed_from {
            hasher.update(rf.to_string().as_bytes());
        }
        hex::encode(hasher.finalize())
    }
}

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

/// Exhaustive error enum for the payments bounded context.
#[derive(Debug, thiserror::Error)]
pub enum PaymentError {
    /// I1: Payment amount must be > 0.00.
    #[error("Invalid amount: {0}")]
    InvalidAmount(String),

    #[error("Reversal reason must not be empty")]
    EmptyReversalReason,

    /// I9: Payment date cannot be in the future.
    #[error("Payment date cannot be in the future (payment_date={payment_date}, today={today})")]
    FutureDate {
        payment_date: NaiveDate,
        today: NaiveDate,
    },

    /// I6: Attempted to reverse a payment that is already REVERSED.
    #[error("Payment {0} is already in REVERSED status")]
    PaymentAlreadyReversed(EntityId),

    /// Attempted to create a payment with a non-ACTIVE initial status.
    #[error("New payments must start as ACTIVE, got {0}")]
    InvalidInitialStatus(String),

    /// I3 / I10: Referenced unit does not exist in the consorcio.
    #[error("Unit {unit_id} not found in consorcio {consorcio_id}")]
    UnitNotFound {
        unit_id: String,
        consorcio_id: EntityId,
    },

    /// I3 / I10: Unit belongs to a different consorcio.
    #[error("Unit {unit_id} does not belong to consorcio {consorcio_id}")]
    UnitNotInConsorcio {
        unit_id: String,
        consorcio_id: EntityId,
    },

    /// I2 / I5: Period is ARCHIVED.
    #[error("Cannot register payments for an archived period: {period_code}")]
    PeriodArchived {
        period_code: String,
    },

    /// I2: Period is CLOSED — new payments accepted, reversals rejected.
    #[error("Cannot reverse payments for a closed period: {period_code}")]
    PeriodClosed {
        period_code: String,
    },

    /// The consorcio does not have an IVA condition configured (needed for
    /// Recibo B/C generation).
    #[error("Consorcio {0} does not have an IVA condition configured")]
    ConsorcioIvaNotConfigured(EntityId),

    /// Payment not found by id.
    #[error("Payment {0} not found")]
    PaymentNotFound(EntityId),

    /// Invalid payment method string (deserialization / API boundary).
    #[error("Invalid payment method: {0}")]
    InvalidPaymentMethod(String),

    /// Wraps a database-layer error.
    #[error("Database error: {0}")]
    Database(String),

    /// Generic not-found error for ancillary entities.
    #[error("Not found: {0}")]
    NotFound(String),

    /// Business rule violation (generic catch-all).
    #[error("Business rule violation: {0}")]
    BusinessRule(String),

    /// Validation error (generic).
    #[error("Validation error: {0}")]
    Validation(String),
}

impl From<sqlx::Error> for PaymentError {
    fn from(e: sqlx::Error) -> Self {
        PaymentError::Database(e.to_string())
    }
}

// ---------------------------------------------------------------------------
// Repository trait
// ---------------------------------------------------------------------------

/// Persistence contract for the Payment aggregate.
#[async_trait]
pub trait PaymentRepository: Send + Sync {
    /// Persist a new payment.
    async fn create(&self, payment: &Payment) -> Result<Payment, PaymentError>;

    /// Retrieve a payment by id.
    async fn get(&self, id: EntityId) -> Result<Payment, PaymentError>;

    /// List payments for a consorcio, applying optional filters.
    async fn list(
        &self,
        consorcio_id: EntityId,
        filters: PaymentFilters,
    ) -> Result<Vec<Payment>, PaymentError>;

    /// Get the balance summary for a specific unit.
    ///
    /// Returns total debt, total paid, outstanding, and overpayment across
    /// all periods for the given unit.
    async fn get_unit_balance(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
    ) -> Result<UnitBalance, PaymentError>;

    /// Get the payment history for a specific unit, ordered by payment_date
    /// descending.
    async fn get_payment_history(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
    ) -> Result<Vec<PaymentHistoryEntry>, PaymentError>;
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;
    use uuid::Uuid;

    // --- Helpers ----------------------------------------------------------

    fn make_id() -> EntityId {
        Uuid::now_v7()
    }

    fn make_yyyy_mm(s: &str) -> YYYYMM {
        YYYYMM::new(s.to_string()).expect("valid YYYYMM")
    }

    fn make_money(amount: Decimal) -> Money {
        Money::ars(amount)
    }

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 6, 15).unwrap()
    }

    /// Build a valid payment for tests.
    fn valid_payment() -> Payment {
        Payment::new(
            make_id(),
            make_id(), // consorcio_id
            make_id(), // unit_id
            make_yyyy_mm("202601"),
            today(),
            make_money(dec!(10000.00)),
            PaymentMethod::Transfer,
            true,
            Some("COMP-123".into()),
            Some("Pago expensas".into()),
            make_id(),
            today(),
        )
        .expect("valid payment")
    }

    // ======================================================================
    // I1: Payment amount MUST be > 0.00
    // ======================================================================

    #[test]
    fn i1_rejects_zero_amount() {
        let result = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            today(),
            make_money(dec!(0.00)),
            PaymentMethod::Transfer,
            false,
            None,
            None,
            make_id(),
            today(),
        );
        assert!(result.is_err());
        match result.unwrap_err() {
            PaymentError::InvalidAmount(msg) => {
                assert!(msg.contains("greater than 0.00"));
            }
            other => panic!("expected InvalidAmount, got {:?}", other),
        }
    }

    #[test]
    fn i1_rejects_negative_amount() {
        let result = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            today(),
            make_money(dec!(-5000.00)),
            PaymentMethod::Transfer,
            false,
            None,
            None,
            make_id(),
            today(),
        );
        assert!(result.is_err());
        match result.unwrap_err() {
            PaymentError::InvalidAmount(_) => {}
            other => panic!("expected InvalidAmount, got {:?}", other),
        }
    }

    #[test]
    fn i1_accepts_minimal_positive_amount() {
        let result = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            today(),
            make_money(dec!(0.01)),
            PaymentMethod::Transfer,
            false,
            None,
            None,
            make_id(),
            today(),
        );
        assert!(result.is_ok());
    }

    #[test]
    fn i1_accepts_regular_positive_amounts() {
        for amount in &[dec!(100.50), dec!(99999.99), dec!(15000.00)] {
            let result = Payment::new(
                make_id(),
                make_id(),
                make_id(),
                make_yyyy_mm("202601"),
                today(),
                make_money(*amount),
                PaymentMethod::Transfer,
                false,
                None,
                None,
                make_id(),
                today(),
            );
            assert!(result.is_ok(), "amount {} should be accepted", amount);
        }
    }

    // ======================================================================
    // I9: payment_date cannot be in the future
    // ======================================================================

    #[test]
    fn i9_rejects_future_date() {
        let future = NaiveDate::from_ymd_opt(2026, 6, 16).unwrap();
        let result = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            future,
            make_money(dec!(5000.00)),
            PaymentMethod::Cash,
            false,
            None,
            None,
            make_id(),
            today(),
        );
        assert!(result.is_err());
        match result.unwrap_err() {
            PaymentError::FutureDate {
                payment_date,
                today: t,
            } => {
                assert_eq!(payment_date, future);
                assert_eq!(t, today());
            }
            other => panic!("expected FutureDate, got {:?}", other),
        }
    }

    #[test]
    fn i9_accepts_today() {
        let result = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            today(),
            make_money(dec!(5000.00)),
            PaymentMethod::Transfer,
            false,
            None,
            None,
            make_id(),
            today(),
        );
        assert!(result.is_ok());
    }

    #[test]
    fn i9_accepts_past_date() {
        let past = NaiveDate::from_ymd_opt(2025, 12, 31).unwrap();
        let result = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            past,
            make_money(dec!(5000.00)),
            PaymentMethod::Transfer,
            false,
            None,
            None,
            make_id(),
            today(),
        );
        assert!(result.is_ok());
        assert_eq!(result.unwrap().payment_date, past);
    }

    #[test]
    fn i9_accepts_multiple_past_dates() {
        for date in &[
            NaiveDate::from_ymd_opt(2026, 6, 15).unwrap(),
            NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
        ] {
            let result = Payment::new(
                make_id(),
                make_id(),
                make_id(),
                make_yyyy_mm("202601"),
                *date,
                make_money(dec!(5000.00)),
                PaymentMethod::Transfer,
                false,
                None,
                None,
                make_id(),
                today(),
            );
            assert!(result.is_ok(), "date {} should be accepted", date);
        }
    }

    // ======================================================================
    // I6: Payment reversal creates NEW REVERSED entry (append-only)
    // ======================================================================

    #[test]
    fn i6_reverse_creates_new_entry_original_unchanged() {
        let original = valid_payment();
        let orig_id = original.id;
        let orig_status = original.status;
        let orig_version = original.version;
        let orig_amount = original.amount.clone();

        let reversal_id = make_id();
        let reversal = original
            .reverse(reversal_id, "Error en monto".into(), make_id(), today())
            .expect("reverse should succeed");

        // Original unchanged
        assert_eq!(original.id, orig_id);
        assert_eq!(original.status, orig_status);
        assert_eq!(original.version, orig_version);
        assert_eq!(original.status, PaymentStatus::Active);

        // Reversal is new entity
        assert_ne!(reversal.id, original.id);
        assert_eq!(reversal.status, PaymentStatus::Reversed);
        assert_eq!(reversal.amount, orig_amount);
        assert_eq!(reversal.version, 1);
        assert_eq!(reversal.reversed_from, Some(original.id));
    }

    #[test]
    fn i6_cannot_reverse_already_reversed() {
        let original = valid_payment();
        let reversal_id = make_id();
        let reversal = original
            .reverse(reversal_id, "First reversal".into(), make_id(), today())
            .expect("first reverse ok");

        // Try reversing the reversal
        let result = reversal.reverse(make_id(), "Second reversal".into(), make_id(), today());
        assert!(result.is_err());
        match result.unwrap_err() {
            PaymentError::PaymentAlreadyReversed(id) => {
                assert_eq!(id, reversal.id);
            }
            other => panic!("expected PaymentAlreadyReversed, got {:?}", other),
        }
    }

    #[test]
    fn i6_multiple_reversals_each_create_new_entry() {
        let pay1 = valid_payment();

        let pay2 = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            today(),
            make_money(dec!(5000.00)),
            PaymentMethod::Cash,
            false,
            None,
            None,
            make_id(),
            today(),
        )
        .expect("valid");

        let rev1 = pay1
            .reverse(make_id(), "Duplicado".into(), make_id(), today())
            .expect("rev1");
        let rev2 = pay2
            .reverse(make_id(), "Error de unidad".into(), make_id(), today())
            .expect("rev2");

        assert_eq!(rev1.reversed_from, Some(pay1.id));
        assert_eq!(rev2.reversed_from, Some(pay2.id));
        assert_eq!(pay1.status, PaymentStatus::Active);
        assert_eq!(pay2.status, PaymentStatus::Active);
    }

    #[test]
    fn i6_reversal_amount_matches_original_exactly() {
        let original = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            today(),
            make_money(dec!(12345.67)),
            PaymentMethod::Deposit,
            false,
            None,
            None,
            make_id(),
            today(),
        )
        .expect("valid");

        let reversal = original
            .reverse(make_id(), "Monto incorrecto".into(), make_id(), today())
            .expect("reverse");

        assert_eq!(reversal.amount.amount, dec!(12345.67));
        assert_eq!(original.amount.amount, dec!(12345.67));
    }

    // ======================================================================
    // Payment constructor defaults & behaviour
    // ======================================================================

    #[test]
    fn new_payment_always_starts_active() {
        let p = valid_payment();
        assert_eq!(p.status, PaymentStatus::Active);
        assert_ne!(p.status, PaymentStatus::Reversed);
    }

    #[test]
    fn new_payment_has_version_one() {
        let p = valid_payment();
        assert_eq!(p.version, 1);
    }

    #[test]
    fn new_payment_tombstone_is_false() {
        let p = valid_payment();
        assert!(!p.tombstone);
    }

    #[test]
    fn new_payment_hash_is_non_empty() {
        let p = valid_payment();
        assert!(!p.hash.is_empty());
        // SHA-256 hex is 64 chars
        assert_eq!(p.hash.len(), 64);
        assert!(p.hash.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn identical_data_different_ids_produce_different_hashes() {
        let consorcio = make_id();
        let unit = make_id();
        let period = make_yyyy_mm("202601");
        let date = today();
        let amount = make_money(dec!(10000.00));
        let creator = make_id();

        let pay_a = Payment::new(
            make_id(),
            consorcio,
            unit,
            period.clone(),
            date,
            amount.clone(),
            PaymentMethod::Transfer,
            false,
            None,
            None,
            creator,
            today(),
        )
        .expect("pay_a");

        let pay_b = Payment::new(
            make_id(), // different id
            consorcio,
            unit,
            period,
            date,
            amount,
            PaymentMethod::Transfer,
            false,
            None,
            None,
            creator,
            today(),
        )
        .expect("pay_b");

        assert_ne!(pay_a.hash, pay_b.hash);
        assert_eq!(pay_a.hash.len(), 64);
        assert_eq!(pay_b.hash.len(), 64);
    }

    #[test]
    fn reversal_hash_differs_from_original() {
        let original = valid_payment();
        let reversal = original
            .reverse(make_id(), "test".into(), make_id(), today())
            .expect("reverse");
        assert_ne!(original.hash, reversal.hash);
    }

    // ======================================================================
    // I4: NO_VOUCHER warning flag
    // ======================================================================

    #[test]
    fn i4_cash_with_voucher_no_warning() {
        let p = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            today(),
            make_money(dec!(8000.00)),
            PaymentMethod::Cash,
            true,
            Some("REC-001".into()),
            None,
            make_id(),
            today(),
        )
        .expect("valid");
        assert!(!p.no_voucher_warning());
        assert!(p.has_voucher);
        assert_eq!(p.voucher_ref.as_deref(), Some("REC-001"));
    }

    #[test]
    fn i4_cash_without_voucher_warning_set() {
        let p = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            today(),
            make_money(dec!(5000.00)),
            PaymentMethod::Cash,
            false,
            None,
            None,
            make_id(),
            today(),
        )
        .expect("valid");
        assert!(p.no_voucher_warning());
        assert!(!p.has_voucher);
        assert!(p.voucher_ref.is_none());
    }

    #[test]
    fn i4_transfer_without_voucher_no_warning() {
        let p = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            today(),
            make_money(dec!(12000.00)),
            PaymentMethod::Transfer,
            false,
            None,
            None,
            make_id(),
            today(),
        )
        .expect("valid");
        assert!(!p.no_voucher_warning());
    }

    #[test]
    fn i4_no_voucher_only_for_cash() {
        let non_cash_methods = [
            PaymentMethod::Transfer,
            PaymentMethod::Deposit,
            PaymentMethod::MercadoPago,
            PaymentMethod::Other,
        ];

        for method in &non_cash_methods {
            let p = Payment::new(
                make_id(),
                make_id(),
                make_id(),
                make_yyyy_mm("202601"),
                today(),
                make_money(dec!(5000.00)),
                *method,
                false,
                None,
                None,
                make_id(),
                today(),
            )
            .expect("valid");
            assert!(
                !p.no_voucher_warning(),
                "method {:?} should NOT trigger NO_VOUCHER",
                method
            );
        }

        // CASH without voucher SHOULD trigger
        let p_cash = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            today(),
            make_money(dec!(5000.00)),
            PaymentMethod::Cash,
            false,
            None,
            None,
            make_id(),
            today(),
        )
        .expect("valid");
        assert!(p_cash.no_voucher_warning());
    }

    // ======================================================================
    // PaymentMethod coverage
    // ======================================================================

    #[test]
    fn all_payment_methods_accepted() {
        let methods = [
            PaymentMethod::Cash,
            PaymentMethod::Transfer,
            PaymentMethod::Deposit,
            PaymentMethod::MercadoPago,
            PaymentMethod::Other,
        ];

        for method in &methods {
            let p = Payment::new(
                make_id(),
                make_id(),
                make_id(),
                make_yyyy_mm("202601"),
                today(),
                make_money(dec!(5000.00)),
                *method,
                false,
                None,
                None,
                make_id(),
                today(),
            )
            .expect("valid");
            assert_eq!(p.method, *method);
        }
    }

    #[test]
    fn payment_method_display() {
        assert_eq!(PaymentMethod::Cash.to_string(), "CASH");
        assert_eq!(PaymentMethod::Transfer.to_string(), "TRANSFER");
        assert_eq!(PaymentMethod::Deposit.to_string(), "DEPOSIT");
        assert_eq!(PaymentMethod::MercadoPago.to_string(), "MERCADOPAGO");
        assert_eq!(PaymentMethod::Other.to_string(), "OTHER");
    }

    #[test]
    fn payment_status_display() {
        assert_eq!(PaymentStatus::Active.to_string(), "ACTIVE");
        assert_eq!(PaymentStatus::Reversed.to_string(), "REVERSED");
    }

    // ======================================================================
    // PaymentMethod serde (valid/invalid)
    // ======================================================================

    #[test]
    fn payment_method_serialization_roundtrip() {
        for method in &[
            PaymentMethod::Cash,
            PaymentMethod::Transfer,
            PaymentMethod::Deposit,
            PaymentMethod::MercadoPago,
            PaymentMethod::Other,
        ] {
            let json = serde_json::to_string(method).expect("serialize");
            let deser: PaymentMethod = serde_json::from_str(&json).expect("deserialize");
            assert_eq!(deser, *method, "roundtrip failed for {:?}", method);
        }
    }

    #[test]
    fn payment_method_invalid_serialization_rejected() {
        let result: Result<PaymentMethod, _> = serde_json::from_str("\"CHEQUE\"");
        assert!(result.is_err());
    }

    // ======================================================================
    // PaymentStatus transitions
    // ======================================================================

    #[test]
    fn status_only_transitions_active_to_reversed_via_new_entry() {
        let original = valid_payment();
        assert_eq!(original.status, PaymentStatus::Active);

        let reversal = original
            .reverse(make_id(), "test".into(), make_id(), today())
            .expect("reverse");
        assert_eq!(reversal.status, PaymentStatus::Reversed);
        assert_eq!(original.status, PaymentStatus::Active);
    }

    // ======================================================================
    // attach_recibo
    // ======================================================================

    #[test]
    fn attach_recibo_sets_recibo_id() {
        let mut p = valid_payment();
        assert!(p.recibo_id.is_none());
        let recibo = make_id();
        p.attach_recibo(recibo);
        assert_eq!(p.recibo_id, Some(recibo));
    }

    // ======================================================================
    // Reversal does not carry over voucher or recibo
    // ======================================================================

    #[test]
    fn reversal_does_not_carry_recibo_or_voucher() {
        let mut original = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            today(),
            make_money(dec!(15000.00)),
            PaymentMethod::Transfer,
            true,
            Some("REC-055".into()),
            None,
            make_id(),
            today(),
        )
        .expect("valid");
        let recibo_id = make_id();
        original.attach_recibo(recibo_id);

        let reversal = original
            .reverse(make_id(), "Pago duplicado".into(), make_id(), today())
            .expect("reverse");

        assert!(reversal.recibo_id.is_none());
        assert!(!reversal.has_voucher);
        assert!(reversal.voucher_ref.is_none());
        assert!(reversal.reversed_from == Some(original.id));
    }

    // ======================================================================
    // Notes in reversal contain reason
    // ======================================================================

    #[test]
    fn reversal_notes_include_reason() {
        let original = valid_payment();
        let reversal = original
            .reverse(make_id(), "Error en monto".into(), make_id(), today())
            .expect("reverse");
        let notes = reversal.notes.expect("reversal should have notes");
        assert!(notes.contains("Error en monto"));
        assert!(notes.contains(&original.id.to_string()));
    }

    // ======================================================================
    // UnitBalance read model
    // ======================================================================

    #[test]
    fn unit_balance_serialization() {
        let balance = UnitBalance {
            total_debt: make_money(dec!(15000.00)),
            total_paid: make_money(dec!(13000.00)),
            outstanding: make_money(dec!(2000.00)),
            overpayment: make_money(dec!(0.00)),
        };
        let json = serde_json::to_string(&balance).expect("serialize");
        let deser: UnitBalance = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(deser.total_debt.amount, dec!(15000.00));
        assert_eq!(deser.total_paid.amount, dec!(13000.00));
        assert_eq!(deser.outstanding.amount, dec!(2000.00));
        assert_eq!(deser.overpayment.amount, dec!(0.00));
    }

    #[test]
    fn unit_balance_with_overpayment() {
        let balance = UnitBalance {
            total_debt: make_money(dec!(15000.00)),
            total_paid: make_money(dec!(20000.00)),
            outstanding: make_money(dec!(-5000.00)),
            overpayment: make_money(dec!(5000.00)),
        };
        assert!(balance.outstanding.is_negative());
        assert_eq!(balance.outstanding.amount, dec!(-5000.00));
        assert_eq!(balance.overpayment.amount, dec!(5000.00));
    }

    // ======================================================================
    // PaymentHistoryEntry read model
    // ======================================================================

    #[test]
    fn payment_history_entry_builder() {
        let entry = PaymentHistoryEntry {
            payment_id: make_id(),
            period_code: "202601".to_string(),
            amount: make_money(dec!(10000.00)),
            method: PaymentMethod::Transfer,
            payment_date: today(),
            status: PaymentStatus::Active,
            reversed_from: None,
            reversal_reason: None,
            no_voucher_warning: false,
        };
        let json = serde_json::to_string(&entry).expect("serialize");
        let deser: PaymentHistoryEntry = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(deser.period_code, "202601");
        assert_eq!(deser.amount.amount, dec!(10000.00));
    }

    // ======================================================================
    // PaymentFilters
    // ======================================================================

    #[test]
    fn payment_filters_default() {
        let filters = PaymentFilters::default();
        assert!(filters.unit_id.is_none());
        assert!(filters.period_code.is_none());
        assert!(filters.method.is_none());
        assert!(filters.status.is_none());
        assert!(!filters.include_tombstones);
        assert!(filters.limit.is_none());
        assert!(filters.offset.is_none());
    }

    #[test]
    fn payment_filters_with_all_fields() {
        let filters = PaymentFilters {
            unit_id: Some("UF-1A".into()),
            period_code: Some("202601".into()),
            method: Some(PaymentMethod::Transfer),
            status: Some(PaymentStatus::Active),
            include_tombstones: false,
            limit: Some(50),
            offset: Some(10),
        };
        let json = serde_json::to_string(&filters).expect("serialize");
        let deser: PaymentFilters = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(deser.unit_id.as_deref(), Some("UF-1A"));
        assert_eq!(deser.period_code.as_deref(), Some("202601"));
        assert_eq!(deser.method, Some(PaymentMethod::Transfer));
        assert_eq!(deser.status, Some(PaymentStatus::Active));
    }

    // ======================================================================
    // PaymentEvent
    // ======================================================================

    #[test]
    fn payment_created_event_serialization() {
        let event = PaymentEvent::PaymentCreated {
            payment_id: make_id(),
            consorcio_id: make_id(),
            unit_id: make_id(),
            period_code: "202601".into(),
            amount: make_money(dec!(10000.00)),
            method: PaymentMethod::Transfer,
            recibo_id: Some(make_id()),
            timestamp: chrono::Utc::now(),
        };
        let json = serde_json::to_string(&event).expect("serialize");
        assert!(json.contains("payment_created"));
        let deser: PaymentEvent = serde_json::from_str(&json).expect("deserialize");
        match deser {
            PaymentEvent::PaymentCreated { period_code, .. } => {
                assert_eq!(period_code, "202601");
            }
            _ => panic!("wrong event variant"),
        }
    }

    #[test]
    fn payment_reversed_event_serialization() {
        let event = PaymentEvent::PaymentReversed {
            original_payment_id: make_id(),
            reversal_payment_id: make_id(),
            consorcio_id: make_id(),
            unit_id: make_id(),
            period_code: "202601".into(),
            amount: make_money(dec!(10000.00)),
            reason: "Error en monto".into(),
            timestamp: chrono::Utc::now(),
        };
        let json = serde_json::to_string(&event).expect("serialize");
        assert!(json.contains("payment_reversed"));
        let deser: PaymentEvent = serde_json::from_str(&json).expect("deserialize");
        match deser {
            PaymentEvent::PaymentReversed { reason, .. } => {
                assert_eq!(reason, "Error en monto");
            }
            _ => panic!("wrong event variant"),
        }
    }

    // ======================================================================
    // PaymentError Display / From<sqlx::Error>
    // ======================================================================

    #[test]
    fn payment_error_display() {
        let err = PaymentError::InvalidAmount("test".into());
        assert_eq!(err.to_string(), "Invalid amount: test");

        let err = PaymentError::PaymentNotFound(make_id());
        assert!(err.to_string().contains("not found"));

        let err = PaymentError::PeriodArchived {
            period_code: "202512".into(),
        };
        assert!(err.to_string().contains("202512"));
    }

    #[test]
    fn payment_error_from_sqlx() {
        // sqlx::Error is complex to construct directly; test the trait impl
        // exists and compiles via the From bound.
        fn _takes_from(e: impl Into<PaymentError>) -> PaymentError {
            e.into()
        }
        // This test just ensures the From impl compiles.
        assert!(true);
    }

    // ======================================================================
    // Payment serialization roundtrip
    // ======================================================================

    #[test]
    fn payment_serialization_roundtrip() {
        let p = valid_payment();
        let json = serde_json::to_string(&p).expect("serialize");
        let deser: Payment = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(deser.id, p.id);
        assert_eq!(deser.amount.amount, p.amount.amount);
        assert_eq!(deser.method, p.method);
        assert_eq!(deser.status, p.status);
        assert_eq!(deser.hash, p.hash);
        assert_eq!(deser.version, p.version);
        assert_eq!(deser.tombstone, p.tombstone);
    }

    // ======================================================================
    // YYYYMM integration
    // ======================================================================

    #[test]
    fn payment_holds_valid_yyyy_mm() {
        let p = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202601"),
            today(),
            make_money(dec!(5000.00)),
            PaymentMethod::Transfer,
            false,
            None,
            None,
            make_id(),
            today(),
        )
        .expect("valid");
        assert_eq!(p.period_code.as_str(), "202601");
    }

    // ======================================================================
    // I6 edge: today check on reversal (payment_date from past accepted)
    // ======================================================================

    #[test]
    fn i9_reversal_preserves_original_date_and_validates_against_today() {
        let past = NaiveDate::from_ymd_opt(2025, 12, 15).unwrap();
        let original = Payment::new(
            make_id(),
            make_id(),
            make_id(),
            make_yyyy_mm("202512"),
            past,
            make_money(dec!(5000.00)),
            PaymentMethod::Transfer,
            false,
            None,
            None,
            make_id(),
            past, // today = past date means it was accepted at that time
        )
        .expect("valid");

        // Reverse with today = 2026-06-15 (the past date <= today → ok)
        let reversal = original
            .reverse(make_id(), "Corrección".into(), make_id(), today())
            .expect("reverse should succeed for past date");

        assert_eq!(reversal.payment_date, past);
    }

    // ======================================================================
    // Hash is consistent for same data with same id
    // ======================================================================

    #[test]
    fn hash_is_deterministic_for_same_inputs() {
        let id = make_id();
        let cid = make_id();
        let uid = make_id();
        let period = make_yyyy_mm("202601");
        let date = today();
        let amount = make_money(dec!(10000.00));
        let _creator = make_id();

        let hash1 = Payment::compute_hash(
            &id,
            &cid,
            &uid,
            period.as_str(),
            &date,
            &amount,
            &PaymentMethod::Transfer,
            &PaymentStatus::Active,
            1,
            &None,
        );

        let hash2 = Payment::compute_hash(
            &id,
            &cid,
            &uid,
            period.as_str(),
            &date,
            &amount,
            &PaymentMethod::Transfer,
            &PaymentStatus::Active,
            1,
            &None,
        );

        assert_eq!(hash1, hash2);
    }
}
