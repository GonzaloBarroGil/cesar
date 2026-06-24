use crate::shared::types::{EntityId, Money, Timestamp, YYYYMM};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

// ─────────────────────────────────────────────────────────────────────────────
// Enums
// ─────────────────────────────────────────────────────────────────────────────

/// Determines whether money is received (INCOME) or paid (OUTPUT) by the consorcio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FlowDirection {
    Income,
    Output,
}

impl FlowDirection {
    /// Returns the sign multiplier for financial calculations.
    /// INCOME → +1 (adds to funds), OUTPUT → -1 (deducts from funds).
    pub fn sign(&self) -> i8 {
        match self {
            FlowDirection::Income => 1,
            FlowDirection::Output => -1,
        }
    }
}

/// Classification of the cash movement. Prefix indicates the expected direction:
/// `INCOME_*` variants expect `FlowDirection::Income`;
/// `OUTPUT_*` variants expect `FlowDirection::Output`.
///
/// Temporary output variants (`OUTPUT_SALARY_TEMP`, `OUTPUT_INVESTMENT_TEMP`,
/// `OUTPUT_LEGAL_TEMP`) are Phase 1 bridge entries that will be migrated to
/// dedicated Phase 2 modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FlowSubType {
    // Phase 1 — permanent incomes
    #[serde(rename = "INCOME_RENT")]
    IncomeRent,
    #[serde(rename = "INCOME_ON_DEMAND_SERVICE")]
    IncomeOnDemandService,
    #[serde(rename = "INCOME_INSURANCE")]
    IncomeInsurance,
    #[serde(rename = "INCOME_EXTRAORDINARY_CONTRIBUTION")]
    IncomeExtraordinaryContribution,
    #[serde(rename = "INCOME_OTHER")]
    IncomeOther,

    // Phase 1 — temporary outputs (to be migrated to Phase 2 modules)
    #[serde(rename = "OUTPUT_SALARY_TEMP")]
    OutputSalaryTemp,
    #[serde(rename = "OUTPUT_INVESTMENT_TEMP")]
    OutputInvestmentTemp,
    #[serde(rename = "OUTPUT_LEGAL_TEMP")]
    OutputLegalTemp,
    #[serde(rename = "OUTPUT_OTHER")]
    OutputOther,
}

impl FlowSubType {
    /// Returns the expected `FlowDirection` for this sub_type.
    /// All `INCOME_*` variants map to `Income`; all `OUTPUT_*` variants map to `Output`.
    pub fn expected_direction(&self) -> FlowDirection {
        match self {
            FlowSubType::IncomeRent
            | FlowSubType::IncomeOnDemandService
            | FlowSubType::IncomeInsurance
            | FlowSubType::IncomeExtraordinaryContribution
            | FlowSubType::IncomeOther => FlowDirection::Income,
            FlowSubType::OutputSalaryTemp
            | FlowSubType::OutputInvestmentTemp
            | FlowSubType::OutputLegalTemp
            | FlowSubType::OutputOther => FlowDirection::Output,
        }
    }

    /// Returns `true` for temporary output variants that will be migrated to Phase 2 modules.
    pub fn is_temporary_output(&self) -> bool {
        matches!(
            self,
            FlowSubType::OutputSalaryTemp
                | FlowSubType::OutputInvestmentTemp
                | FlowSubType::OutputLegalTemp
        )
    }

    /// Returns the migration tag for temporary output sub_types, or `None` for
    /// permanent entries.
    ///
    /// - `OUTPUT_SALARY_TEMP` → `"MIGRATE_TO_SALARY_MODULE"`
    /// - `OUTPUT_INVESTMENT_TEMP` → `"MIGRATE_TO_INVESTMENT_MODULE"`
    /// - `OUTPUT_LEGAL_TEMP` → `"MIGRATE_TO_LEGAL_MODULE"`
    /// - All others → `None`
    pub fn default_migration_tag(&self) -> Option<&'static str> {
        match self {
            FlowSubType::OutputSalaryTemp => Some("MIGRATE_TO_SALARY_MODULE"),
            FlowSubType::OutputInvestmentTemp => Some("MIGRATE_TO_INVESTMENT_MODULE"),
            FlowSubType::OutputLegalTemp => Some("MIGRATE_TO_LEGAL_MODULE"),
            _ => None,
        }
    }
}

/// Lifecycle status of an income-output entry.
///
/// All entries start as `Active` and can transition to `Cancelled` (append-only).
/// Cancelled entries are excluded from financial summaries by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IncomeOutputStatus {
    Active,
    Cancelled,
}

// ─────────────────────────────────────────────────────────────────────────────
// Value objects / read models
// ─────────────────────────────────────────────────────────────────────────────

/// Lightweight payload for updating an existing income-output entry.
/// Only non-empty fields are considered. An empty update (all `None` fields)
/// is a no-op.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct IncomeOutputUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<Money>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<NaiveDate>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub invoice_id: Option<Option<EntityId>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub recibo_id: Option<Option<EntityId>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub_type: Option<FlowSubType>,
}

/// Filter parameters for listing income-output entries.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ListFilters {
    /// Filter by direction (INCOME or OUTPUT).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<FlowDirection>,

    /// Filter by sub_type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub_type: Option<FlowSubType>,

    /// Filter by a single period code.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period: Option<YYYYMM>,

    /// Filter by multiple period codes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub periods: Option<Vec<YYYYMM>>,

    /// Inclusive start of date range.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_from: Option<NaiveDate>,

    /// Inclusive end of date range.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_to: Option<NaiveDate>,

    /// Filter by status. Defaults to `Active` in the repository layer if not set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<IncomeOutputStatus>,

    /// When `true`, includes tombstoned (CANCELLED) entries that would otherwise be excluded.
    #[serde(default)]
    pub include_tombstones: bool,

    /// Filter entries that contain at least one of these tags.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
}

impl ListFilters {
    /// Validates that `date_from` is on or before `date_to` if both are set.
    pub fn validate_date_range(&self) -> Result<(), IncomeOutputError> {
        match (self.date_from, self.date_to) {
            (Some(from), Some(to)) if from > to => {
                Err(IncomeOutputError::InvalidDateRange { from, to })
            }
            _ => Ok(()),
        }
    }
}

/// Financial summary for one or more periods.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FinancialSummary {
    /// Total income across the selected scope (ACTIVE only).
    pub total_income: Money,

    /// Total output across the selected scope (ACTIVE only).
    pub total_output: Money,

    /// `total_income - total_output`.
    pub net_flow: Money,

    /// Balance carried forward from the previous period (cross-period only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_balance: Option<Money>,

    /// `opening_balance + net_flow` (cross-period only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closing_balance: Option<Money>,
}

// ─────────────────────────────────────────────────────────────────────────────
// Aggregate Root: IncomeOutput
// ─────────────────────────────────────────────────────────────────────────────

/// An income or output cash movement entry for a consorcio period.
///
/// # Invariants
///
/// | # | Invariant |
/// |---|-----------|
/// | I1 | `amount` MUST be > 0.00 (sign is determined by `direction`) |
/// | I3 | Temporary OUTPUT entries auto-attach migration tags |
///
/// Direction-sub_type consistency is enforced at construction time.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct IncomeOutput {
    /// Unique identifier (UUID v7).
    #[schemars(skip)]
    pub id: EntityId,

    /// The consorcio this entry belongs to.
    #[schemars(skip)]
    pub consorcio_id: EntityId,

    /// The accounting period (YYYYMM format).
    pub period_code: YYYYMM,

    /// INCOME (money received) or OUTPUT (money paid).
    pub direction: FlowDirection,

    /// Detailed classification of the movement.
    pub sub_type: FlowSubType,

    /// Date of the cash movement (must be within the period range).
    pub date: NaiveDate,

    /// Always positive; sign is determined by `direction`.
    pub amount: Money,

    /// Human-readable description (non-empty).
    pub description: String,

    /// Optional link to an ARCA invoice (e.g., Factura A for rent).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub invoice_id: Option<EntityId>,

    /// Optional link to a payment receipt (Recibo).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub recibo_id: Option<EntityId>,

    /// Tags for migration tracking, filtering, etc.
    pub tags: Vec<String>,

    /// Lifecycle status.
    pub status: IncomeOutputStatus,

    /// SHA-256 hash of the entry content (append-only hash chain).
    pub hash: String,

    /// Monotonically increasing version number for append-only updates.
    pub version: u32,

    /// Creation timestamp.
    pub created_at: Timestamp,

    /// User who created the entry.
    #[schemars(skip)]
    pub created_by: EntityId,

    /// Soft-delete flag (set to `true` on cancellation).
    pub tombstone: bool,
}

impl IncomeOutput {
    /// Creates a new `IncomeOutput` entry with version 1.
    ///
    /// # Enforcement
    ///
    /// - **I1**: `amount` must be positive ( > 0.00).
    /// - **Direction-sub_type consistency**: `direction` must match `sub_type.expected_direction()`.
    /// - **I3**: If `sub_type` is a temporary output, its migration tag is auto-attached.
    /// - Initial hash is computed from the entry fields.
    ///
    /// # Errors
    ///
    /// Returns `IncomeOutputError` if any invariant is violated.
    pub fn new(
        id: EntityId,
        consorcio_id: EntityId,
        period_code: YYYYMM,
        direction: FlowDirection,
        sub_type: FlowSubType,
        date: NaiveDate,
        amount: Money,
        description: String,
        invoice_id: Option<EntityId>,
        recibo_id: Option<EntityId>,
        mut tags: Vec<String>,
        created_by: EntityId,
        created_at: Timestamp,
    ) -> Result<Self, IncomeOutputError> {
        // I1: amount must be > 0.00
        if !amount.is_positive() {
            return Err(IncomeOutputError::AmountMustBePositive {
                amount: amount.amount,
            });
        }

        // Direction-sub_type consistency
        let expected = sub_type.expected_direction();
        if direction != expected {
            return Err(IncomeOutputError::DirectionSubTypeMismatch {
                direction,
                sub_type,
            });
        }

        // Description must be non-empty
        if description.trim().is_empty() {
            return Err(IncomeOutputError::DescriptionEmpty);
        }

        // I3: auto-attach migration tag for temporary outputs
        if let Some(tag) = sub_type.default_migration_tag() {
            let tag_str = tag.to_string();
            if !tags.contains(&tag_str) {
                tags.push(tag_str);
            }
        }

        let mut entry = Self {
            id,
            consorcio_id,
            period_code,
            direction,
            sub_type,
            date,
            amount,
            description,
            invoice_id,
            recibo_id,
            tags,
            status: IncomeOutputStatus::Active,
            hash: String::new(),
            version: 1,
            created_at,
            created_by,
            tombstone: false,
        };
        entry.hash = entry.compute_hash();
        Ok(entry)
    }

    /// Creates a new version of this entry (append-only, P3 immutable audit).
    ///
    /// The new version:
    /// - Retains the same `id`
    /// - Increments `version` by 1
    /// - Produces a new hash that includes the previous hash (hash chain)
    /// - Returns as a new `IncomeOutput` instance (the original is unchanged)
    ///
    /// If the entry is `Cancelled`, no new version can be created.
    pub fn new_version(&self, update: &IncomeOutputUpdate) -> Result<Self, IncomeOutputError> {
        // Cannot update cancelled entries
        if self.status == IncomeOutputStatus::Cancelled {
            return Err(IncomeOutputError::AlreadyCancelled);
        }

        if self.tombstone {
            return Err(IncomeOutputError::AlreadyCancelled);
        }

        let mut next = self.clone();

        if let Some(ref amount) = update.amount {
            // I1: amount must be > 0.00
            if !amount.is_positive() {
                return Err(IncomeOutputError::AmountMustBePositive {
                    amount: amount.amount,
                });
            }
            next.amount = amount.clone();
        }

        if let Some(ref description) = update.description {
            if description.trim().is_empty() {
                return Err(IncomeOutputError::DescriptionEmpty);
            }
            next.description = description.clone();
        }

        if let Some(date) = update.date {
            next.date = date;
        }

        if let Some(invoice_id) = update.invoice_id {
            next.invoice_id = invoice_id;
        }

        if let Some(recibo_id) = update.recibo_id {
            next.recibo_id = recibo_id;
        }

        if let Some(ref tags) = update.tags {
            next.tags = tags.clone();
        }

        if let Some(sub_type) = update.sub_type {
            // direction must match new sub_type
            let expected = sub_type.expected_direction();
            if next.direction != expected {
                return Err(IncomeOutputError::DirectionSubTypeMismatch {
                    direction: next.direction,
                    sub_type,
                });
            }
            next.sub_type = sub_type;

            // Re-apply migration tag if needed
            if let Some(tag) = sub_type.default_migration_tag() {
                let tag_str = tag.to_string();
                if !next.tags.contains(&tag_str) {
                    next.tags.push(tag_str);
                }
            }
        }

        next.version = self.version + 1;
        next.hash = next.compute_version_hash(&self.hash);
        Ok(next)
    }

    /// Cancels this entry (append-only tombstone, P3 immutable audit).
    ///
    /// Returns a new `IncomeOutput` with `status = Cancelled`, `tombstone = true`,
    /// `version` incremented, and hash chain updated.
    ///
    /// # Errors
    ///
    /// Returns `AlreadyCancelled` if the entry is already cancelled.
    pub fn cancel(&self) -> Result<Self, IncomeOutputError> {
        if self.status == IncomeOutputStatus::Cancelled || self.tombstone {
            return Err(IncomeOutputError::AlreadyCancelled);
        }

        let mut cancelled = self.clone();
        cancelled.status = IncomeOutputStatus::Cancelled;
        cancelled.tombstone = true;
        cancelled.version = self.version + 1;
        cancelled.hash = cancelled.compute_version_hash(&self.hash);
        Ok(cancelled)
    }

    /// Returns the effective net amount with sign determined by direction.
    ///
    /// - INCOME → positive (`+amount`)
    /// - OUTPUT → negative (`-amount`)
    pub fn net_amount(&self) -> Money {
        let net = match self.direction {
            FlowDirection::Income => self.amount.amount,
            FlowDirection::Output => -self.amount.amount,
        };
        Money::ars(net)
    }

    // ── Private helpers ──────────────────────────────────────────────────────

    /// Computes SHA-256 hash from all identity-bearing fields (version 1).
    fn compute_hash(&self) -> String {
        let payload = format!(
            "{}|{}|{}|{:?}|{:?}|{}|{}|{}|{:?}|{:?}|{:?}|{}|{}",
            self.id,
            self.period_code,
            self.consorcio_id,
            self.direction,
            self.sub_type,
            self.date,
            self.amount.amount,
            self.description,
            self.invoice_id,
            self.recibo_id,
            self.tags,
            self.created_by,
            self.created_at,
        );
        Self::sha256_hex(&payload)
    }

    /// Computes SHA-256 hash for a new version, chaining the previous version's hash.
    fn compute_version_hash(&self, previous_hash: &str) -> String {
        let payload = format!(
            "{}|{}|{}|{:?}|{:?}|{}|{}|{}|{:?}|{:?}|{:?}|{}|{}|{}|{}",
            self.id,
            self.period_code,
            self.consorcio_id,
            self.direction,
            self.sub_type,
            self.date,
            self.amount.amount,
            self.description,
            self.invoice_id,
            self.recibo_id,
            self.tags,
            self.created_by,
            self.created_at,
            self.version,
            previous_hash,
        );
        Self::sha256_hex(&payload)
    }

    fn sha256_hex(data: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(data.as_bytes());
        hex::encode(hasher.finalize())
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Error type
// ─────────────────────────────────────────────────────────────────────────────

/// Exhaustive error enum for the incomes-outputs module.
#[derive(Debug, thiserror::Error)]
pub enum IncomeOutputError {
    #[error("Amount must be greater than zero, got {amount}")]
    AmountMustBePositive { amount: Decimal },

    #[error("Direction {direction:?} does not match sub_type prefix {sub_type:?}")]
    DirectionSubTypeMismatch {
        direction: FlowDirection,
        sub_type: FlowSubType,
    },

    #[error("Description must not be empty")]
    DescriptionEmpty,

    #[error("Period is ARCHIVED and cannot accept new or modified entries")]
    PeriodArchived,

    #[error("Period is CLOSED and cannot be modified (only new entries allowed)")]
    PeriodClosed,

    #[error("period_code does not reference an existing period")]
    PeriodNotFound,

    #[error("period_code must belong to this consorcio")]
    PeriodWrongConsorcio,

    #[error("invoice_id does not reference an existing invoice")]
    InvoiceNotFound,

    #[error("invoice_id must belong to same consorcio")]
    InvoiceWrongConsorcio,

    #[error("Entry is already CANCELLED")]
    AlreadyCancelled,

    #[error("Entry not found")]
    EntryNotFound,

    #[error("Direction is immutable after creation")]
    DirectionImmutable,

    #[error("Cannot cancel an entry that is already cancelled")]
    CannotCancelCancelled,

    #[error("date must be within period range")]
    DateOutOfPeriodRange,

    #[error("date_from ({from}) must be on or before date_to ({to})")]
    InvalidDateRange { from: NaiveDate, to: NaiveDate },

    #[error("Entry already migrated (tagged MIGRATED)")]
    AlreadyMigrated,

    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
}

impl From<IncomeOutputError> for crate::shared::error::AppError {
    fn from(err: IncomeOutputError) -> Self {
        match &err {
            IncomeOutputError::EntryNotFound
            | IncomeOutputError::PeriodNotFound
            | IncomeOutputError::InvoiceNotFound => {
                crate::shared::error::AppError::NotFound(err.to_string())
            }
            IncomeOutputError::AmountMustBePositive { .. }
            | IncomeOutputError::DirectionSubTypeMismatch { .. }
            | IncomeOutputError::DescriptionEmpty
            | IncomeOutputError::DirectionImmutable
            | IncomeOutputError::InvalidDateRange { .. }
            | IncomeOutputError::DateOutOfPeriodRange
            | IncomeOutputError::PeriodWrongConsorcio
            | IncomeOutputError::InvoiceWrongConsorcio => {
                crate::shared::error::AppError::Validation(err.to_string())
            }
            IncomeOutputError::PeriodArchived
            | IncomeOutputError::PeriodClosed
            | IncomeOutputError::AlreadyCancelled
            | IncomeOutputError::CannotCancelCancelled
            | IncomeOutputError::AlreadyMigrated => {
                crate::shared::error::AppError::BusinessRule(err.to_string())
            }
            IncomeOutputError::Database(e) => {
                // We cannot clone sqlx::Error, so we convert the string representation
                crate::shared::error::AppError::Internal(e.to_string())
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Repository trait
// ─────────────────────────────────────────────────────────────────────────────

/// Persistence contract for `IncomeOutput` aggregates.
#[async_trait::async_trait]
pub trait IncomeOutputRepository: Send + Sync {
    /// Creates a new income-output entry.
    async fn create(&self, entry: &IncomeOutput) -> Result<IncomeOutput, IncomeOutputError>;

    /// Retrieves the latest version of an entry by id.
    async fn get(&self, consorcio_id: EntityId, entry_id: EntityId) -> Result<IncomeOutput, IncomeOutputError>;

    /// Retrieves all versions of an entry (audit trail).
    async fn get_versions(
        &self,
        consorcio_id: EntityId,
        entry_id: EntityId,
    ) -> Result<Vec<IncomeOutput>, IncomeOutputError>;

    /// Lists entries matching the given filters.
    async fn list(
        &self,
        consorcio_id: EntityId,
        filters: &ListFilters,
    ) -> Result<Vec<IncomeOutput>, IncomeOutputError>;

    /// Persists a new version of an existing entry (append-only).
    ///
    /// The old version is preserved; the new version is inserted with incremented version number.
    async fn update_version(
        &self,
        previous: &IncomeOutput,
        new_version: &IncomeOutput,
    ) -> Result<IncomeOutput, IncomeOutputError>;

    /// Computes a financial summary for a single period.
    async fn get_financial_summary(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<FinancialSummary, IncomeOutputError>;

    /// Computes cross-period balances from `start_period` to `end_period` (inclusive).
    ///
    /// Returns a map of `period_code → FinancialSummary` with `opening_balance`
    /// and `closing_balance` populated for each period in the cascade.
    async fn get_cross_period_summary(
        &self,
        consorcio_id: EntityId,
        start_period: &YYYYMM,
        end_period: &YYYYMM,
    ) -> Result<HashMap<String, FinancialSummary>, IncomeOutputError>;
}

// ─────────────────────────────────────────────────────────────────────────────
// Domain events
// ─────────────────────────────────────────────────────────────────────────────

/// Domain events emitted by the incomes-outputs module.
///
/// Used for inter-module communication via the transactional outbox pattern (ADR-003).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "event_type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IncomeOutputEvent {
    /// Emitted when a new INCOME entry is created.
    #[schemars(skip)]
    IncomeCreated {
        #[schemars(skip)]
        entry_id: EntityId,
        direction: FlowDirection,
        sub_type: FlowSubType,
        period_code: YYYYMM,
        amount: Money,
        #[schemars(skip)]
        consorcio_id: EntityId,
    },

    /// Emitted when a new OUTPUT entry is created.
    #[schemars(skip)]
    OutputCreated {
        #[schemars(skip)]
        entry_id: EntityId,
        sub_type: FlowSubType,
        period_code: YYYYMM,
        amount: Money,
        #[schemars(skip)]
        consorcio_id: EntityId,
    },

    /// Emitted when an entry is cancelled (tombstoned).
    #[schemars(skip)]
    EntryCancelled {
        #[schemars(skip)]
        entry_id: EntityId,
    },

    /// Emitted when tags are applied to an entry (e.g., migration tags).
    #[schemars(skip)]
    EntryTagged {
        #[schemars(skip)]
        entry_id: EntityId,
        tags: Vec<String>,
    },
}

// ─────────────────────────────────────────────────────────────────────────────
// Unit tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;
    use uuid::Uuid;

    // ── helpers ──────────────────────────────────────────────────────────────

    fn yyyymm(s: &str) -> YYYYMM {
        YYYYMM::new(s.to_string()).unwrap()
    }

    fn timestamp() -> Timestamp {
        Utc.with_ymd_and_hms(2026, 3, 15, 10, 0, 0).unwrap()
    }

    fn test_id() -> EntityId {
        EntityId::from(Uuid::parse_str("a1b2c3d4-e5f6-7890-abcd-ef1234567890").unwrap())
    }

    fn consorcio_id() -> EntityId {
        EntityId::from(Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap())
    }

    fn user_id() -> EntityId {
        EntityId::from(Uuid::parse_str("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee").unwrap())
    }

    fn valid_income_entry() -> IncomeOutput {
        IncomeOutput::new(
            test_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Income,
            FlowSubType::IncomeRent,
            NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(),
            Money::ars(dec!(15000.00)),
            "Alquiler SUM marzo".to_string(),
            None,
            None,
            vec![],
            user_id(),
            timestamp(),
        )
        .unwrap()
    }

    fn valid_output_entry() -> IncomeOutput {
        IncomeOutput::new(
            test_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Output,
            FlowSubType::OutputSalaryTemp,
            NaiveDate::from_ymd_opt(2026, 3, 28).unwrap(),
            Money::ars(dec!(85000.00)),
            "Sueldo encargado marzo".to_string(),
            None,
            None,
            vec![],
            user_id(),
            timestamp(),
        )
        .unwrap()
    }

    // ── I1: amount must be > 0.00 ────────────────────────────────────────────

    #[test]
    fn i1_positive_amount_income_success() {
        let entry = valid_income_entry();
        assert!(entry.amount.is_positive());
        assert_eq!(entry.status, IncomeOutputStatus::Active);
    }

    #[test]
    fn i1_positive_amount_output_success() {
        let entry = valid_output_entry();
        assert!(entry.amount.is_positive());
        assert_eq!(entry.status, IncomeOutputStatus::Active);
    }

    #[test]
    fn i1_zero_amount_rejected() {
        let result = IncomeOutput::new(
            test_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Income,
            FlowSubType::IncomeOther,
            NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
            Money::ars(Decimal::ZERO),
            "Zero amount".to_string(),
            None,
            None,
            vec![],
            user_id(),
            timestamp(),
        );
        assert!(matches!(
            result.unwrap_err(),
            IncomeOutputError::AmountMustBePositive { .. }
        ));
    }

    #[test]
    fn i1_negative_amount_rejected() {
        let result = IncomeOutput::new(
            test_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Income,
            FlowSubType::IncomeOther,
            NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
            Money::ars(dec!(-5000.00)),
            "Negative amount".to_string(),
            None,
            None,
            vec![],
            user_id(),
            timestamp(),
        );
        assert!(result.is_err());
    }

    // ── Direction-sub_type consistency ───────────────────────────────────────

    #[test]
    fn income_subtypes_expected_direction() {
        assert_eq!(
            FlowSubType::IncomeRent.expected_direction(),
            FlowDirection::Income
        );
        assert_eq!(
            FlowSubType::IncomeOnDemandService.expected_direction(),
            FlowDirection::Income
        );
        assert_eq!(
            FlowSubType::IncomeInsurance.expected_direction(),
            FlowDirection::Income
        );
        assert_eq!(
            FlowSubType::IncomeOther.expected_direction(),
            FlowDirection::Income
        );
    }

    #[test]
    fn output_subtypes_expected_direction() {
        assert_eq!(
            FlowSubType::OutputSalaryTemp.expected_direction(),
            FlowDirection::Output
        );
        assert_eq!(
            FlowSubType::OutputInvestmentTemp.expected_direction(),
            FlowDirection::Output
        );
        assert_eq!(
            FlowSubType::OutputLegalTemp.expected_direction(),
            FlowDirection::Output
        );
        assert_eq!(
            FlowSubType::OutputOther.expected_direction(),
            FlowDirection::Output
        );
    }

    #[test]
    fn income_direction_with_output_subtype_rejected() {
        let result = IncomeOutput::new(
            test_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Income,
            FlowSubType::OutputSalaryTemp,
            NaiveDate::from_ymd_opt(2026, 3, 28).unwrap(),
            Money::ars(dec!(85000.00)),
            "Mismatched".to_string(),
            None,
            None,
            vec![],
            user_id(),
            timestamp(),
        );
        assert!(matches!(
            result.unwrap_err(),
            IncomeOutputError::DirectionSubTypeMismatch { .. }
        ));
    }

    #[test]
    fn output_direction_with_income_subtype_rejected() {
        let result = IncomeOutput::new(
            test_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Output,
            FlowSubType::IncomeRent,
            NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(),
            Money::ars(dec!(15000.00)),
            "Mismatched".to_string(),
            None,
            None,
            vec![],
            user_id(),
            timestamp(),
        );
        assert!(matches!(
            result.unwrap_err(),
            IncomeOutputError::DirectionSubTypeMismatch { .. }
        ));
    }

    #[test]
    fn all_mismatch_combinations_rejected() {
        let income_subtypes = [
            FlowSubType::IncomeRent,
            FlowSubType::IncomeOnDemandService,
            FlowSubType::IncomeInsurance,
            FlowSubType::IncomeOther,
        ];
        let output_subtypes = [
            FlowSubType::OutputSalaryTemp,
            FlowSubType::OutputInvestmentTemp,
            FlowSubType::OutputLegalTemp,
            FlowSubType::OutputOther,
        ];

        for st in &income_subtypes {
            let result = IncomeOutput::new(
                test_id(),
                consorcio_id(),
                yyyymm("202603"),
                FlowDirection::Output,
                *st,
                NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(),
                Money::ars(dec!(1000.00)),
                "Test".to_string(),
                None,
                None,
                vec![],
                user_id(),
                timestamp(),
            );
            assert!(result.is_err(), "OUTPUT + {:?} should be rejected", st);
        }

        for st in &output_subtypes {
            let result = IncomeOutput::new(
                test_id(),
                consorcio_id(),
                yyyymm("202603"),
                FlowDirection::Income,
                *st,
                NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(),
                Money::ars(dec!(1000.00)),
                "Test".to_string(),
                None,
                None,
                vec![],
                user_id(),
                timestamp(),
            );
            assert!(result.is_err(), "INCOME + {:?} should be rejected", st);
        }
    }

    // ── I3: migration tags auto-attached ─────────────────────────────────────

    #[test]
    fn i3_output_salary_temp_auto_tagged() {
        let entry = valid_output_entry();
        assert!(entry.tags.contains(&"MIGRATE_TO_SALARY_MODULE".to_string()));
    }

    #[test]
    fn i3_output_investment_temp_auto_tagged() {
        let entry = IncomeOutput::new(
            test_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Output,
            FlowSubType::OutputInvestmentTemp,
            NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
            Money::ars(dec!(200000.00)),
            "Plazo fijo marzo".to_string(),
            None,
            None,
            vec![],
            user_id(),
            timestamp(),
        )
        .unwrap();
        assert!(entry.tags.contains(&"MIGRATE_TO_INVESTMENT_MODULE".to_string()));
    }

    #[test]
    fn i3_output_legal_temp_auto_tagged() {
        let entry = IncomeOutput::new(
            test_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Output,
            FlowSubType::OutputLegalTemp,
            NaiveDate::from_ymd_opt(2026, 3, 12).unwrap(),
            Money::ars(dec!(45000.00)),
            "Honorarios legales".to_string(),
            None,
            None,
            vec![],
            user_id(),
            timestamp(),
        )
        .unwrap();
        assert!(entry.tags.contains(&"MIGRATE_TO_LEGAL_MODULE".to_string()));
    }

    #[test]
    fn i3_output_other_not_auto_tagged() {
        let entry = IncomeOutput::new(
            test_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Output,
            FlowSubType::OutputOther,
            NaiveDate::from_ymd_opt(2026, 3, 25).unwrap(),
            Money::ars(dec!(3500.00)),
            "Insumos limpieza".to_string(),
            None,
            None,
            vec![],
            user_id(),
            timestamp(),
        )
        .unwrap();
        assert!(!entry.tags.iter().any(|t| t.starts_with("MIGRATE_TO_")));
    }

    #[test]
    fn i3_income_entries_never_receive_migration_tags() {
        let entry = valid_income_entry();
        assert!(!entry.tags.iter().any(|t| t.starts_with("MIGRATE_TO_")));
    }

    #[test]
    fn i3_is_temporary_output() {
        assert!(FlowSubType::OutputSalaryTemp.is_temporary_output());
        assert!(FlowSubType::OutputInvestmentTemp.is_temporary_output());
        assert!(FlowSubType::OutputLegalTemp.is_temporary_output());
        assert!(!FlowSubType::OutputOther.is_temporary_output());
        assert!(!FlowSubType::IncomeRent.is_temporary_output());
        assert!(!FlowSubType::IncomeOnDemandService.is_temporary_output());
        assert!(!FlowSubType::IncomeInsurance.is_temporary_output());
        assert!(!FlowSubType::IncomeOther.is_temporary_output());
    }

    #[test]
    fn i3_default_migration_tag() {
        assert_eq!(
            FlowSubType::OutputSalaryTemp.default_migration_tag(),
            Some("MIGRATE_TO_SALARY_MODULE")
        );
        assert_eq!(
            FlowSubType::OutputInvestmentTemp.default_migration_tag(),
            Some("MIGRATE_TO_INVESTMENT_MODULE")
        );
        assert_eq!(
            FlowSubType::OutputLegalTemp.default_migration_tag(),
            Some("MIGRATE_TO_LEGAL_MODULE")
        );
        assert_eq!(FlowSubType::OutputOther.default_migration_tag(), None);
        assert_eq!(FlowSubType::IncomeRent.default_migration_tag(), None);
    }

    // ── FlowDirection sign ───────────────────────────────────────────────────

    #[test]
    fn income_direction_positive_sign() {
        assert_eq!(FlowDirection::Income.sign(), 1);
    }

    #[test]
    fn output_direction_negative_sign() {
        assert_eq!(FlowDirection::Output.sign(), -1);
    }

    // ── net_amount ───────────────────────────────────────────────────────────

    #[test]
    fn income_net_amount_is_positive() {
        let entry = valid_income_entry();
        let net = entry.net_amount();
        assert_eq!(net.amount, dec!(15000.00));
    }

    #[test]
    fn output_net_amount_is_negative() {
        let entry = valid_output_entry();
        let net = entry.net_amount();
        assert_eq!(net.amount, dec!(-85000.00));
    }

    // ── IncomeOutputStatus ───────────────────────────────────────────────────

    #[test]
    fn default_status_is_active() {
        let entry = valid_income_entry();
        assert_eq!(entry.status, IncomeOutputStatus::Active);
    }

    #[test]
    fn status_transitions_to_cancelled() {
        let entry = valid_income_entry();
        let cancelled = entry.cancel().unwrap();
        assert_eq!(cancelled.status, IncomeOutputStatus::Cancelled);
        assert_eq!(entry.status, IncomeOutputStatus::Active); // original unchanged
    }

    // ── I6: Cancellation append-only ────────────────────────────────────────

    #[test]
    fn i6_cancel_creates_new_version() {
        let entry = valid_income_entry();
        assert_eq!(entry.version, 1);

        let cancelled = entry.cancel().unwrap();
        assert_eq!(cancelled.version, 2);
        assert_eq!(entry.version, 1); // original unchanged
    }

    #[test]
    fn i6_cancelled_entry_cannot_be_cancelled_again() {
        let entry = valid_income_entry();
        let cancelled = entry.cancel().unwrap();
        let result = cancelled.cancel();
        assert!(matches!(
            result.unwrap_err(),
            IncomeOutputError::AlreadyCancelled
        ));
    }

    #[test]
    fn i6_cancel_sets_tombstone() {
        let entry = valid_income_entry();
        assert!(!entry.tombstone);

        let cancelled = entry.cancel().unwrap();
        assert!(cancelled.tombstone);
    }

    #[test]
    fn i6_hash_chain_is_preserved_on_cancel() {
        let entry = valid_income_entry();
        let original_hash = entry.hash.clone();

        let cancelled = entry.cancel().unwrap();
        assert_ne!(cancelled.hash, original_hash);
        assert!(!cancelled.hash.is_empty());
        assert!(!original_hash.is_empty());
    }

    // ── Hash chain / version tracking ────────────────────────────────────────

    #[test]
    fn new_entry_has_version_1_and_non_empty_hash() {
        let entry = valid_income_entry();
        assert_eq!(entry.version, 1);
        assert!(!entry.hash.is_empty());
        assert_eq!(entry.hash.len(), 64); // SHA-256 hex
    }

    #[test]
    fn update_increments_version_and_produces_new_hash() {
        let entry = valid_income_entry();
        let v1_hash = entry.hash.clone();

        let update = IncomeOutputUpdate {
            description: Some("Updated description".to_string()),
            amount: Some(Money::ars(dec!(7500.00))),
            ..Default::default()
        };

        let v2 = entry.new_version(&update).unwrap();
        assert_eq!(v2.version, 2);
        assert_ne!(v2.hash, v1_hash);
        assert_eq!(entry.hash, v1_hash); // original unchanged
    }

    #[test]
    fn version_monotonically_increases() {
        let entry = valid_income_entry();
        assert_eq!(entry.version, 1);

        let v2 = entry
            .new_version(&IncomeOutputUpdate {
                description: Some("Update 1".to_string()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(v2.version, 2);

        let v3 = v2
            .new_version(&IncomeOutputUpdate {
                description: Some("Update 2".to_string()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(v3.version, 3);
    }

    #[test]
    fn hash_chain_references_previous_hash() {
        let entry = valid_income_entry();
        let h1 = entry.hash.clone();

        let v2 = entry
            .new_version(&IncomeOutputUpdate {
                description: Some("Updated".to_string()),
                ..Default::default()
            })
            .unwrap();
        let h2 = v2.hash.clone();

        let v3 = v2
            .new_version(&IncomeOutputUpdate {
                description: Some("Updated again".to_string()),
                ..Default::default()
            })
            .unwrap();
        let h3 = v3.hash.clone();

        // All hashes are distinct
        assert_ne!(h1, h2);
        assert_ne!(h2, h3);
        assert_ne!(h1, h3);

        // Each is valid SHA-256 hex
        assert_eq!(h1.len(), 64);
        assert_eq!(h2.len(), 64);
        assert_eq!(h3.len(), 64);
    }

    // ── Description non-empty ────────────────────────────────────────────────

    #[test]
    fn empty_description_rejected() {
        let result = IncomeOutput::new(
            test_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Income,
            FlowSubType::IncomeOther,
            NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(),
            Money::ars(dec!(5000.00)),
            "   ".to_string(),
            None,
            None,
            vec![],
            user_id(),
            timestamp(),
        );
        assert!(matches!(
            result.unwrap_err(),
            IncomeOutputError::DescriptionEmpty
        ));
    }

    #[test]
    fn empty_description_on_update_rejected() {
        let entry = valid_income_entry();
        let update = IncomeOutputUpdate {
            description: Some("  ".to_string()),
            ..Default::default()
        };
        let result = entry.new_version(&update);
        assert!(matches!(
            result.unwrap_err(),
            IncomeOutputError::DescriptionEmpty
        ));
    }

    // ── Direction immutable ──────────────────────────────────────────────────

    #[test]
    fn direction_cannot_be_changed_in_update() {
        let entry = valid_income_entry();
        // direction is not a field on IncomeOutputUpdate — it cannot be changed
        // This is enforced at the type level (no direction field on update struct)
        // so there's no runtime test needed; this test documents the design.
        assert_eq!(entry.direction, FlowDirection::Income);
    }

    // ── ListFilters validation ───────────────────────────────────────────────

    #[test]
    fn list_filters_valid_date_range() {
        let filters = ListFilters {
            date_from: Some(NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()),
            date_to: Some(NaiveDate::from_ymd_opt(2026, 3, 31).unwrap()),
            ..Default::default()
        };
        assert!(filters.validate_date_range().is_ok());
    }

    #[test]
    fn list_filters_date_from_after_date_to_rejected() {
        let filters = ListFilters {
            date_from: Some(NaiveDate::from_ymd_opt(2026, 3, 20).unwrap()),
            date_to: Some(NaiveDate::from_ymd_opt(2026, 3, 10).unwrap()),
            ..Default::default()
        };
        let result = filters.validate_date_range();
        assert!(matches!(
            result.unwrap_err(),
            IncomeOutputError::InvalidDateRange { .. }
        ));
    }

    #[test]
    fn list_filters_no_date_constraints_ok() {
        let filters = ListFilters::default();
        assert!(filters.validate_date_range().is_ok());
    }

    #[test]
    fn list_filters_date_from_only_ok() {
        let filters = ListFilters {
            date_from: Some(NaiveDate::from_ymd_opt(2026, 3, 15).unwrap()),
            ..Default::default()
        };
        assert!(filters.validate_date_range().is_ok());
    }

    // ── FinancialSummary ─────────────────────────────────────────────────────

    #[test]
    fn financial_summary_net_flow_computation() {
        let summary = FinancialSummary {
            total_income: Money::ars(dec!(37500.00)),
            total_output: Money::ars(dec!(333500.00)),
            net_flow: Money::ars(dec!(-296000.00)),
            opening_balance: None,
            closing_balance: None,
        };
        assert_eq!(summary.total_income.amount, dec!(37500.00));
        assert_eq!(summary.total_output.amount, dec!(333500.00));
        // net_flow = total_income - total_output
        assert_eq!(summary.net_flow.amount, dec!(-296000.00));
    }

    #[test]
    fn financial_summary_zero_entries() {
        let summary = FinancialSummary {
            total_income: Money::zero(),
            total_output: Money::zero(),
            net_flow: Money::zero(),
            opening_balance: None,
            closing_balance: None,
        };
        assert_eq!(summary.net_flow.amount, Decimal::ZERO);
    }

    // ── IncomeOutputError → AppError conversion ─────────────────────────────

    #[test]
    fn error_converts_to_app_error() {
        let err = IncomeOutputError::AmountMustBePositive {
            amount: Decimal::ZERO,
        };

        // We can't easily verify AppError variant without matching,
        // but we verify the conversion compiles and the message propagates.
        let app_err: crate::shared::error::AppError = err.into();
        match app_err {
            crate::shared::error::AppError::Validation(msg) => {
                assert!(msg.contains("Amount must be greater than zero"));
            }
            other => panic!("Expected Validation, got {:?}", other),
        }
    }

    #[test]
    fn not_found_error_converts() {
        let err = IncomeOutputError::EntryNotFound;
        let app_err: crate::shared::error::AppError = err.into();
        match app_err {
            crate::shared::error::AppError::NotFound(msg) => {
                assert!(msg.contains("Entry not found"));
            }
            other => panic!("Expected NotFound, got {:?}", other),
        }
    }

    #[test]
    fn business_rule_error_converts() {
        let err = IncomeOutputError::PeriodArchived;
        let app_err: crate::shared::error::AppError = err.into();
        match app_err {
            crate::shared::error::AppError::BusinessRule(msg) => {
                assert!(msg.contains("ARCHIVED"));
            }
            other => panic!("Expected BusinessRule, got {:?}", other),
        }
    }

    // ── Domain events ────────────────────────────────────────────────────────

    #[test]
    fn income_created_event_fields() {
        let entry = valid_income_entry();
        let event = IncomeOutputEvent::IncomeCreated {
            entry_id: entry.id,
            direction: entry.direction,
            sub_type: entry.sub_type,
            period_code: entry.period_code.clone(),
            amount: entry.amount.clone(),
            consorcio_id: entry.consorcio_id,
        };
        match event {
            IncomeOutputEvent::IncomeCreated {
                entry_id,
                direction,
                sub_type,
                period_code,
                amount,
                consorcio_id,
            } => {
                assert_eq!(entry_id, entry.id);
                assert_eq!(direction, FlowDirection::Income);
                assert_eq!(sub_type, FlowSubType::IncomeRent);
                assert_eq!(period_code.as_str(), "202603");
                assert_eq!(amount.amount, dec!(15000.00));
                assert_eq!(consorcio_id, entry.consorcio_id);
            }
            _ => panic!("Expected IncomeCreated event"),
        }
    }

    #[test]
    fn output_created_event_fields() {
        let entry = valid_output_entry();
        let event = IncomeOutputEvent::OutputCreated {
            entry_id: entry.id,
            sub_type: entry.sub_type,
            period_code: entry.period_code.clone(),
            amount: entry.amount.clone(),
            consorcio_id: entry.consorcio_id,
        };
        match event {
            IncomeOutputEvent::OutputCreated {
                entry_id,
                sub_type,
                period_code,
                amount,
                consorcio_id,
            } => {
                assert_eq!(entry_id, entry.id);
                assert_eq!(sub_type, FlowSubType::OutputSalaryTemp);
                assert_eq!(period_code.as_str(), "202603");
                assert_eq!(amount.amount, dec!(85000.00));
                assert_eq!(consorcio_id, entry.consorcio_id);
            }
            _ => panic!("Expected OutputCreated event"),
        }
    }

    #[test]
    fn entry_cancelled_event() {
        let event = IncomeOutputEvent::EntryCancelled {
            entry_id: test_id(),
        };
        match event {
            IncomeOutputEvent::EntryCancelled { entry_id } => {
                assert_eq!(entry_id, test_id());
            }
            _ => panic!("Expected EntryCancelled event"),
        }
    }

    #[test]
    fn entry_tagged_event() {
        let tags = vec!["MIGRATE_TO_SALARY_MODULE".to_string()];
        let event = IncomeOutputEvent::EntryTagged {
            entry_id: test_id(),
            tags: tags.clone(),
        };
        match event {
            IncomeOutputEvent::EntryTagged { entry_id, tags: t } => {
                assert_eq!(entry_id, test_id());
                assert_eq!(t, tags);
            }
            _ => panic!("Expected EntryTagged event"),
        }
    }

    // ── Serde round-trip ─────────────────────────────────────────────────────

    #[test]
    fn flow_direction_serde() {
        let json = serde_json::to_string(&FlowDirection::Income).unwrap();
        assert_eq!(json, "\"INCOME\"");
        let parsed: FlowDirection = serde_json::from_str("\"OUTPUT\"").unwrap();
        assert_eq!(parsed, FlowDirection::Output);
    }

    #[test]
    fn flow_sub_type_serde() {
        let json = serde_json::to_string(&FlowSubType::OutputSalaryTemp).unwrap();
        assert_eq!(json, "\"OUTPUT_SALARY_TEMP\"");
        let parsed: FlowSubType = serde_json::from_str("\"INCOME_RENT\"").unwrap();
        assert_eq!(parsed, FlowSubType::IncomeRent);
    }

    #[test]
    fn income_output_status_serde() {
        let json = serde_json::to_string(&IncomeOutputStatus::Active).unwrap();
        assert_eq!(json, "\"ACTIVE\"");
        let parsed: IncomeOutputStatus = serde_json::from_str("\"CANCELLED\"").unwrap();
        assert_eq!(parsed, IncomeOutputStatus::Cancelled);
    }

    #[test]
    fn income_output_serde_roundtrip() {
        let entry = valid_income_entry();
        let json = serde_json::to_string(&entry).unwrap();
        let parsed: IncomeOutput = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.id, entry.id);
        assert_eq!(parsed.amount.amount, entry.amount.amount);
        assert_eq!(parsed.direction, entry.direction);
        assert_eq!(parsed.sub_type, entry.sub_type);
        assert_eq!(parsed.status, entry.status);
        assert_eq!(parsed.hash, entry.hash);
    }

    // ── Cancel already cancelled → error ─────────────────────────────────────

    #[test]
    fn cancel_cancelled_entry_fails() {
        let entry = valid_income_entry();
        let cancelled = entry.cancel().unwrap();
        let result = cancelled.cancel();
        assert!(result.is_err());
    }

    // ── Update Cancelled entry fails ─────────────────────────────────────────

    #[test]
    fn update_cancelled_entry_fails() {
        let entry = valid_income_entry();
        let cancelled = entry.cancel().unwrap();

        let update = IncomeOutputUpdate {
            description: Some("Try update".to_string()),
            ..Default::default()
        };
        let result = cancelled.new_version(&update);
        assert!(matches!(
            result.unwrap_err(),
            IncomeOutputError::AlreadyCancelled
        ));
    }

    // ── No-op update ─────────────────────────────────────────────────────────

    #[test]
    fn empty_update_still_creates_new_version() {
        let entry = valid_income_entry();
        let v2 = entry.new_version(&IncomeOutputUpdate::default()).unwrap();
        assert_eq!(v2.version, 2);
        assert_eq!(v2.amount.amount, entry.amount.amount);
        assert_eq!(v2.description, entry.description);
    }

    // ── Sub_type change in update ────────────────────────────────────────────

    #[test]
    fn update_sub_type_with_same_direction_ok() {
        let entry = valid_income_entry();
        let update = IncomeOutputUpdate {
            sub_type: Some(FlowSubType::IncomeOnDemandService),
            ..Default::default()
        };
        let v2 = entry.new_version(&update).unwrap();
        assert_eq!(v2.sub_type, FlowSubType::IncomeOnDemandService);
    }

    #[test]
    fn update_sub_type_with_mismatched_direction_fails() {
        let entry = valid_income_entry();
        let update = IncomeOutputUpdate {
            sub_type: Some(FlowSubType::OutputSalaryTemp), // mismatch
            ..Default::default()
        };
        let result = entry.new_version(&update);
        assert!(matches!(
            result.unwrap_err(),
            IncomeOutputError::DirectionSubTypeMismatch { .. }
        ));
    }

    // ── All 8 FlowSubType variants success ───────────────────────────────────

    #[test]
    fn all_eight_subtypes_construct_successfully() {
        let test_cases: Vec<(FlowDirection, FlowSubType, &str)> = vec![
            (FlowDirection::Income, FlowSubType::IncomeRent, "Alquiler SUM"),
            (
                FlowDirection::Income,
                FlowSubType::IncomeOnDemandService,
                "Lavandería",
            ),
            (FlowDirection::Income, FlowSubType::IncomeInsurance, "Reintegro"),
            (FlowDirection::Income, FlowSubType::IncomeOther, "Varios"),
            (FlowDirection::Output, FlowSubType::OutputSalaryTemp, "Sueldo"),
            (
                FlowDirection::Output,
                FlowSubType::OutputInvestmentTemp,
                "Plazo fijo",
            ),
            (
                FlowDirection::Output,
                FlowSubType::OutputLegalTemp,
                "Honorarios",
            ),
            (FlowDirection::Output, FlowSubType::OutputOther, "Insumos"),
        ];

        for (idx, (direction, sub_type, desc)) in test_cases.into_iter().enumerate() {
            let id = EntityId::from(Uuid::parse_str(&format!(
                "a1b2c3d4-e5f6-7890-abcd-ef12345678{:02}",
                idx
            ))
            .unwrap());
            let entry = IncomeOutput::new(
                id,
                consorcio_id(),
                yyyymm("202603"),
                direction,
                sub_type,
                NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(),
                Money::ars(dec!(10000.00)),
                desc.to_string(),
                None,
                None,
                vec![],
                user_id(),
                timestamp(),
            )
            .unwrap();

            assert_eq!(entry.direction, direction);
            assert_eq!(entry.sub_type, sub_type);
            assert_eq!(entry.status, IncomeOutputStatus::Active);
            assert!(!entry.hash.is_empty());
        }
    }

    // ── FlowDirection Display/Debug ──────────────────────────────────────────

    #[test]
    fn flow_direction_debug() {
        assert_eq!(format!("{:?}", FlowDirection::Income), "Income");
        assert_eq!(format!("{:?}", FlowDirection::Output), "Output");
    }

    #[test]
    fn income_output_update_default_all_none() {
        let update = IncomeOutputUpdate::default();
        assert!(update.amount.is_none());
        assert!(update.description.is_none());
        assert!(update.date.is_none());
        assert!(update.invoice_id.is_none());
        assert!(update.recibo_id.is_none());
        assert!(update.tags.is_none());
        assert!(update.sub_type.is_none());
    }

    // ── JsonSchema derive verification (compile-time check) ──────────────────

    #[test]
    fn financial_summary_json_schema_generation() {
        let schema = schemars::schema_for!(FinancialSummary);
        let _ = serde_json::to_string(&schema).unwrap();
    }

    #[test]
    fn list_filters_json_schema_generation() {
        let schema = schemars::schema_for!(ListFilters);
        let _ = serde_json::to_string(&schema).unwrap();
    }

    #[test]
    fn income_output_event_json_schema_generation() {
        let schema = schemars::schema_for!(IncomeOutputEvent);
        let _ = serde_json::to_string(&schema).unwrap();
    }

    // ── Invoice/Recibo optional association ──────────────────────────────────

    #[test]
    fn entry_with_invoice_id() {
        let invoice_id = EntityId::from(Uuid::parse_str("f0000001-0000-0000-0000-000000000001").unwrap());
        let entry = IncomeOutput::new(
            test_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Income,
            FlowSubType::IncomeRent,
            NaiveDate::from_ymd_opt(2026, 3, 20).unwrap(),
            Money::ars(dec!(30000.00)),
            "Alquiler con factura".to_string(),
            Some(invoice_id),
            None,
            vec![],
            user_id(),
            timestamp(),
        )
        .unwrap();
        assert_eq!(entry.invoice_id, Some(invoice_id));
    }

    #[test]
    fn entry_with_recibo_id() {
        let recibo_id = EntityId::from(Uuid::parse_str("f0000002-0000-0000-0000-000000000001").unwrap());
        let entry = IncomeOutput::new(
            test_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Income,
            FlowSubType::IncomeOnDemandService,
            NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
            Money::ars(dec!(2000.00)),
            "Pago con recibo".to_string(),
            None,
            Some(recibo_id),
            vec![],
            user_id(),
            timestamp(),
        )
        .unwrap();
        assert_eq!(entry.recibo_id, Some(recibo_id));
    }

    #[test]
    fn entry_without_invoice_id() {
        let entry = valid_income_entry();
        assert_eq!(entry.invoice_id, None);
    }

    // ── update_version updates amount with positive guard ────────────────────

    #[test]
    fn update_with_zero_amount_rejected() {
        let entry = valid_income_entry();
        let update = IncomeOutputUpdate {
            amount: Some(Money::ars(Decimal::ZERO)),
            ..Default::default()
        };
        let result = entry.new_version(&update);
        assert!(matches!(
            result.unwrap_err(),
            IncomeOutputError::AmountMustBePositive { .. }
        ));
    }

    // ── Cross-period summary structure test ──────────────────────────────────

    #[test]
    fn financial_summary_with_balances() {
        let summary = FinancialSummary {
            total_income: Money::ars(dec!(10000.00)),
            total_output: Money::ars(dec!(0.00)),
            net_flow: Money::ars(dec!(10000.00)),
            opening_balance: Some(Money::zero()),
            closing_balance: Some(Money::ars(dec!(10000.00))),
        };
        assert_eq!(summary.opening_balance.unwrap().amount, Decimal::ZERO);
        assert_eq!(summary.closing_balance.unwrap().amount, dec!(10000.00));
    }

    // ── Migration tags preserved when already present ───────────────────────

    #[test]
    fn migration_tag_not_duplicated() {
        let entry = IncomeOutput::new(
            test_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Output,
            FlowSubType::OutputSalaryTemp,
            NaiveDate::from_ymd_opt(2026, 3, 28).unwrap(),
            Money::ars(dec!(85000.00)),
            "Sueldo".to_string(),
            None,
            None,
            vec!["MIGRATE_TO_SALARY_MODULE".to_string()],
            user_id(),
            timestamp(),
        )
        .unwrap();

        // Should still only contain one copy
        let count = entry
            .tags
            .iter()
            .filter(|t| *t == "MIGRATE_TO_SALARY_MODULE")
            .count();
        assert_eq!(count, 1);
    }
}
