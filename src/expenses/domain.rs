use crate::shared::error::AppError;
use crate::shared::types::{CUIT, IvaCondition, Money, Timestamp, YYYYMM};
use async_trait::async_trait;
use chrono::Utc;
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;
use uuid::Uuid;

// ────────────────────────────────────────────────────────────
// Enums
// ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExpenseType {
    Ordinaria,
    Extraordinaria,
}

impl fmt::Display for ExpenseType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExpenseType::Ordinaria => write!(f, "ORDINARIA"),
            ExpenseType::Extraordinaria => write!(f, "EXTRAORDINARIA"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Rejected,
}

impl fmt::Display for ApprovalStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApprovalStatus::Pending => write!(f, "PENDING"),
            ApprovalStatus::Approved => write!(f, "APPROVED"),
            ApprovalStatus::Rejected => write!(f, "REJECTED"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConceptGroup {
    Servicios,
    Mantenimiento,
    Personal,
    Impuestos,
    Seguros,
    Otros,
}

impl ConceptGroup {
    pub fn all() -> [ConceptGroup; 6] {
        [
            ConceptGroup::Servicios,
            ConceptGroup::Mantenimiento,
            ConceptGroup::Personal,
            ConceptGroup::Impuestos,
            ConceptGroup::Seguros,
            ConceptGroup::Otros,
        ]
    }
}

impl fmt::Display for ConceptGroup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConceptGroup::Servicios => write!(f, "SERVICIOS"),
            ConceptGroup::Mantenimiento => write!(f, "MANTENIMIENTO"),
            ConceptGroup::Personal => write!(f, "PERSONAL"),
            ConceptGroup::Impuestos => write!(f, "IMPUESTOS"),
            ConceptGroup::Seguros => write!(f, "SEGUROS"),
            ConceptGroup::Otros => write!(f, "OTROS"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProviderType {
    Individual,
    Company,
}

impl fmt::Display for ProviderType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProviderType::Individual => write!(f, "INDIVIDUAL"),
            ProviderType::Company => write!(f, "COMPANY"),
        }
    }
}

// ────────────────────────────────────────────────────────────
// Error
// ────────────────────────────────────────────────────────────

#[derive(Debug, thiserror::Error)]
pub enum ExpenseError {
    #[error("Expense not found: {0}")]
    NotFound(String),

    // I5: cost > 0
    #[error("cost must be greater than 0.00")]
    CostMustBePositive,

    #[error("cost must be exactly 2 decimal places")]
    CostInvalidPrecision,

    // I6: term constraints
    #[error("term must be between 1 and {total_terms}")]
    TermOutOfRange { total_terms: u16 },

    #[error("total_terms must be at least 1")]
    TotalTermsMustBeAtLeastOne,

    #[error("item cannot be empty")]
    ItemCannotBeEmpty,

    // I2: period immutability
    #[error("Cannot modify expense in CLOSED or ARCHIVED period")]
    PeriodNotOpen,

    #[error("Expense is already deleted")]
    AlreadyDeleted,

    #[error("Cannot update a deleted expense")]
    CannotUpdateDeleted,

    // Approval workflow
    #[error("Cannot approve expense that is already APPROVED")]
    AlreadyApproved,

    #[error("Cannot reject expense that is already REJECTED")]
    AlreadyRejected,

    #[error("Cannot approve a REJECTED expense. Create a new expense entry instead.")]
    CannotApproveRejected,

    #[error("Cannot reject an APPROVED expense")]
    CannotRejectApproved,

    #[error("Only extraordinary expenses can be approved")]
    OnlyExtraordinaryCanBeApproved,

    #[error("Only extraordinary expenses can be rejected")]
    OnlyExtraordinaryCanBeRejected,

    #[error("reason is required for approval")]
    ReasonRequiredForApproval,

    #[error("reason is required for rejection")]
    ReasonRequiredForRejection,

    // Reference validation
    #[error("Category {0} not found")]
    CategoryNotFound(String),

    #[error("Concept {0} not found")]
    ConceptNotFound(String),

    #[error("Provider {0} not found")]
    ProviderNotFound(String),

    #[error("Invoice {0} not found")]
    InvoiceNotFound(String),

    // Hash chain
    #[error("Hash chain broken at version {version}: expected {expected} but stored hash is {stored}")]
    HashChainBroken {
        version: u32,
        expected: String,
        stored: String,
    },

    #[error("Hash verification failed: {0}")]
    HashVerificationFailed(String),

    // Provider errors
    #[error("CUIT {0} has invalid checksum digit")]
    CuitInvalid(String),

    #[error("CUIT must be in format XX-XXXXXXXX-X")]
    CuitFormatInvalid,

    #[error("Provider with CUIT {0} already exists")]
    DuplicateProvider(String),

    #[error("Cannot delete provider referenced by existing expenses")]
    ProviderReferencedByExpenses,

    #[error("contact_email is invalid")]
    InvalidEmail,

    #[error("contact_phone is invalid")]
    InvalidPhone,

    #[error("name cannot be empty")]
    NameCannotBeEmpty,

    #[error("Provider name is required")]
    ProviderNameRequired,

    #[error("Provider CUIT is required")]
    ProviderCuitRequired,

    #[error("Provider iva_condition is required")]
    ProviderIvaRequired,

    #[error("Provider type is required")]
    ProviderTypeRequired,

    #[error("Invalid provider type")]
    InvalidProviderType,

    #[error("Invalid IVA condition")]
    InvalidIvaCondition,

    // Concept errors
    #[error("Concept name is required")]
    ConceptNameRequired,

    #[error("Concept group is required")]
    ConceptGroupRequired,

    #[error("Invalid concept group")]
    InvalidConceptGroup,

    #[error("Concept '{name}' already exists in group {group}")]
    DuplicateConcept { name: String, group: String },

    // Category errors
    #[error("Category name is required")]
    CategoryNameRequired,

    #[error("Category '{0}' already exists")]
    DuplicateCategory(String),

    #[error("Period {0} does not exist")]
    PeriodNotFound(String),

    #[error("Period {period} does not belong to consorcio {consorcio}")]
    PeriodWrongConsorcio { period: String, consorcio: String },

    #[error("Invoice {invoice} does not belong to consorcio {consorcio}")]
    InvoiceWrongConsorcio { invoice: String, consorcio: String },

    #[error("Category {category} does not exist in consorcio {consorcio}")]
    CategoryWrongConsorcio { category: String, consorcio: String },

    #[error("Multi-term expenses must be in consecutive periods. Expected period {expected} but got {got}.")]
    MultiTermNotConsecutive { expected: String, got: String },

    #[error("Term {missing} is missing. Multi-term expenses must not have gaps.")]
    MultiTermGap { missing: u16 },

    #[error("All terms must belong to the same consorcio")]
    MultiTermWrongConsorcio,

    #[error("Term {term} already exists for this multi-term expense group")]
    DuplicateTerm { term: u16 },

    #[error("Database error: {0}")]
    Database(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

impl From<ExpenseError> for AppError {
    fn from(err: ExpenseError) -> Self {
        match &err {
            ExpenseError::NotFound(_) => AppError::NotFound(err.to_string()),
            ExpenseError::HashChainBroken { .. } => AppError::Internal(err.to_string()),
            ExpenseError::HashVerificationFailed(_) => AppError::Internal(err.to_string()),
            ExpenseError::Database(_) => AppError::Database(sqlx::Error::Protocol(err.to_string())),
            ExpenseError::Internal(_) => AppError::Internal(err.to_string()),
            _ => {
                // Determine if it's a validation error (422) or conflict (409)
                if matches!(
                    &err,
                    ExpenseError::AlreadyDeleted
                        | ExpenseError::AlreadyApproved
                        | ExpenseError::AlreadyRejected
                        | ExpenseError::CannotApproveRejected
                        | ExpenseError::CannotRejectApproved
                        | ExpenseError::PeriodNotOpen
                        | ExpenseError::CannotUpdateDeleted
                        | ExpenseError::DuplicateProvider(_)
                        | ExpenseError::ProviderReferencedByExpenses
                        | ExpenseError::DuplicateConcept { .. }
                        | ExpenseError::DuplicateCategory(_)
                        | ExpenseError::DuplicateTerm { .. }
                ) {
                    AppError::Conflict(err.to_string())
                } else {
                    AppError::Validation(err.to_string())
                }
            }
        }
    }
}

// ────────────────────────────────────────────────────────────
// Concept
// ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Concept {
    pub id: Uuid,
    pub name: String,
    pub group: ConceptGroup,
}

impl Concept {
    pub fn new(id: Uuid, name: String, group: ConceptGroup) -> Result<Self, ExpenseError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(ExpenseError::NameCannotBeEmpty);
        }
        Ok(Self {
            id,
            name: trimmed.to_string(),
            group,
        })
    }
}

// ────────────────────────────────────────────────────────────
// Category
// ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Category {
    pub id: Uuid,
    pub name: String,
    pub default_concept_id: Option<Uuid>,
}

impl Category {
    pub fn new(
        id: Uuid,
        name: String,
        default_concept_id: Option<Uuid>,
    ) -> Result<Self, ExpenseError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(ExpenseError::NameCannotBeEmpty);
        }
        Ok(Self {
            id,
            name: trimmed.to_string(),
            default_concept_id,
        })
    }
}

// ────────────────────────────────────────────────────────────
// Provider
// ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Provider {
    pub id: Uuid,
    pub cuit: CUIT,
    pub name: String,
    pub iva_condition: IvaCondition,
    pub provider_type: ProviderType,
    pub contact_email: Option<String>,
    pub contact_phone: Option<String>,
    pub tombstone: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Provider {
    pub fn new(
        id: Uuid,
        cuit: CUIT,
        name: String,
        iva_condition: IvaCondition,
        provider_type: ProviderType,
        contact_email: Option<String>,
        contact_phone: Option<String>,
    ) -> Result<Self, ExpenseError> {
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return Err(ExpenseError::NameCannotBeEmpty);
        }
        // Validate email format if present
        if let Some(ref email) = contact_email {
            if !Self::is_valid_email(email) {
                return Err(ExpenseError::InvalidEmail);
            }
        }
        let now = Utc::now();
        Ok(Self {
            id,
            cuit,
            name: trimmed_name.to_string(),
            iva_condition,
            provider_type,
            contact_email,
            contact_phone,
            tombstone: false,
            created_at: now,
            updated_at: now,
        })
    }

    fn is_valid_email(email: &str) -> bool {
        let trimmed = email.trim();
        if trimmed.is_empty() || !trimmed.contains('@') || !trimmed.contains('.') {
            return false;
        }
        let parts: Vec<&str> = trimmed.split('@').collect();
        if parts.len() != 2 {
            return false;
        }
        let (local, domain) = (parts[0], parts[1]);
        if local.is_empty() || domain.is_empty() {
            return false;
        }
        if !domain.contains('.') {
            return false;
        }
        // Domain must have at least one dot with something after it
        let domain_parts: Vec<&str> = domain.split('.').collect();
        if domain_parts.len() < 2 || domain_parts.last().map_or(true, |tld| tld.len() < 2) {
            return false;
        }
        true
    }

    pub fn update(
        &self,
        name: Option<String>,
        iva_condition: Option<IvaCondition>,
        provider_type: Option<ProviderType>,
        contact_email: Option<Option<String>>,
        contact_phone: Option<Option<String>>,
    ) -> Result<Provider, ExpenseError> {
        let new_name = name.unwrap_or_else(|| self.name.clone());
        let trimmed_name = new_name.trim();
        if trimmed_name.is_empty() {
            return Err(ExpenseError::NameCannotBeEmpty);
        }
        let new_email = contact_email.unwrap_or_else(|| self.contact_email.clone());
        if let Some(ref email) = new_email {
            if !Self::is_valid_email(email) {
                return Err(ExpenseError::InvalidEmail);
            }
        }
        Ok(Provider {
            id: self.id,
            cuit: self.cuit.clone(),
            name: trimmed_name.to_string(),
            iva_condition: iva_condition.unwrap_or(self.iva_condition),
            provider_type: provider_type.unwrap_or(self.provider_type),
            contact_email: new_email,
            contact_phone: contact_phone.unwrap_or_else(|| self.contact_phone.clone()),
            tombstone: self.tombstone,
            created_at: self.created_at,
            updated_at: Utc::now(),
        })
    }

    pub fn tombstone(&self) -> Provider {
        Provider {
            id: self.id,
            cuit: self.cuit.clone(),
            name: self.name.clone(),
            iva_condition: self.iva_condition,
            provider_type: self.provider_type,
            contact_email: self.contact_email.clone(),
            contact_phone: self.contact_phone.clone(),
            tombstone: true,
            created_at: self.created_at,
            updated_at: Utc::now(),
        }
    }
}

// ────────────────────────────────────────────────────────────
// ExpenseUpdate — partial update payload
// ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ExpenseUpdate {
    pub category_id: Option<Uuid>,
    pub concept_id: Option<Uuid>,
    pub item: Option<String>,
    pub term: Option<u16>,
    pub total_terms: Option<u16>,
    pub provider_id: Option<Uuid>,
    pub invoice_id: Option<Option<Uuid>>,
    pub cost: Option<Money>,
    pub period_code: Option<YYYYMM>,
}

// ────────────────────────────────────────────────────────────
// Expense (aggregate root, single version)
// ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Expense {
    pub id: Uuid,
    pub consorcio_id: Uuid,
    pub period_code: YYYYMM,
    pub category_id: Uuid,
    pub concept_id: Uuid,
    pub item: String,
    pub term: u16,
    pub total_terms: u16,
    pub provider_id: Uuid,
    pub invoice_id: Option<Uuid>,
    pub cost: Money,
    pub expense_type: ExpenseType,
    pub approval_status: ApprovalStatus,
    pub hash: String,
    pub version: u32,
    pub created_at: Timestamp,
    pub created_by: Uuid,
    pub tombstone: bool,
}

impl Expense {
    /// Creates a new Expense (version 0, genesis hash).
    pub fn new(
        id: Uuid,
        consorcio_id: Uuid,
        period_code: YYYYMM,
        category_id: Uuid,
        concept_id: Uuid,
        item: String,
        term: u16,
        total_terms: u16,
        provider_id: Uuid,
        invoice_id: Option<Uuid>,
        cost: Money,
        expense_type: ExpenseType,
        created_by: Uuid,
    ) -> Result<Self, ExpenseError> {
        // I5: cost must be > 0
        if !cost.is_positive() {
            return Err(ExpenseError::CostMustBePositive);
        }
        // I6: term >= 1 and term <= total_terms
        if total_terms < 1 {
            return Err(ExpenseError::TotalTermsMustBeAtLeastOne);
        }
        if term < 1 || term > total_terms {
            return Err(ExpenseError::TermOutOfRange { total_terms });
        }
        // item non-empty
        let trimmed_item = item.trim();
        if trimmed_item.is_empty() {
            return Err(ExpenseError::ItemCannotBeEmpty);
        }
        // I3: default approval_status based on expense_type
        let approval_status = match expense_type {
            ExpenseType::Ordinaria => ApprovalStatus::Approved,
            ExpenseType::Extraordinaria => ApprovalStatus::Pending,
        };
        let hash = Self::compute_genesis_hash(&Self::canonical_data_for_hash(
            consorcio_id,
            &period_code,
            category_id,
            concept_id,
            trimmed_item,
            term,
            total_terms,
            provider_id,
            invoice_id,
            &cost,
            expense_type,
            false, // tombstone = false on creation
        ));
        Ok(Self {
            id,
            consorcio_id,
            period_code,
            category_id,
            concept_id,
            item: trimmed_item.to_string(),
            term,
            total_terms,
            provider_id,
            invoice_id,
            cost,
            expense_type,
            approval_status,
            hash,
            version: 0,
            created_at: Utc::now(),
            created_by,
            tombstone: false,
        })
    }

    /// Creates a new Expense with explicit approval_status (for admin override).
    pub fn new_with_status(
        id: Uuid,
        consorcio_id: Uuid,
        period_code: YYYYMM,
        category_id: Uuid,
        concept_id: Uuid,
        item: String,
        term: u16,
        total_terms: u16,
        provider_id: Uuid,
        invoice_id: Option<Uuid>,
        cost: Money,
        expense_type: ExpenseType,
        approval_status: ApprovalStatus,
        created_by: Uuid,
    ) -> Result<Self, ExpenseError> {
        if !cost.is_positive() {
            return Err(ExpenseError::CostMustBePositive);
        }
        if total_terms < 1 {
            return Err(ExpenseError::TotalTermsMustBeAtLeastOne);
        }
        if term < 1 || term > total_terms {
            return Err(ExpenseError::TermOutOfRange { total_terms });
        }
        let trimmed_item = item.trim();
        if trimmed_item.is_empty() {
            return Err(ExpenseError::ItemCannotBeEmpty);
        }
        let hash = Self::compute_genesis_hash(&Self::canonical_data_for_hash(
            consorcio_id,
            &period_code,
            category_id,
            concept_id,
            trimmed_item,
            term,
            total_terms,
            provider_id,
            invoice_id,
            &cost,
            expense_type,
            false,
        ));
        Ok(Self {
            id,
            consorcio_id,
            period_code,
            category_id,
            concept_id,
            item: trimmed_item.to_string(),
            term,
            total_terms,
            provider_id,
            invoice_id,
            cost,
            expense_type,
            approval_status,
            hash,
            version: 0,
            created_at: Utc::now(),
            created_by,
            tombstone: false,
        })
    }

    /// Creates a new version based on an update. Validates invariants and
    /// computes a new hash in the chain: SHA-256(prev_hash + new_canonical_data).
    pub fn next_version(
        &self,
        id: Uuid,
        updates: ExpenseUpdate,
        created_by: Uuid,
    ) -> Result<Expense, ExpenseError> {
        if self.tombstone {
            return Err(ExpenseError::CannotUpdateDeleted);
        }

        let consorcio_id = self.consorcio_id;
        let period_code = updates.period_code.unwrap_or_else(|| self.period_code.clone());
        let category_id = updates.category_id.unwrap_or(self.category_id);
        let concept_id = updates.concept_id.unwrap_or(self.concept_id);
        let item = updates.item.unwrap_or_else(|| self.item.clone());
        let term = updates.term.unwrap_or(self.term);
        let total_terms = updates.total_terms.unwrap_or(self.total_terms);
        let provider_id = updates.provider_id.unwrap_or(self.provider_id);
        let invoice_id = updates.invoice_id.unwrap_or(self.invoice_id);
        let cost = updates.cost.unwrap_or_else(|| self.cost.clone());
        let expense_type = self.expense_type;

        // Re-validate invariants
        if !cost.is_positive() {
            return Err(ExpenseError::CostMustBePositive);
        }
        if total_terms < 1 {
            return Err(ExpenseError::TotalTermsMustBeAtLeastOne);
        }
        if term < 1 || term > total_terms {
            return Err(ExpenseError::TermOutOfRange { total_terms });
        }
        let trimmed_item = item.trim();
        if trimmed_item.is_empty() {
            return Err(ExpenseError::ItemCannotBeEmpty);
        }

        let canonical = Self::canonical_data_for_hash(
            consorcio_id,
            &period_code,
            category_id,
            concept_id,
            trimmed_item,
            term,
            total_terms,
            provider_id,
            invoice_id,
            &cost,
            expense_type,
            self.tombstone, // preserve tombstone (but shouldn't be updating tombstoned)
        );

        let new_hash = Self::compute_version_hash(&self.hash, &canonical);
        let new_version = self.version + 1;

        Ok(Expense {
            id,
            consorcio_id,
            period_code,
            category_id,
            concept_id,
            item: trimmed_item.to_string(),
            term,
            total_terms,
            provider_id,
            invoice_id,
            cost,
            expense_type,
            approval_status: self.approval_status,
            hash: new_hash,
            version: new_version,
            created_at: Utc::now(),
            created_by,
            tombstone: self.tombstone,
        })
    }

    /// Logical deletion: creates a new version with tombstone=true.
    pub fn tombstone(&self, id: Uuid, created_by: Uuid) -> Result<Expense, ExpenseError> {
        if self.tombstone {
            return Err(ExpenseError::AlreadyDeleted);
        }

        let canonical = Self::canonical_data_for_hash(
            self.consorcio_id,
            &self.period_code,
            self.category_id,
            self.concept_id,
            &self.item,
            self.term,
            self.total_terms,
            self.provider_id,
            self.invoice_id,
            &self.cost,
            self.expense_type,
            true, // tombstone = true
        );

        let new_hash = Self::compute_version_hash(&self.hash, &canonical);
        let new_version = self.version + 1;

        Ok(Expense {
            id,
            consorcio_id: self.consorcio_id,
            period_code: self.period_code.clone(),
            category_id: self.category_id,
            concept_id: self.concept_id,
            item: self.item.clone(),
            term: self.term,
            total_terms: self.total_terms,
            provider_id: self.provider_id,
            invoice_id: self.invoice_id,
            cost: self.cost.clone(),
            expense_type: self.expense_type,
            approval_status: self.approval_status,
            hash: new_hash,
            version: new_version,
            created_at: Utc::now(),
            created_by,
            tombstone: true,
        })
    }

    /// Transition Pending → Approved. Only for Extraordinaria.
    pub fn approve(&self) -> Result<Expense, ExpenseError> {
        if self.expense_type != ExpenseType::Extraordinaria {
            return Err(ExpenseError::OnlyExtraordinaryCanBeApproved);
        }
        match self.approval_status {
            ApprovalStatus::Pending => {}
            ApprovalStatus::Approved => return Err(ExpenseError::AlreadyApproved),
            ApprovalStatus::Rejected => return Err(ExpenseError::CannotApproveRejected),
        }
        Ok(Expense {
            id: self.id,
            consorcio_id: self.consorcio_id,
            period_code: self.period_code.clone(),
            category_id: self.category_id,
            concept_id: self.concept_id,
            item: self.item.clone(),
            term: self.term,
            total_terms: self.total_terms,
            provider_id: self.provider_id,
            invoice_id: self.invoice_id,
            cost: self.cost.clone(),
            expense_type: self.expense_type,
            approval_status: ApprovalStatus::Approved,
            hash: self.hash.clone(),
            version: self.version,
            created_at: self.created_at,
            created_by: self.created_by,
            tombstone: self.tombstone,
        })
    }

    /// Transition Pending → Rejected. Only for Extraordinaria.
    pub fn reject(&self) -> Result<Expense, ExpenseError> {
        if self.expense_type != ExpenseType::Extraordinaria {
            return Err(ExpenseError::OnlyExtraordinaryCanBeRejected);
        }
        match self.approval_status {
            ApprovalStatus::Pending => {}
            ApprovalStatus::Approved => return Err(ExpenseError::CannotRejectApproved),
            ApprovalStatus::Rejected => return Err(ExpenseError::AlreadyRejected),
        }
        Ok(Expense {
            id: self.id,
            consorcio_id: self.consorcio_id,
            period_code: self.period_code.clone(),
            category_id: self.category_id,
            concept_id: self.concept_id,
            item: self.item.clone(),
            term: self.term,
            total_terms: self.total_terms,
            provider_id: self.provider_id,
            invoice_id: self.invoice_id,
            cost: self.cost.clone(),
            expense_type: self.expense_type,
            approval_status: ApprovalStatus::Rejected,
            hash: self.hash.clone(),
            version: self.version,
            created_at: self.created_at,
            created_by: self.created_by,
            tombstone: self.tombstone,
        })
    }

    /// Build the canonical string representation for hashing.
    /// Includes all data fields in a deterministic order.
    fn canonical_data_for_hash(
        consorcio_id: Uuid,
        period_code: &YYYYMM,
        category_id: Uuid,
        concept_id: Uuid,
        item: &str,
        term: u16,
        total_terms: u16,
        provider_id: Uuid,
        invoice_id: Option<Uuid>,
        cost: &Money,
        expense_type: ExpenseType,
        tombstone: bool,
    ) -> String {
        let invoice_str = invoice_id
            .map(|id| id.to_string())
            .unwrap_or_else(|| "none".to_string());
        format!(
            "consorcio_id:{consorcio_id}\
             |period_code:{period_code}\
             |category_id:{category_id}\
             |concept_id:{concept_id}\
             |item:{item}\
             |term:{term}\
             |total_terms:{total_terms}\
             |provider_id:{provider_id}\
             |invoice_id:{invoice_str}\
             |cost:{cost}\
             |expense_type:{expense_type}\
             |tombstone:{tombstone}",
            consorcio_id = consorcio_id,
            period_code = period_code,
            category_id = category_id,
            concept_id = concept_id,
            item = item,
            term = term,
            total_terms = total_terms,
            provider_id = provider_id,
            invoice_str = invoice_str,
            cost = cost.amount,
            expense_type = expense_type,
            tombstone = tombstone,
        )
    }

    /// Compute SHA-256 genesis hash: SHA-256("GENESIS" + canonical_data).
    fn compute_genesis_hash(canonical_data: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"GENESIS");
        hasher.update(canonical_data.as_bytes());
        hex::encode(hasher.finalize())
    }

    /// Compute SHA-256 version hash: SHA-256(prev_hash + canonical_data).
    fn compute_version_hash(prev_hash: &str, canonical_data: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(prev_hash.as_bytes());
        hasher.update(canonical_data.as_bytes());
        hex::encode(hasher.finalize())
    }

    /// Verify the hash chain integrity across a sequence of expense versions.
    /// Expects versions sorted by version number ascending, starting from 0.
    pub fn verify_chain(versions: &[Expense]) -> Result<(), ExpenseError> {
        if versions.is_empty() {
            return Err(ExpenseError::HashVerificationFailed(
                "No versions to verify".into(),
            ));
        }

        let mut prev_hash: Option<String> = None;
        for (idx, version) in versions.iter().enumerate() {
            if version.version as usize != idx {
                return Err(ExpenseError::HashVerificationFailed(format!(
                    "Version number gap: expected version {} but found version {}",
                    idx, version.version
                )));
            }

            let canonical = Self::canonical_data_for_hash(
                version.consorcio_id,
                &version.period_code,
                version.category_id,
                version.concept_id,
                &version.item,
                version.term,
                version.total_terms,
                version.provider_id,
                version.invoice_id,
                &version.cost,
                version.expense_type,
                version.tombstone,
            );

            let expected_hash = if let Some(ref ph) = prev_hash {
                Self::compute_version_hash(ph, &canonical)
            } else {
                Self::compute_genesis_hash(&canonical)
            };

            if expected_hash != version.hash {
                return Err(ExpenseError::HashChainBroken {
                    version: version.version,
                    expected: expected_hash,
                    stored: version.hash.clone(),
                });
            }
            prev_hash = Some(version.hash.clone());
        }

        Ok(())
    }

    /// Verify the hash of the current expense against what it should be given a previous hash.
    /// For genesis (prev_hash is None), verifies against genesis hash.
    /// For updates, verifies against SHA-256(prev_hash + canonical_data).
    pub fn verify_hash(&self, prev_hash: Option<&str>) -> Result<(), ExpenseError> {
        let canonical = Self::canonical_data_for_hash(
            self.consorcio_id,
            &self.period_code,
            self.category_id,
            self.concept_id,
            &self.item,
            self.term,
            self.total_terms,
            self.provider_id,
            self.invoice_id,
            &self.cost,
            self.expense_type,
            self.tombstone,
        );

        let expected = if let Some(ph) = prev_hash {
            Self::compute_version_hash(ph, &canonical)
        } else {
            Self::compute_genesis_hash(&canonical)
        };

        if expected != self.hash {
            return Err(ExpenseError::HashChainBroken {
                version: self.version,
                expected,
                stored: self.hash.clone(),
            });
        }
        Ok(())
    }

    /// Check if this expense can be modified (period must be OPEN, not tombstoned).
    pub fn can_modify(&self, period_open: bool) -> Result<(), ExpenseError> {
        if self.tombstone {
            return Err(ExpenseError::AlreadyDeleted);
        }
        if !period_open {
            return Err(ExpenseError::PeriodNotOpen);
        }
        Ok(())
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.amount, self.currency)
    }
}

// ────────────────────────────────────────────────────────────
// Repository Traits
// ────────────────────────────────────────────────────────────

#[async_trait]
pub trait ConceptRepository: Send + Sync {
    async fn find_by_id(&self, id: &Uuid) -> Result<Option<Concept>, ExpenseError>;
    async fn find_by_name_and_group(
        &self,
        name: &str,
        group: ConceptGroup,
    ) -> Result<Option<Concept>, ExpenseError>;
    async fn list_all(&self) -> Result<Vec<Concept>, ExpenseError>;
    async fn list_by_group(&self, group: ConceptGroup) -> Result<Vec<Concept>, ExpenseError>;
    async fn save(&self, concept: &Concept) -> Result<(), ExpenseError>;
}

#[async_trait]
pub trait CategoryRepository: Send + Sync {
    async fn find_by_id(&self, id: &Uuid) -> Result<Option<Category>, ExpenseError>;
    async fn find_by_name(&self, name: &str) -> Result<Option<Category>, ExpenseError>;
    async fn list_all(&self) -> Result<Vec<Category>, ExpenseError>;
    async fn save(&self, category: &Category) -> Result<(), ExpenseError>;
}

#[async_trait]
pub trait ProviderRepository: Send + Sync {
    async fn find_by_id(&self, id: &Uuid) -> Result<Option<Provider>, ExpenseError>;
    async fn find_by_cuit(&self, cuit: &CUIT) -> Result<Option<Provider>, ExpenseError>;
    async fn list_all(&self) -> Result<Vec<Provider>, ExpenseError>;
    async fn save(&self, provider: &Provider) -> Result<(), ExpenseError>;
    async fn exists_expense_reference(&self, provider_id: &Uuid) -> Result<bool, ExpenseError>;
}

/// Filters for listing expenses.
#[derive(Debug, Clone, Default)]
pub struct ExpenseFilters {
    pub period_code: Option<YYYYMM>,
    pub expense_type: Option<ExpenseType>,
    pub concept_id: Option<Uuid>,
    pub provider_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub approval_status: Option<ApprovalStatus>,
    pub include_deleted: bool,
    pub include_archived: bool,
}

#[async_trait]
pub trait ExpenseRepository: Send + Sync {
    /// Find the latest version of an expense by its logical id.
    async fn find_by_id(&self, id: &Uuid) -> Result<Option<Expense>, ExpenseError>;
    /// Find a specific version of an expense.
    async fn find_version(&self, id: &Uuid, version: u32) -> Result<Option<Expense>, ExpenseError>;
    /// List all versions of an expense (ordered by version ascending).
    async fn list_versions(&self, id: &Uuid) -> Result<Vec<Expense>, ExpenseError>;
    /// List expenses with optional filters (returns latest version of each).
    async fn list(&self, filters: &ExpenseFilters) -> Result<Vec<Expense>, ExpenseError>;
    /// Persist a new version row (append-only).
    async fn save(&self, expense: &Expense) -> Result<(), ExpenseError>;
}

// ────────────────────────────────────────────────────────────
// Domain Events
// ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "event_type", rename_all = "snake_case")]
pub enum ExpenseEvent {
    ExpenseCreated {
        expense_id: Uuid,
        consorcio_id: Uuid,
        period_code: String,
        amount: Decimal,
        expense_type: ExpenseType,
        version: u32,
    },
    ExpenseUpdated {
        expense_id: Uuid,
        previous_version: u32,
        new_version: u32,
        changed_fields: Vec<String>,
    },
    ExpenseTombstoned {
        expense_id: Uuid,
        version: u32,
    },
    ExpenseApproved {
        expense_id: Uuid,
        approved_by: Uuid,
        reason: String,
        acta_reference: Option<String>,
    },
    ExpenseRejected {
        expense_id: Uuid,
        rejected_by: Uuid,
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    // ────────────────────────────────────────────────────────
    // Test helpers
    // ────────────────────────────────────────────────────────

    fn test_cuit() -> CUIT {
        // Valid CUIT: 30-54678219-7
        CUIT::new("30546782197".to_string()).unwrap()
    }

    fn test_cuit_alt() -> CUIT {
        // Valid CUIT: 30-12345678-1 → checksum computed
        CUIT::new("30123456781".to_string()).unwrap()
    }

    fn test_period() -> YYYYMM {
        YYYYMM::new("202601".to_string()).unwrap()
    }

    fn test_uuids() -> (Uuid, Uuid, Uuid, Uuid) {
        (
            Uuid::parse_str("11111111-1111-1111-1111-111111111111").unwrap(),
            Uuid::parse_str("22222222-2222-2222-2222-222222222222").unwrap(),
            Uuid::parse_str("33333333-3333-3333-3333-333333333333").unwrap(),
            Uuid::parse_str("44444444-4444-4444-4444-444444444444").unwrap(),
        )
    }

    fn test_money(amount: Decimal) -> Money {
        Money::ars(amount)
    }

    // ────────────────────────────────────────────────────────
    // Concept tests
    // ────────────────────────────────────────────────────────

    #[test]
    fn concept_creation_valid() {
        let id = Uuid::new_v4();
        let c = Concept::new(id, "Luz".into(), ConceptGroup::Servicios).unwrap();
        assert_eq!(c.name, "Luz");
        assert_eq!(c.group, ConceptGroup::Servicios);
    }

    #[test]
    fn concept_name_cannot_be_empty() {
        let id = Uuid::new_v4();
        let result = Concept::new(id, "".into(), ConceptGroup::Servicios);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("name cannot be empty"));
    }

    #[test]
    fn concept_name_whitespace_only_rejected() {
        let id = Uuid::new_v4();
        let result = Concept::new(id, "   ".into(), ConceptGroup::Servicios);
        assert!(result.is_err());
    }

    #[test]
    fn concept_name_trimmed_on_creation() {
        let id = Uuid::new_v4();
        let c = Concept::new(id, "  Luz  ".into(), ConceptGroup::Servicios).unwrap();
        assert_eq!(c.name, "Luz");
    }

    #[test]
    fn all_concept_groups_valid() {
        let id = Uuid::new_v4();
        for group in ConceptGroup::all() {
            let c = Concept::new(id, "Test".into(), group).unwrap();
            assert_eq!(c.group, group);
        }
    }

    // ────────────────────────────────────────────────────────
    // Category tests
    // ────────────────────────────────────────────────────────

    #[test]
    fn category_creation_with_default_concept() {
        let id = Uuid::new_v4();
        let concept_id = Uuid::new_v4();
        let c = Category::new(id, "Servicios Públicos".into(), Some(concept_id)).unwrap();
        assert_eq!(c.name, "Servicios Públicos");
        assert_eq!(c.default_concept_id, Some(concept_id));
    }

    #[test]
    fn category_creation_without_default_concept() {
        let id = Uuid::new_v4();
        let c = Category::new(id, "Mantenimiento".into(), None).unwrap();
        assert_eq!(c.name, "Mantenimiento");
        assert!(c.default_concept_id.is_none());
    }

    #[test]
    fn category_name_cannot_be_empty() {
        let id = Uuid::new_v4();
        let result = Category::new(id, "".into(), None);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("name cannot be empty"));
    }

    #[test]
    fn category_name_trimmed() {
        let id = Uuid::new_v4();
        let c = Category::new(id, "  Categoria  ".into(), None).unwrap();
        assert_eq!(c.name, "Categoria");
    }

    // ────────────────────────────────────────────────────────
    // Provider tests
    // ────────────────────────────────────────────────────────

    #[test]
    fn provider_creation_with_full_data() {
        let id = Uuid::new_v4();
        let p = Provider::new(
            id,
            test_cuit(),
            "EDENOR S.A.".into(),
            IvaCondition::ResponsableInscripto,
            ProviderType::Company,
            Some("facturas@edenor.com.ar".into()),
            Some("011-4346-5000".into()),
        )
        .unwrap();
        assert_eq!(p.name, "EDENOR S.A.");
        assert_eq!(p.provider_type, ProviderType::Company);
        assert_eq!(p.contact_email, Some("facturas@edenor.com.ar".to_string()));
        assert_eq!(p.tombstone, false);
    }

    #[test]
    fn provider_creation_minimal_data() {
        let id = Uuid::new_v4();
        let p = Provider::new(
            id,
            test_cuit(),
            "Servicios S.A.".into(),
            IvaCondition::ResponsableInscripto,
            ProviderType::Company,
            None,
            None,
        )
        .unwrap();
        assert_eq!(p.name, "Servicios S.A.");
        assert!(p.contact_email.is_none());
        assert!(p.contact_phone.is_none());
    }

    #[test]
    fn provider_individual_type() {
        let id = Uuid::new_v4();
        let p = Provider::new(
            id,
            test_cuit_alt(),
            "Juan Pérez".into(),
            IvaCondition::Monotributista,
            ProviderType::Individual,
            None,
            Some("11-5555-0123".into()),
        )
        .unwrap();
        assert_eq!(p.provider_type, ProviderType::Individual);
    }

    #[test]
    fn provider_empty_name_rejected() {
        let id = Uuid::new_v4();
        let result = Provider::new(
            id,
            test_cuit(),
            "".into(),
            IvaCondition::ResponsableInscripto,
            ProviderType::Company,
            None,
            None,
        );
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("name cannot be empty"));
    }

    #[test]
    fn provider_invalid_email_rejected() {
        let id = Uuid::new_v4();
        let result = Provider::new(
            id,
            test_cuit(),
            "Bad Email S.A.".into(),
            IvaCondition::ResponsableInscripto,
            ProviderType::Company,
            Some("not-an-email".into()),
            None,
        );
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("contact_email is invalid"));
    }

    #[test]
    fn provider_email_without_at_rejected() {
        let id = Uuid::new_v4();
        let result = Provider::new(
            id,
            test_cuit(),
            "Test".into(),
            IvaCondition::ResponsableInscripto,
            ProviderType::Company,
            Some("noatsign.com".into()),
            None,
        );
        assert!(result.is_err());
    }

    #[test]
    fn provider_valid_email_with_subdomain() {
        let id = Uuid::new_v4();
        let p = Provider::new(
            id,
            test_cuit(),
            "Test".into(),
            IvaCondition::ResponsableInscripto,
            ProviderType::Company,
            Some("user@sub.domain.com.ar".into()),
            None,
        )
        .unwrap();
        assert_eq!(p.contact_email, Some("user@sub.domain.com.ar".to_string()));
    }

    #[test]
    fn provider_update_contact_phone() {
        let id = Uuid::new_v4();
        let p = Provider::new(
            id,
            test_cuit(),
            "Test S.A.".into(),
            IvaCondition::ResponsableInscripto,
            ProviderType::Company,
            None,
            Some("011-0000-0000".into()),
        )
        .unwrap();
        let updated = p
            .update(
                None,
                None,
                None,
                None,
                Some(Some("011-9999-8888".into())),
            )
            .unwrap();
        assert_eq!(updated.contact_phone, Some("011-9999-8888".to_string()));
        assert!(updated.updated_at > p.updated_at);
    }

    #[test]
    fn provider_tombstone() {
        let id = Uuid::new_v4();
        let p = Provider::new(
            id,
            test_cuit(),
            "Test S.A.".into(),
            IvaCondition::ResponsableInscripto,
            ProviderType::Company,
            None,
            None,
        )
        .unwrap();
        let t = p.tombstone();
        assert!(t.tombstone);
        assert_eq!(t.name, p.name);
    }

    // ────────────────────────────────────────────────────────
    // Expense: creation (I3, I5, I6)
    // ────────────────────────────────────────────────────────

    #[test]
    fn expense_creation_ordinary_auto_approved() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Factura de luz enero".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(15300.50)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        assert_eq!(e.expense_type, ExpenseType::Ordinaria);
        assert_eq!(e.approval_status, ApprovalStatus::Approved);
        assert_eq!(e.version, 0);
        assert!(!e.tombstone);
        assert_eq!(e.hash.len(), 64); // SHA-256 hex = 64 chars
        assert!(e.hash.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn expense_creation_extraordinary_auto_pending() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Reparación ascensor".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(250000.00)),
            ExpenseType::Extraordinaria,
            created_by,
        )
        .unwrap();
        assert_eq!(e.expense_type, ExpenseType::Extraordinaria);
        assert_eq!(e.approval_status, ApprovalStatus::Pending);
    }

    #[test]
    fn expense_creation_with_explicit_approval_status() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new_with_status(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Cambio cañerías".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(450000.00)),
            ExpenseType::Extraordinaria,
            ApprovalStatus::Approved,
            created_by,
        )
        .unwrap();
        assert_eq!(e.approval_status, ApprovalStatus::Approved);
    }

    #[test]
    fn expense_creation_with_invoice_id() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let inv_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Limpieza mensual".into(),
            1,
            1,
            prov_id,
            Some(inv_id),
            test_money(dec!(45000.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        assert_eq!(e.invoice_id, Some(inv_id));
    }

    #[test]
    fn expense_cost_zero_rejected() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let result = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Free item".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(0.00)),
            ExpenseType::Ordinaria,
            created_by,
        );
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("cost must be greater than 0.00"));
    }

    #[test]
    fn expense_cost_negative_rejected() {
        let (cat_id, con_id, prod_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let result = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Credit item".into(),
            1,
            1,
            prod_id,
            None,
            test_money(dec!(-100.00)),
            ExpenseType::Ordinaria,
            created_by,
        );
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("cost must be greater than 0.00"));
    }

    #[test]
    fn expense_very_large_cost_accepted() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Major renovation".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(999999999.99)),
            ExpenseType::Extraordinaria,
            created_by,
        )
        .unwrap();
        assert_eq!(e.cost.amount, dec!(999999999.99));
    }

    // ────────────────────────────────────────────────────────
    // Expense: item validation
    // ────────────────────────────────────────────────────────

    #[test]
    fn expense_empty_item_rejected() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let result = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        );
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("item cannot be empty"));
    }

    #[test]
    fn expense_whitespace_item_rejected() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let result = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "   ".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        );
        assert!(result.is_err());
    }

    #[test]
    fn expense_item_trimmed() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "  Factura luz  ".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        assert_eq!(e.item, "Factura luz");
    }

    // ────────────────────────────────────────────────────────
    // Expense: term validation (I6)
    // ────────────────────────────────────────────────────────

    #[test]
    fn expense_single_term_valid() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Arreglo menor".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(50000.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        assert_eq!(e.term, 1);
        assert_eq!(e.total_terms, 1);
    }

    #[test]
    fn expense_multi_term_first_installment() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Pintura edificio".into(),
            1,
            3,
            prov_id,
            None,
            test_money(dec!(900000.00)),
            ExpenseType::Extraordinaria,
            created_by,
        )
        .unwrap();
        assert_eq!(e.term, 1);
        assert_eq!(e.total_terms, 3);
    }

    #[test]
    fn expense_multi_term_final_installment() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Pintura edificio".into(),
            3,
            3,
            prov_id,
            None,
            test_money(dec!(300000.00)),
            ExpenseType::Extraordinaria,
            created_by,
        )
        .unwrap();
        assert_eq!(e.term, 3);
    }

    #[test]
    fn expense_term_zero_rejected() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let result = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Invalid term".into(),
            0,
            1,
            prov_id,
            None,
            test_money(dec!(10000.00)),
            ExpenseType::Ordinaria,
            created_by,
        );
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("term must be between 1 and"));
    }

    #[test]
    fn expense_term_exceeds_total_terms() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let result = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Invalid term".into(),
            2,
            1,
            prov_id,
            None,
            test_money(dec!(10000.00)),
            ExpenseType::Ordinaria,
            created_by,
        );
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("term must be between 1 and 1"));
    }

    #[test]
    fn expense_total_terms_zero_rejected() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let result = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Zero terms".into(),
            1,
            0,
            prov_id,
            None,
            test_money(dec!(10000.00)),
            ExpenseType::Ordinaria,
            created_by,
        );
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("total_terms must be at least 1"));
    }

    #[test]
    fn expense_term_100_total_10_rejected() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let result = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Invalid term".into(),
            100,
            10,
            prov_id,
            None,
            test_money(dec!(10000.00)),
            ExpenseType::Ordinaria,
            created_by,
        );
        assert!(result.is_err());
    }

    #[test]
    fn expense_max_total_terms_accepted() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Obra mayor 60 meses".into(),
            1,
            60,
            prov_id,
            None,
            test_money(dec!(6000000.00)),
            ExpenseType::Extraordinaria,
            created_by,
        )
        .unwrap();
        assert_eq!(e.total_terms, 60);
    }

    // ────────────────────────────────────────────────────────
    // Expense: hash chain (I13)
    // ────────────────────────────────────────────────────────

    #[test]
    fn expense_genesis_hash_is_64_hex_chars() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Original item".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(10000.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        assert_eq!(e.hash.len(), 64);
        assert!(e.hash.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn expense_deterministic_hash_same_data() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e1 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Same item".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        // Same fields but different id should produce same hash (id is not in canonical data)
        let e2 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Same item".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        // Id is NOT in canonical data, so hashes should match for identical data
        assert_eq!(e1.hash, e2.hash);
    }

    #[test]
    fn expense_different_data_different_hash() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e1 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Item A".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let e2 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Item B".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        assert_ne!(e1.hash, e2.hash);
    }

    #[test]
    fn expense_first_version_verify_self() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Check".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        // Genesis verification: no previous hash
        assert!(e.verify_hash(None).is_ok());
    }

    #[test]
    fn expense_next_version_hash_chain_correct() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let v0 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Original item".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(10000.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();

        let v1 = v0
            .next_version(
                Uuid::new_v4(),
                ExpenseUpdate {
                    cost: Some(test_money(dec!(15000.00))),
                    item: Some("Updated item".into()),
                    ..Default::default()
                },
                created_by,
            )
            .unwrap();
        assert_eq!(v1.version, 1);
        assert_eq!(v1.cost.amount, dec!(15000.00));
        assert_eq!(v1.item, "Updated item");
        // v1 hash should be different from v0
        assert_ne!(v0.hash, v1.hash);
        // v1 should verify against v0's hash
        assert!(v1.verify_hash(Some(&v0.hash)).is_ok());
    }

    #[test]
    fn expense_multiple_sequential_updates_correct_chain() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let v0 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Original".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(10000.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();

        let v1 = v0
            .next_version(
                Uuid::new_v4(),
                ExpenseUpdate {
                    cost: Some(test_money(dec!(20000.00))),
                    ..Default::default()
                },
                created_by,
            )
            .unwrap();
        let v2 = v1
            .next_version(
                Uuid::new_v4(),
                ExpenseUpdate {
                    item: Some("Third update".into()),
                    ..Default::default()
                },
                created_by,
            )
            .unwrap();
        let v3 = v2
            .next_version(
                Uuid::new_v4(),
                ExpenseUpdate {
                    cost: Some(test_money(dec!(30000.00))),
                    ..Default::default()
                },
                created_by,
            )
            .unwrap();

        assert_eq!(v0.version, 0);
        assert_eq!(v1.version, 1);
        assert_eq!(v2.version, 2);
        assert_eq!(v3.version, 3);

        // Verify chain
        assert!(Expense::verify_chain(&[v0.clone(), v1.clone(), v2.clone(), v3.clone()]).is_ok());
    }

    #[test]
    fn expense_verify_chain_detects_tampered_hash() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let v0 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Tamper test".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let v1 = v0
            .next_version(
                Uuid::new_v4(),
                ExpenseUpdate {
                    cost: Some(test_money(dec!(200.00))),
                    ..Default::default()
                },
                created_by,
            )
            .unwrap();

        // Tamper: modify v1's hash
        let mut v1_tampered = v1.clone();
        v1_tampered.hash = "0000000000000000000000000000000000000000000000000000000000000000".into();

        let result = Expense::verify_chain(&[v0.clone(), v1_tampered]);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("Hash chain broken"));
    }

    #[test]
    fn expense_verify_chain_empty_versions_error() {
        let result = Expense::verify_chain(&[]);
        assert!(result.is_err());
    }

    #[test]
    fn expense_verify_chain_version_gap_detected() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let v0 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Gap test".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let mut v2_bad = v0
            .next_version(
                Uuid::new_v4(),
                ExpenseUpdate {
                    cost: Some(test_money(dec!(200.00))),
                    ..Default::default()
                },
                created_by,
            )
            .unwrap();
        // Artificially set version to 2 (skipping 1)
        // Note: this is impossible via public API, but tests the verification logic
        let canonical = Expense::canonical_data_for_hash(
            v2_bad.consorcio_id,
            &v2_bad.period_code,
            v2_bad.category_id,
            v2_bad.concept_id,
            &v2_bad.item,
            v2_bad.term,
            v2_bad.total_terms,
            v2_bad.provider_id,
            v2_bad.invoice_id,
            &v2_bad.cost,
            v2_bad.expense_type,
            v2_bad.tombstone,
        );
        v2_bad.version = 2;
        v2_bad.hash = Expense::compute_version_hash(&v0.hash, &canonical);

        let result = Expense::verify_chain(&[v0.clone(), v2_bad]);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Version number gap"));
    }

    #[test]
    fn expense_all_versions_retained_unique_hashes() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let v0 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Version test".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let v1 = v0
            .next_version(
                Uuid::new_v4(),
                ExpenseUpdate {
                    item: Some("V1".into()),
                    ..Default::default()
                },
                created_by,
            )
            .unwrap();
        let v2 = v1
            .next_version(
                Uuid::new_v4(),
                ExpenseUpdate {
                    item: Some("V2".into()),
                    ..Default::default()
                },
                created_by,
            )
            .unwrap();
        let v3 = v2
            .next_version(
                Uuid::new_v4(),
                ExpenseUpdate {
                    item: Some("V3".into()),
                    ..Default::default()
                },
                created_by,
            )
            .unwrap();
        let v4 = v3
            .next_version(
                Uuid::new_v4(),
                ExpenseUpdate {
                    item: Some("V4".into()),
                    ..Default::default()
                },
                created_by,
            )
            .unwrap();

        // All hashes unique
        let mut hashes = std::collections::HashSet::new();
        for v in &[&v0, &v1, &v2, &v3, &v4] {
            assert!(hashes.insert(v.hash.clone()), "Duplicate hash at version {}", v.version);
        }
    }

    #[test]
    fn expense_hash_chain_is_per_expense_not_global() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let e7 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Chain A".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let e8 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Chain B".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(200.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();

        let e7_v1 = e7
            .next_version(
                Uuid::new_v4(),
                ExpenseUpdate {
                    item: Some("Updated A".into()),
                    ..Default::default()
                },
                created_by,
            )
            .unwrap();

        // e7_v1 should chain from e7, not from e8
        assert!(e7_v1.verify_hash(Some(&e7.hash)).is_ok());
        assert!(e7_v1.verify_hash(Some(&e8.hash)).is_err());

        // e8 should still verify against itself (genesis)
        assert!(e8.verify_hash(None).is_ok());
    }

    // ────────────────────────────────────────────────────────
    // Expense: tombstone (I14)
    // ────────────────────────────────────────────────────────

    #[test]
    fn expense_tombstone_creates_new_version() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let v0 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Tombstone test".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();

        let v1 = v0.tombstone(Uuid::new_v4(), created_by).unwrap();
        assert_eq!(v1.version, 1);
        assert!(v1.tombstone);
        assert_ne!(v0.hash, v1.hash);
        // Version 1 hash includes tombstone=true
        assert!(v1.verify_hash(Some(&v0.hash)).is_ok());
    }

    #[test]
    fn expense_cannot_tombstone_already_tombstoned() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let v0 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Double tomb".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let v1 = v0.tombstone(Uuid::new_v4(), created_by).unwrap();
        let result = v1.tombstone(Uuid::new_v4(), created_by);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("already deleted"));
    }

    #[test]
    fn expense_tombstone_hash_chain_includes_tombstone() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let v0 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Tomb chain".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(500.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let v1 = v0
            .next_version(
                Uuid::new_v4(),
                ExpenseUpdate {
                    item: Some("Updated".into()),
                    ..Default::default()
                },
                created_by,
            )
            .unwrap();
        let v2 = v1.tombstone(Uuid::new_v4(), created_by).unwrap();

        assert_eq!(v2.version, 2);
        assert!(v2.tombstone);
        assert!(Expense::verify_chain(&[v0, v1, v2]).is_ok());
    }

    // ────────────────────────────────────────────────────────
    // Expense: approval workflow
    // ────────────────────────────────────────────────────────

    #[test]
    fn expense_approve_pending_to_approved() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Approve me".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(350000.00)),
            ExpenseType::Extraordinaria,
            created_by,
        )
        .unwrap();
        assert_eq!(e.approval_status, ApprovalStatus::Pending);

        let approved = e.approve().unwrap();
        assert_eq!(approved.approval_status, ApprovalStatus::Approved);
    }

    #[test]
    fn expense_reject_pending_to_rejected() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Reject me".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(150000.00)),
            ExpenseType::Extraordinaria,
            created_by,
        )
        .unwrap();
        assert_eq!(e.approval_status, ApprovalStatus::Pending);

        let rejected = e.reject().unwrap();
        assert_eq!(rejected.approval_status, ApprovalStatus::Rejected);
    }

    #[test]
    fn expense_cannot_approve_already_approved() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Already approved".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Extraordinaria,
            created_by,
        )
        .unwrap();
        let approved = e.approve().unwrap();
        let result = approved.approve();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("already APPROVED"));
    }

    #[test]
    fn expense_cannot_reject_already_rejected() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Already rejected".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Extraordinaria,
            created_by,
        )
        .unwrap();
        let rejected = e.reject().unwrap();
        let result = rejected.reject();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("already REJECTED"));
    }

    #[test]
    fn expense_cannot_approve_rejected() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Rejected then approve".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Extraordinaria,
            created_by,
        )
        .unwrap();
        let rejected = e.reject().unwrap();
        let result = rejected.approve();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Cannot approve a REJECTED expense"));
    }

    #[test]
    fn expense_cannot_reject_approved() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Approved then reject".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Extraordinaria,
            created_by,
        )
        .unwrap();
        let approved = e.approve().unwrap();
        let result = approved.reject();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Cannot reject an APPROVED expense"));
    }

    #[test]
    fn expense_cannot_approve_ordinary() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Ordinary approve".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let result = e.approve();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Only extraordinary expenses can be approved"));
    }

    #[test]
    fn expense_cannot_reject_ordinary() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Ordinary reject".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let result = e.reject();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Only extraordinary expenses can be rejected"));
    }

    #[test]
    fn expense_approve_preserves_hash_and_version() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Hash stable".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Extraordinaria,
            created_by,
        )
        .unwrap();
        let original_hash = e.hash.clone();
        let original_version = e.version;

        let approved = e.approve().unwrap();
        assert_eq!(approved.hash, original_hash);
        assert_eq!(approved.version, original_version);
    }

    // ────────────────────────────────────────────────────────
    // Expense: can_modify checks
    // ────────────────────────────────────────────────────────

    #[test]
    fn expense_can_modify_when_period_open_and_not_tombstoned() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Modifiable".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        assert!(e.can_modify(true).is_ok());
    }

    #[test]
    fn expense_cannot_modify_when_period_closed() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Closed period".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let result = e.can_modify(false);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("CLOSED or ARCHIVED"));
    }

    #[test]
    fn expense_cannot_modify_when_tombstoned() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Tombstoned".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let t = e.tombstone(Uuid::new_v4(), created_by).unwrap();
        let result = t.can_modify(true);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("already deleted"));
    }

    #[test]
    fn expense_update_tombstoned_rejected() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let e = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Tombstoned update".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let t = e.tombstone(Uuid::new_v4(), created_by).unwrap();
        let result = t.next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                cost: Some(test_money(dec!(500.00))),
                ..Default::default()
            },
            created_by,
        );
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Cannot update a deleted expense"));
    }

    // ────────────────────────────────────────────────────────
    // Expense: next_version edge cases
    // ────────────────────────────────────────────────────────

    #[test]
    fn expense_next_version_preserves_unchanged_fields() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let v0 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Original".into(),
            2,
            3,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let v1 = v0
            .next_version(
                Uuid::new_v4(),
                ExpenseUpdate {
                    item: Some("New desc".into()),
                    ..Default::default()
                },
                created_by,
            )
            .unwrap();
        assert_eq!(v1.cost.amount, v0.cost.amount);
        assert_eq!(v1.term, v0.term);
        assert_eq!(v1.total_terms, v0.total_terms);
        assert_eq!(v1.concept_id, v0.concept_id);
        assert_eq!(v1.item, "New desc");
    }

    #[test]
    fn expense_next_version_revalidates_cost() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let v0 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Revalidate".into(),
            1,
            1,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let result = v0.next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                cost: Some(test_money(dec!(0.00))),
                ..Default::default()
            },
            created_by,
        );
        assert!(result.is_err());
    }

    #[test]
    fn expense_next_version_revalidates_term() {
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();
        let v0 = Expense::new(
            Uuid::new_v4(),
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Revalidate".into(),
            1,
            2,
            prov_id,
            None,
            test_money(dec!(100.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .unwrap();
        let result = v0.next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                term: Some(3),
                total_terms: Some(2),
                ..Default::default()
            },
            created_by,
        );
        assert!(result.is_err());
    }

    // ────────────────────────────────────────────────────────
    // ExpenseError to AppError conversion
    // ────────────────────────────────────────────────────────

    #[test]
    fn expense_error_to_app_error_not_found() {
        let err = ExpenseError::NotFound("test".into());
        let app: AppError = err.into();
        assert!(matches!(app, AppError::NotFound(_)));
    }

    #[test]
    fn expense_error_to_app_error_validation() {
        let err = ExpenseError::CostMustBePositive;
        let app: AppError = err.into();
        assert!(matches!(app, AppError::Validation(_)));
    }

    #[test]
    fn expense_error_to_app_error_conflict() {
        let err = ExpenseError::AlreadyApproved;
        let app: AppError = err.into();
        assert!(matches!(app, AppError::Conflict(_)));
    }

    #[test]
    fn expense_error_to_app_error_internal_for_hash() {
        let err = ExpenseError::HashChainBroken {
            version: 1,
            expected: "abc".into(),
            stored: "def".into(),
        };
        let app: AppError = err.into();
        assert!(matches!(app, AppError::Internal(_)));
    }

    // ────────────────────────────────────────────────────────
    // Domain event smoke tests
    // ────────────────────────────────────────────────────────

    #[test]
    fn domain_event_created_serialization() {
        let event = ExpenseEvent::ExpenseCreated {
            expense_id: Uuid::new_v4(),
            consorcio_id: Uuid::new_v4(),
            period_code: "202601".into(),
            amount: dec!(7500.00),
            expense_type: ExpenseType::Ordinaria,
            version: 0,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("expense_created"));
    }

    #[test]
    fn domain_event_approved_serialization() {
        let event = ExpenseEvent::ExpenseApproved {
            expense_id: Uuid::new_v4(),
            approved_by: Uuid::new_v4(),
            reason: "Aprobado en asamblea".into(),
            acta_reference: Some("ACTA-2026-001".into()),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("expense_approved"));
        assert!(json.contains("Aprobado en asamblea"));
    }

    // ────────────────────────────────────────────────────────
    // Serialization round-trip tests
    // ────────────────────────────────────────────────────────

    #[test]
    fn expense_type_serde_roundtrip() {
        for &t in &[ExpenseType::Ordinaria, ExpenseType::Extraordinaria] {
            let json = serde_json::to_string(&t).unwrap();
            let parsed: ExpenseType = serde_json::from_str(&json).unwrap();
            assert_eq!(t, parsed);
        }
    }

    #[test]
    fn approval_status_serde_roundtrip() {
        for &s in &[
            ApprovalStatus::Pending,
            ApprovalStatus::Approved,
            ApprovalStatus::Rejected,
        ] {
            let json = serde_json::to_string(&s).unwrap();
            let parsed: ApprovalStatus = serde_json::from_str(&json).unwrap();
            assert_eq!(s, parsed);
        }
    }

    #[test]
    fn concept_group_serde_roundtrip() {
        for &g in &ConceptGroup::all() {
            let json = serde_json::to_string(&g).unwrap();
            let parsed: ConceptGroup = serde_json::from_str(&json).unwrap();
            assert_eq!(g, parsed);
        }
    }
}
