use axum::{
    extract::{Path, Query, State},
    response::Json,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::expenses::domain::{
    ApprovalStatus, Category, Concept, ConceptGroup, Expense, ExpenseFilters, ExpenseType,
    Provider, ProviderType,
};
use crate::expenses::service::{
    CategoryService, ConceptService, ExpenseService, ProviderService,
};
use crate::shared::auth::{AuthenticatedUser, UserRole};
use crate::shared::error::AppError;
use crate::shared::state::AppState;
use crate::shared::types::{CUIT, IvaCondition, Money, YYYYMM};

// ────────────────────────────────────────────────────────────
// Request DTOs
// ────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateExpenseRequest {
    pub consorcio_id: Uuid,
    pub period_code: String,
    pub category_id: Uuid,
    pub concept_id: Uuid,
    pub item: String,
    #[serde(default = "default_total_terms")]
    pub total_terms: u16,
    pub provider_id: Uuid,
    pub invoice_id: Option<Uuid>,
    pub cost: Money,
    pub expense_type: ExpenseType,
}

fn default_total_terms() -> u16 {
    1
}

#[derive(Debug, Deserialize)]
pub struct ListExpensesQuery {
    pub consorcio_id: Option<Uuid>,
    pub period_code: Option<String>,
    pub category_id: Option<Uuid>,
    pub concept_id: Option<Uuid>,
    pub provider_id: Option<Uuid>,
    #[serde(rename = "type")]
    pub expense_type: Option<String>,
    pub status: Option<String>,
    #[serde(default)]
    pub include_deleted: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateConceptRequest {
    pub name: String,
    pub group: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateCategoryRequest {
    pub name: String,
    pub default_concept_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct RegisterProviderRequest {
    pub cuit: String,
    pub name: String,
    pub iva_condition: String,
    pub provider_type: String,
    pub contact_email: Option<String>,
    pub contact_phone: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProviderRequest {
    pub name: Option<String>,
    pub iva_condition: Option<String>,
    pub provider_type: Option<String>,
    pub contact_email: Option<Option<String>>,
    pub contact_phone: Option<Option<String>>,
}

// ────────────────────────────────────────────────────────────
// Response DTOs
// ────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct ExpenseResponse {
    pub id: Uuid,
    pub consorcio_id: Uuid,
    pub period_code: String,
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
    pub created_at: String,
    pub created_by: Uuid,
    pub tombstone: bool,
}

impl From<Expense> for ExpenseResponse {
    fn from(e: Expense) -> Self {
        Self {
            id: e.id,
            consorcio_id: e.consorcio_id,
            period_code: e.period_code.as_str().to_string(),
            category_id: e.category_id,
            concept_id: e.concept_id,
            item: e.item,
            term: e.term,
            total_terms: e.total_terms,
            provider_id: e.provider_id,
            invoice_id: e.invoice_id,
            cost: e.cost,
            expense_type: e.expense_type,
            approval_status: e.approval_status,
            hash: e.hash,
            version: e.version,
            created_at: e.created_at.to_rfc3339(),
            created_by: e.created_by,
            tombstone: e.tombstone,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ConceptResponse {
    pub id: Uuid,
    pub name: String,
    pub group: ConceptGroup,
}

impl From<Concept> for ConceptResponse {
    fn from(c: Concept) -> Self {
        Self {
            id: c.id,
            name: c.name,
            group: c.group,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CategoryResponse {
    pub id: Uuid,
    pub name: String,
    pub default_concept_id: Option<Uuid>,
}

impl From<Category> for CategoryResponse {
    fn from(c: Category) -> Self {
        Self {
            id: c.id,
            name: c.name,
            default_concept_id: c.default_concept_id,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ProviderResponse {
    pub id: Uuid,
    pub cuit: String,
    pub name: String,
    pub iva_condition: IvaCondition,
    pub provider_type: ProviderType,
    pub contact_email: Option<String>,
    pub contact_phone: Option<String>,
    pub tombstone: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl From<Provider> for ProviderResponse {
    fn from(p: Provider) -> Self {
        Self {
            id: p.id,
            cuit: p.cuit.to_string(),
            name: p.name,
            iva_condition: p.iva_condition,
            provider_type: p.provider_type,
            contact_email: p.contact_email,
            contact_phone: p.contact_phone,
            tombstone: p.tombstone,
            created_at: p.created_at.to_rfc3339(),
            updated_at: p.updated_at.to_rfc3339(),
        }
    }
}

// ────────────────────────────────────────────────────────────
// Helpers
// ────────────────────────────────────────────────────────────

fn require_admin(auth: &AuthenticatedUser) -> Result<(), AppError> {
    if auth.role != UserRole::Admin {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

fn parse_yyyy_mm(s: &str) -> Result<YYYYMM, AppError> {
    YYYYMM::new(s.to_string()).map_err(|e| AppError::Validation(e.to_string()))
}

fn parse_enum_from_upper<T: serde::de::DeserializeOwned>(name: &str, s: &str) -> Result<T, AppError> {
    let json_val = format!("\"{}\"", s.to_uppercase());
    serde_json::from_str(&json_val)
        .map_err(|e| AppError::Validation(format!("Invalid {}: {}", name, e)))
}

fn parse_concept_group(s: &str) -> Result<ConceptGroup, AppError> {
    parse_enum_from_upper("concept group", s)
}

fn parse_expense_type(s: &str) -> Result<ExpenseType, AppError> {
    parse_enum_from_upper("expense type", s)
}

fn parse_approval_status(s: &str) -> Result<ApprovalStatus, AppError> {
    parse_enum_from_upper("approval status", s)
}

fn parse_iva_condition(s: &str) -> Result<IvaCondition, AppError> {
    parse_enum_from_upper("IVA condition", s)
}

fn parse_provider_type(s: &str) -> Result<ProviderType, AppError> {
    parse_enum_from_upper("provider type", s)
}

fn parse_cuit(s: &str) -> Result<CUIT, AppError> {
    CUIT::new(s.to_string()).map_err(|e| AppError::Validation(e.to_string()))
}

// ────────────────────────────────────────────────────────────
// Expense handlers
// ────────────────────────────────────────────────────────────

/// POST /api/v1/expenses
#[tracing::instrument(skip(state))]
pub async fn create_expense(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(req): Json<CreateExpenseRequest>,
) -> Result<Json<Vec<ExpenseResponse>>, AppError> {
    require_admin(&auth)?;

    let repo = state
        .expense_repo
        .clone()
        .ok_or_else(|| AppError::Internal("expense repository not configured".into()))?;

    let svc = ExpenseService::new(repo);
    let period_code = parse_yyyy_mm(&req.period_code)?;

    let entries = svc
        .create(
            req.consorcio_id,
            period_code,
            req.category_id,
            req.concept_id,
            req.item,
            req.total_terms,
            req.provider_id,
            req.invoice_id,
            req.cost,
            req.expense_type,
            auth.user_id,
        )
        .await
        .map_err(AppError::from)?;

    let responses: Vec<ExpenseResponse> = entries.into_iter().map(ExpenseResponse::from).collect();
    Ok(Json(responses))
}

/// GET /api/v1/expenses
#[tracing::instrument(skip(state))]
pub async fn list_expenses(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Query(q): Query<ListExpensesQuery>,
) -> Result<Json<Vec<ExpenseResponse>>, AppError> {
    let repo = state
        .expense_repo
        .clone()
        .ok_or_else(|| AppError::Internal("expense repository not configured".into()))?;

    let svc = ExpenseService::new(repo);

    let period_code = q
        .period_code
        .as_deref()
        .map(parse_yyyy_mm)
        .transpose()?;
    let expense_type = q
        .expense_type
        .as_deref()
        .map(parse_expense_type)
        .transpose()?;
    let approval_status = q
        .status
        .as_deref()
        .map(parse_approval_status)
        .transpose()?;

    let filters = ExpenseFilters {
        period_code,
        expense_type,
        concept_id: q.concept_id,
        provider_id: q.provider_id,
        category_id: q.category_id,
        approval_status,
        include_deleted: q.include_deleted,
        include_archived: false,
    };

    let mut entries = svc.list(&filters).await.map_err(AppError::from)?;

    if let Some(consorcio_id) = q.consorcio_id {
        entries.retain(|e| e.consorcio_id == consorcio_id);
    }

    let responses: Vec<ExpenseResponse> = entries.into_iter().map(ExpenseResponse::from).collect();
    Ok(Json(responses))
}

/// GET /api/v1/expenses/:id/versions
#[tracing::instrument(skip(state))]
pub async fn get_expense_versions(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ExpenseResponse>>, AppError> {
    let repo = state
        .expense_repo
        .clone()
        .ok_or_else(|| AppError::Internal("expense repository not configured".into()))?;

    let svc = ExpenseService::new(repo);
    let versions = svc.get_version_history(&id).await.map_err(AppError::from)?;

    let responses: Vec<ExpenseResponse> = versions.into_iter().map(ExpenseResponse::from).collect();
    Ok(Json(responses))
}

/// PUT /api/v1/expenses/:id/tombstone
#[tracing::instrument(skip(state))]
pub async fn tombstone_expense(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ExpenseResponse>, AppError> {
    require_admin(&auth)?;

    let repo = state
        .expense_repo
        .clone()
        .ok_or_else(|| AppError::Internal("expense repository not configured".into()))?;

    let svc = ExpenseService::new(repo);
    let tombstoned = svc.tombstone(id, auth.user_id).await.map_err(AppError::from)?;

    Ok(Json(ExpenseResponse::from(tombstoned)))
}

/// PUT /api/v1/expenses/:id/approve
#[tracing::instrument(skip(state))]
pub async fn approve_expense(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ExpenseResponse>, AppError> {
    require_admin(&auth)?;

    let repo = state
        .expense_repo
        .clone()
        .ok_or_else(|| AppError::Internal("expense repository not configured".into()))?;

    let svc = ExpenseService::new(repo);
    let approved = svc.approve(&id).await.map_err(AppError::from)?;

    Ok(Json(ExpenseResponse::from(approved)))
}

/// PUT /api/v1/expenses/:id/reject
#[tracing::instrument(skip(state))]
pub async fn reject_expense(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ExpenseResponse>, AppError> {
    require_admin(&auth)?;

    let repo = state
        .expense_repo
        .clone()
        .ok_or_else(|| AppError::Internal("expense repository not configured".into()))?;

    let svc = ExpenseService::new(repo);
    let rejected = svc.reject(&id).await.map_err(AppError::from)?;

    Ok(Json(ExpenseResponse::from(rejected)))
}

// ────────────────────────────────────────────────────────────
// Concept handlers
// ────────────────────────────────────────────────────────────

/// POST /api/v1/expenses/concepts
#[tracing::instrument(skip(state))]
pub async fn create_concept(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Json(req): Json<CreateConceptRequest>,
) -> Result<Json<ConceptResponse>, AppError> {
    let repo = state
        .concept_repo
        .clone()
        .ok_or_else(|| AppError::Internal("concept repository not configured".into()))?;

    let svc = ConceptService::new(repo);
    let group = parse_concept_group(&req.group)?;
    let concept = svc.create(req.name, group).await.map_err(AppError::from)?;

    Ok(Json(ConceptResponse::from(concept)))
}

/// GET /api/v1/expenses/concepts
#[tracing::instrument(skip(state))]
pub async fn list_concepts(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
) -> Result<Json<Vec<ConceptResponse>>, AppError> {
    let repo = state
        .concept_repo
        .clone()
        .ok_or_else(|| AppError::Internal("concept repository not configured".into()))?;

    let svc = ConceptService::new(repo);
    let concepts = svc.list().await.map_err(AppError::from)?;

    let responses: Vec<ConceptResponse> = concepts.into_iter().map(ConceptResponse::from).collect();
    Ok(Json(responses))
}

/// GET /api/v1/expenses/concepts/:group
#[tracing::instrument(skip(state))]
pub async fn list_concepts_by_group(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Path(group): Path<String>,
) -> Result<Json<Vec<ConceptResponse>>, AppError> {
    let repo = state
        .concept_repo
        .clone()
        .ok_or_else(|| AppError::Internal("concept repository not configured".into()))?;

    let svc = ConceptService::new(repo);
    let group = parse_concept_group(&group)?;
    let concepts = svc.list_by_group(group).await.map_err(AppError::from)?;

    let responses: Vec<ConceptResponse> = concepts.into_iter().map(ConceptResponse::from).collect();
    Ok(Json(responses))
}

// ────────────────────────────────────────────────────────────
// Category handlers
// ────────────────────────────────────────────────────────────

/// POST /api/v1/expenses/categories
#[tracing::instrument(skip(state))]
pub async fn create_category(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Json(req): Json<CreateCategoryRequest>,
) -> Result<Json<CategoryResponse>, AppError> {
    let repo = state
        .category_repo
        .clone()
        .ok_or_else(|| AppError::Internal("category repository not configured".into()))?;

    let svc = CategoryService::new(repo);
    let category = svc
        .create(req.name, req.default_concept_id)
        .await
        .map_err(AppError::from)?;

    Ok(Json(CategoryResponse::from(category)))
}

/// GET /api/v1/expenses/categories
#[tracing::instrument(skip(state))]
pub async fn list_categories(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
) -> Result<Json<Vec<CategoryResponse>>, AppError> {
    let repo = state
        .category_repo
        .clone()
        .ok_or_else(|| AppError::Internal("category repository not configured".into()))?;

    let svc = CategoryService::new(repo);
    let categories = svc.list().await.map_err(AppError::from)?;

    let responses: Vec<CategoryResponse> =
        categories.into_iter().map(CategoryResponse::from).collect();
    Ok(Json(responses))
}

// ────────────────────────────────────────────────────────────
// Provider handlers
// ────────────────────────────────────────────────────────────

/// POST /api/v1/expenses/providers
#[tracing::instrument(skip(state))]
pub async fn register_provider(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Json(req): Json<RegisterProviderRequest>,
) -> Result<Json<ProviderResponse>, AppError> {
    let repo = state
        .provider_repo
        .clone()
        .ok_or_else(|| AppError::Internal("provider repository not configured".into()))?;

    let svc = ProviderService::new(repo);
    let cuit = parse_cuit(&req.cuit)?;
    let iva_condition = parse_iva_condition(&req.iva_condition)?;
    let provider_type = parse_provider_type(&req.provider_type)?;

    let provider = svc
        .register(cuit, req.name, iva_condition, provider_type, req.contact_email, req.contact_phone)
        .await
        .map_err(AppError::from)?;

    Ok(Json(ProviderResponse::from(provider)))
}

/// GET /api/v1/expenses/providers
#[tracing::instrument(skip(state))]
pub async fn list_providers(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
) -> Result<Json<Vec<ProviderResponse>>, AppError> {
    let repo = state
        .provider_repo
        .clone()
        .ok_or_else(|| AppError::Internal("provider repository not configured".into()))?;

    let svc = ProviderService::new(repo);
    let providers = svc.list().await.map_err(AppError::from)?;

    let responses: Vec<ProviderResponse> =
        providers.into_iter().map(ProviderResponse::from).collect();
    Ok(Json(responses))
}

/// PUT /api/v1/expenses/providers/:id
#[tracing::instrument(skip(state))]
pub async fn update_provider(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateProviderRequest>,
) -> Result<Json<ProviderResponse>, AppError> {
    let repo = state
        .provider_repo
        .clone()
        .ok_or_else(|| AppError::Internal("provider repository not configured".into()))?;

    let svc = ProviderService::new(repo);

    let iva_condition = req
        .iva_condition
        .as_deref()
        .map(parse_iva_condition)
        .transpose()?;

    let provider_type = req
        .provider_type
        .as_deref()
        .map(parse_provider_type)
        .transpose()?;

    let updated = svc
        .update(
            &id,
            req.name,
            iva_condition,
            provider_type,
            req.contact_email,
            req.contact_phone,
        )
        .await
        .map_err(AppError::from)?;

    Ok(Json(ProviderResponse::from(updated)))
}

/// PUT /api/v1/expenses/providers/:id/tombstone
#[tracing::instrument(skip(state))]
pub async fn tombstone_provider(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ProviderResponse>, AppError> {
    require_admin(&auth)?;

    let repo = state
        .provider_repo
        .clone()
        .ok_or_else(|| AppError::Internal("provider repository not configured".into()))?;

    let svc = ProviderService::new(repo);
    let tombstoned = svc.tombstone(&id).await.map_err(AppError::from)?;

    Ok(Json(ProviderResponse::from(tombstoned)))
}

// ────────────────────────────────────────────────────────────
// Router initializer
// ────────────────────────────────────────────────────────────

pub fn router() -> axum::Router<AppState> {
    axum::Router::new()
        // Expenses
        .route("/api/v1/expenses", axum::routing::post(create_expense))
        .route("/api/v1/expenses", axum::routing::get(list_expenses))
        .route("/api/v1/expenses/{id}/versions", axum::routing::get(get_expense_versions))
        .route("/api/v1/expenses/{id}/tombstone", axum::routing::put(tombstone_expense))
        .route("/api/v1/expenses/{id}/approve", axum::routing::put(approve_expense))
        .route("/api/v1/expenses/{id}/reject", axum::routing::put(reject_expense))
        // Concepts
        .route("/api/v1/expenses/concepts", axum::routing::post(create_concept))
        .route("/api/v1/expenses/concepts", axum::routing::get(list_concepts))
        .route("/api/v1/expenses/concepts/{group}", axum::routing::get(list_concepts_by_group))
        // Categories
        .route("/api/v1/expenses/categories", axum::routing::post(create_category))
        .route("/api/v1/expenses/categories", axum::routing::get(list_categories))
        // Providers
        .route("/api/v1/expenses/providers", axum::routing::post(register_provider))
        .route("/api/v1/expenses/providers", axum::routing::get(list_providers))
        .route("/api/v1/expenses/providers/{id}", axum::routing::put(update_provider))
        .route("/api/v1/expenses/providers/{id}/tombstone", axum::routing::put(tombstone_provider))
}
