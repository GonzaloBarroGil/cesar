use std::convert::TryFrom;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sqlx::{PgPool, QueryBuilder, Row};
use uuid::Uuid;

use crate::expenses::domain::{
    ApprovalStatus, Category, CategoryRepository, Concept, ConceptGroup, ConceptRepository,
    Expense, ExpenseError, ExpenseFilters, ExpenseRepository, ExpenseType, Provider,
    ProviderRepository, ProviderType,
};
use crate::shared::types::{CUIT, IvaCondition, Money, YYYYMM};

// ─── DB Row Types ───────────────────────────────────────────────────────────

#[derive(Debug, sqlx::FromRow)]
struct ConceptRow {
    id: Uuid,
    name: String,
    #[sqlx(rename = "group")]
    group_label: String,
}

#[derive(Debug, sqlx::FromRow)]
struct CategoryRow {
    id: Uuid,
    name: String,
    default_concept_id: Option<Uuid>,
}

#[derive(Debug, sqlx::FromRow)]
struct ProviderRow {
    id: Uuid,
    cuit: String,
    name: String,
    iva_condition: String,
    provider_type: String,
    contact_email: Option<String>,
    contact_phone: Option<String>,
    tombstone: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
#[allow(dead_code)]
struct ExpenseRow {
    id: Uuid,
    version: i32,
    consorcio_id: Uuid,
    period_code: String,
    category_id: Uuid,
    concept_id: Uuid,
    item: String,
    term: i16,
    total_terms: i16,
    provider_id: Uuid,
    invoice_id: Option<Uuid>,
    cost_cents: i64,
    currency: String,
    expense_type: String,
    approval_status: String,
    hash: String,
    created_at: DateTime<Utc>,
    created_by: Uuid,
    tombstone: bool,
}

// ─── Row → Domain Conversions ──────────────────────────────────────────────

fn row_to_concept(row: &ConceptRow) -> Concept {
    Concept {
        id: row.id,
        name: row.name.clone(),
        group: concept_group_from_db(&row.group_label),
    }
}

fn row_to_category(row: &CategoryRow) -> Category {
    Category {
        id: row.id,
        name: row.name.clone(),
        default_concept_id: row.default_concept_id,
    }
}

fn row_to_provider(row: &ProviderRow) -> Provider {
    Provider {
        id: row.id,
        cuit: CUIT::new(row.cuit.clone()).expect("invalid CUIT from DB"),
        name: row.name.clone(),
        iva_condition: IvaCondition::from_code(&row.iva_condition)
            .expect("invalid iva_condition from DB"),
        provider_type: provider_type_from_db(&row.provider_type),
        contact_email: row.contact_email.clone(),
        contact_phone: row.contact_phone.clone(),
        tombstone: row.tombstone,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn row_to_expense(row: &ExpenseRow) -> Expense {
    Expense {
        id: row.id,
        consorcio_id: row.consorcio_id,
        period_code: YYYYMM::new(row.period_code.clone())
            .expect("invalid period_code from DB"),
        category_id: row.category_id,
        concept_id: row.concept_id,
        item: row.item.clone(),
        term: row.term as u16,
        total_terms: row.total_terms as u16,
        provider_id: row.provider_id,
        invoice_id: row.invoice_id,
        cost: cents_to_money(row.cost_cents, &row.currency),
        expense_type: expense_type_from_db(&row.expense_type),
        approval_status: approval_status_from_db(&row.approval_status),
        hash: row.hash.clone(),
        version: row.version as u32,
        created_at: row.created_at,
        created_by: row.created_by,
        tombstone: row.tombstone,
    }
}

// ─── Enum Conversions ──────────────────────────────────────────────────────

fn concept_group_from_db(s: &str) -> ConceptGroup {
    match s {
        "SERVICIOS" => ConceptGroup::Servicios,
        "MANTENIMIENTO" => ConceptGroup::Mantenimiento,
        "PERSONAL" => ConceptGroup::Personal,
        "IMPUESTOS" => ConceptGroup::Impuestos,
        "SEGUROS" => ConceptGroup::Seguros,
        "OTROS" => ConceptGroup::Otros,
        other => panic!("invalid concept_group from DB: {other}"),
    }
}

#[allow(dead_code)]
fn concept_group_to_db(g: ConceptGroup) -> &'static str {
    match g {
        ConceptGroup::Servicios => "SERVICIOS",
        ConceptGroup::Mantenimiento => "MANTENIMIENTO",
        ConceptGroup::Personal => "PERSONAL",
        ConceptGroup::Impuestos => "IMPUESTOS",
        ConceptGroup::Seguros => "SEGUROS",
        ConceptGroup::Otros => "OTROS",
    }
}

fn expense_type_from_db(s: &str) -> ExpenseType {
    match s {
        "ORDINARIA" => ExpenseType::Ordinaria,
        "EXTRAORDINARIA" => ExpenseType::Extraordinaria,
        other => panic!("invalid expense_type from DB: {other}"),
    }
}

fn expense_type_to_db(et: ExpenseType) -> &'static str {
    match et {
        ExpenseType::Ordinaria => "ORDINARIA",
        ExpenseType::Extraordinaria => "EXTRAORDINARIA",
    }
}

fn approval_status_from_db(s: &str) -> ApprovalStatus {
    match s {
        "PENDING" => ApprovalStatus::Pending,
        "APPROVED" => ApprovalStatus::Approved,
        "REJECTED" => ApprovalStatus::Rejected,
        other => panic!("invalid approval_status from DB: {other}"),
    }
}

fn approval_status_to_db(status: ApprovalStatus) -> &'static str {
    match status {
        ApprovalStatus::Pending => "PENDING",
        ApprovalStatus::Approved => "APPROVED",
        ApprovalStatus::Rejected => "REJECTED",
    }
}

fn provider_type_from_db(s: &str) -> ProviderType {
    match s {
        "INDIVIDUAL" => ProviderType::Individual,
        "COMPANY" => ProviderType::Company,
        other => panic!("invalid provider_type from DB: {other}"),
    }
}

fn provider_type_to_db(pt: ProviderType) -> &'static str {
    match pt {
        ProviderType::Individual => "INDIVIDUAL",
        ProviderType::Company => "COMPANY",
    }
}

// ─── Money ↔ cents ─────────────────────────────────────────────────────────

fn cents_to_money(cents: i64, currency: &str) -> Money {
    Money {
        amount: Decimal::from(cents) / Decimal::from(100),
        currency: currency.to_string(),
    }
}

fn money_to_cents(money: &Money) -> i64 {
    let cents = (money.amount * Decimal::from(100)).round_dp(0);
    i64::try_from(cents).expect("Money amount should be convertible to i64 cents")
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgConceptRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgConceptRepository {
    pool: PgPool,
}

impl PgConceptRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ConceptRepository for PgConceptRepository {
    async fn find_by_id(&self, id: &Uuid) -> Result<Option<Concept>, ExpenseError> {
        let row = sqlx::query_as::<_, ConceptRow>(
            r#"SELECT id, name, "group" FROM concepts WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_concept))
    }

    async fn find_by_name_and_group(
        &self,
        name: &str,
        group: ConceptGroup,
    ) -> Result<Option<Concept>, ExpenseError> {
        let row = sqlx::query_as::<_, ConceptRow>(
            r#"SELECT id, name, "group" FROM concepts WHERE name = $1 AND "group" = $2::concept_group"#,
        )
        .bind(name)
        .bind(concept_group_to_db(group))
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_concept))
    }

    async fn list_all(&self) -> Result<Vec<Concept>, ExpenseError> {
        let rows = sqlx::query_as::<_, ConceptRow>(
            r#"SELECT id, name, "group" FROM concepts ORDER BY "group", name"#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_concept).collect())
    }

    async fn list_by_group(
        &self,
        group: ConceptGroup,
    ) -> Result<Vec<Concept>, ExpenseError> {
        let rows = sqlx::query_as::<_, ConceptRow>(
            r#"SELECT id, name, "group" FROM concepts WHERE "group" = $1::concept_group ORDER BY name"#,
        )
        .bind(concept_group_to_db(group))
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_concept).collect())
    }

    async fn save(&self, concept: &Concept) -> Result<(), ExpenseError> {
        sqlx::query(
            r#"INSERT INTO concepts (id, name, "group")
               VALUES ($1, $2, $3::concept_group)
               ON CONFLICT (id) DO UPDATE SET
                   name = EXCLUDED.name,
                   "group" = EXCLUDED."group""#,
        )
        .bind(concept.id)
        .bind(&concept.name)
        .bind(concept_group_to_db(concept.group))
        .execute(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(())
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgCategoryRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgCategoryRepository {
    pool: PgPool,
}

impl PgCategoryRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CategoryRepository for PgCategoryRepository {
    async fn find_by_id(&self, id: &Uuid) -> Result<Option<Category>, ExpenseError> {
        let row = sqlx::query_as::<_, CategoryRow>(
            r#"SELECT id, name, default_concept_id FROM categories WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_category))
    }

    async fn find_by_name(&self, name: &str) -> Result<Option<Category>, ExpenseError> {
        let row = sqlx::query_as::<_, CategoryRow>(
            r#"SELECT id, name, default_concept_id FROM categories WHERE name = $1"#,
        )
        .bind(name)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_category))
    }

    async fn list_all(&self) -> Result<Vec<Category>, ExpenseError> {
        let rows = sqlx::query_as::<_, CategoryRow>(
            r#"SELECT id, name, default_concept_id FROM categories ORDER BY name"#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_category).collect())
    }

    async fn save(&self, category: &Category) -> Result<(), ExpenseError> {
        sqlx::query(
            r#"INSERT INTO categories (id, name, default_concept_id)
               VALUES ($1, $2, $3)
               ON CONFLICT (id) DO UPDATE SET
                   name = EXCLUDED.name,
                   default_concept_id = EXCLUDED.default_concept_id"#,
        )
        .bind(category.id)
        .bind(&category.name)
        .bind(category.default_concept_id)
        .execute(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(())
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgProviderRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgProviderRepository {
    pool: PgPool,
}

impl PgProviderRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ProviderRepository for PgProviderRepository {
    async fn find_by_id(&self, id: &Uuid) -> Result<Option<Provider>, ExpenseError> {
        let row = sqlx::query_as::<_, ProviderRow>(
            r#"SELECT id, cuit, name, iva_condition, provider_type,
                      contact_email, contact_phone, tombstone, created_at, updated_at
               FROM providers WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_provider))
    }

    async fn find_by_cuit(&self, cuit: &CUIT) -> Result<Option<Provider>, ExpenseError> {
        let row = sqlx::query_as::<_, ProviderRow>(
            r#"SELECT id, cuit, name, iva_condition, provider_type,
                      contact_email, contact_phone, tombstone, created_at, updated_at
               FROM providers WHERE cuit = $1"#,
        )
        .bind(cuit.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_provider))
    }

    async fn list_all(&self) -> Result<Vec<Provider>, ExpenseError> {
        let rows = sqlx::query_as::<_, ProviderRow>(
            r#"SELECT id, cuit, name, iva_condition, provider_type,
                      contact_email, contact_phone, tombstone, created_at, updated_at
               FROM providers ORDER BY name"#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_provider).collect())
    }

    async fn save(&self, provider: &Provider) -> Result<(), ExpenseError> {
        sqlx::query(
            r#"INSERT INTO providers (id, cuit, name, iva_condition, provider_type,
                      contact_email, contact_phone, tombstone, created_at, updated_at)
               VALUES ($1, $2, $3, $4, $5::provider_type, $6, $7, $8, $9, $10)
               ON CONFLICT (id) DO UPDATE SET
                   name = EXCLUDED.name,
                   iva_condition = EXCLUDED.iva_condition,
                   provider_type = EXCLUDED.provider_type,
                   contact_email = EXCLUDED.contact_email,
                   contact_phone = EXCLUDED.contact_phone,
                   tombstone = EXCLUDED.tombstone,
                   updated_at = EXCLUDED.updated_at"#,
        )
        .bind(provider.id)
        .bind(provider.cuit.as_str())
        .bind(&provider.name)
        .bind(provider.iva_condition.to_string())
        .bind(provider_type_to_db(provider.provider_type))
        .bind(&provider.contact_email)
        .bind(&provider.contact_phone)
        .bind(provider.tombstone)
        .bind(provider.created_at)
        .bind(provider.updated_at)
        .execute(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(())
    }

    async fn exists_expense_reference(
        &self,
        provider_id: &Uuid,
    ) -> Result<bool, ExpenseError> {
        let row = sqlx::query(
            r#"SELECT EXISTS(
                   SELECT 1 FROM expenses WHERE provider_id = $1
               ) AS has_ref"#,
        )
        .bind(provider_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(row.get::<bool, _>(0))
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgExpenseRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgExpenseRepository {
    pool: PgPool,
}

impl PgExpenseRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ExpenseRepository for PgExpenseRepository {
    async fn find_by_id(&self, id: &Uuid) -> Result<Option<Expense>, ExpenseError> {
        let row = sqlx::query_as::<_, ExpenseRow>(
            r#"SELECT id, version, consorcio_id, period_code, category_id, concept_id,
                      item, term, total_terms, provider_id, invoice_id, cost_cents, currency,
                      expense_type, approval_status, hash, created_at, created_by, tombstone
               FROM expenses
               WHERE id = $1
               ORDER BY version DESC
               LIMIT 1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_expense))
    }

    async fn find_version(
        &self,
        id: &Uuid,
        version: u32,
    ) -> Result<Option<Expense>, ExpenseError> {
        let row = sqlx::query_as::<_, ExpenseRow>(
            r#"SELECT id, version, consorcio_id, period_code, category_id, concept_id,
                      item, term, total_terms, provider_id, invoice_id, cost_cents, currency,
                      expense_type, approval_status, hash, created_at, created_by, tombstone
               FROM expenses
               WHERE id = $1 AND version = $2"#,
        )
        .bind(id)
        .bind(version as i32)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(row.as_ref().map(row_to_expense))
    }

    async fn list_versions(&self, id: &Uuid) -> Result<Vec<Expense>, ExpenseError> {
        let rows = sqlx::query_as::<_, ExpenseRow>(
            r#"SELECT id, version, consorcio_id, period_code, category_id, concept_id,
                      item, term, total_terms, provider_id, invoice_id, cost_cents, currency,
                      expense_type, approval_status, hash, created_at, created_by, tombstone
               FROM expenses
               WHERE id = $1
               ORDER BY version ASC"#,
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_expense).collect())
    }

    async fn list(&self, filters: &ExpenseFilters) -> Result<Vec<Expense>, ExpenseError> {
        let mut builder = QueryBuilder::new(
            "SELECT DISTINCT ON (id) id, version, consorcio_id, period_code, category_id, \
             concept_id, item, term, total_terms, provider_id, invoice_id, cost_cents, currency, \
             expense_type, approval_status, hash, created_at, created_by, tombstone \
             FROM expenses WHERE 1=1",
        );

        if !filters.include_deleted {
            builder.push(" AND tombstone = FALSE");
        }

        if let Some(ref pc) = filters.period_code {
            builder.push(" AND period_code = ");
            builder.push_bind(pc.as_str());
        }

        if let Some(et) = filters.expense_type {
            builder.push(" AND expense_type = ");
            builder.push_bind(expense_type_to_db(et));
        }

        if let Some(cid) = filters.concept_id {
            builder.push(" AND concept_id = ");
            builder.push_bind(cid);
        }

        if let Some(pid) = filters.provider_id {
            builder.push(" AND provider_id = ");
            builder.push_bind(pid);
        }

        if let Some(cat_id) = filters.category_id {
            builder.push(" AND category_id = ");
            builder.push_bind(cat_id);
        }

        if let Some(status) = filters.approval_status {
            builder.push(" AND approval_status = ");
            builder.push_bind(approval_status_to_db(status));
        }

        builder.push(" ORDER BY id, version DESC");

        let rows = builder
            .build_query_as::<ExpenseRow>()
            .fetch_all(&self.pool)
            .await
            .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_expense).collect())
    }

    async fn save(&self, expense: &Expense) -> Result<(), ExpenseError> {
        sqlx::query(
            r#"INSERT INTO expenses (
                   id, version, consorcio_id, period_code, category_id, concept_id,
                   item, term, total_terms, provider_id, invoice_id, cost_cents, currency,
                   expense_type, approval_status, hash, created_at, created_by, tombstone
               ) VALUES (
                   $1, $2, $3, $4, $5, $6,
                   $7, $8, $9, $10, $11, $12, $13,
                   $14::expense_type, $15::approval_status, $16, $17, $18, $19
               )
               ON CONFLICT (id, version) DO NOTHING"#,
        )
        .bind(expense.id)
        .bind(expense.version as i32)
        .bind(expense.consorcio_id)
        .bind(expense.period_code.as_str())
        .bind(expense.category_id)
        .bind(expense.concept_id)
        .bind(&expense.item)
        .bind(expense.term as i16)
        .bind(expense.total_terms as i16)
        .bind(expense.provider_id)
        .bind(expense.invoice_id)
        .bind(money_to_cents(&expense.cost))
        .bind(&expense.cost.currency)
        .bind(expense_type_to_db(expense.expense_type))
        .bind(approval_status_to_db(expense.approval_status))
        .bind(&expense.hash)
        .bind(expense.created_at)
        .bind(expense.created_by)
        .bind(expense.tombstone)
        .execute(&self.pool)
        .await
        .map_err(|e| ExpenseError::Database(e.to_string()))?;

        Ok(())
    }
}

// ─── Unit Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concept_group_from_db_all_variants() {
        assert_eq!(
            concept_group_from_db("SERVICIOS"),
            ConceptGroup::Servicios
        );
        assert_eq!(
            concept_group_from_db("MANTENIMIENTO"),
            ConceptGroup::Mantenimiento
        );
        assert_eq!(
            concept_group_from_db("PERSONAL"),
            ConceptGroup::Personal
        );
        assert_eq!(
            concept_group_from_db("IMPUESTOS"),
            ConceptGroup::Impuestos
        );
        assert_eq!(concept_group_from_db("SEGUROS"), ConceptGroup::Seguros);
        assert_eq!(concept_group_from_db("OTROS"), ConceptGroup::Otros);
    }

    #[test]
    fn concept_group_roundtrip() {
        let all = [
            ConceptGroup::Servicios,
            ConceptGroup::Mantenimiento,
            ConceptGroup::Personal,
            ConceptGroup::Impuestos,
            ConceptGroup::Seguros,
            ConceptGroup::Otros,
        ];
        for g in all {
            let db_val = concept_group_to_db(g);
            let parsed = concept_group_from_db(db_val);
            assert_eq!(parsed, g, "roundtrip failed for {:?}", g);
        }
    }

    #[test]
    fn expense_type_from_db_all_variants() {
        assert_eq!(expense_type_from_db("ORDINARIA"), ExpenseType::Ordinaria);
        assert_eq!(
            expense_type_from_db("EXTRAORDINARIA"),
            ExpenseType::Extraordinaria
        );
    }

    #[test]
    fn expense_type_roundtrip() {
        assert_eq!(
            expense_type_from_db(expense_type_to_db(ExpenseType::Ordinaria)),
            ExpenseType::Ordinaria
        );
        assert_eq!(
            expense_type_from_db(expense_type_to_db(ExpenseType::Extraordinaria)),
            ExpenseType::Extraordinaria
        );
    }

    #[test]
    fn approval_status_from_db_all_variants() {
        assert_eq!(approval_status_from_db("PENDING"), ApprovalStatus::Pending);
        assert_eq!(
            approval_status_from_db("APPROVED"),
            ApprovalStatus::Approved
        );
        assert_eq!(approval_status_from_db("REJECTED"), ApprovalStatus::Rejected);
    }

    #[test]
    fn approval_status_roundtrip() {
        assert_eq!(
            approval_status_from_db(approval_status_to_db(ApprovalStatus::Pending)),
            ApprovalStatus::Pending
        );
        assert_eq!(
            approval_status_from_db(approval_status_to_db(ApprovalStatus::Approved)),
            ApprovalStatus::Approved
        );
        assert_eq!(
            approval_status_from_db(approval_status_to_db(ApprovalStatus::Rejected)),
            ApprovalStatus::Rejected
        );
    }

    #[test]
    fn provider_type_from_db_all_variants() {
        assert_eq!(
            provider_type_from_db("INDIVIDUAL"),
            ProviderType::Individual
        );
        assert_eq!(provider_type_from_db("COMPANY"), ProviderType::Company);
    }

    #[test]
    fn provider_type_roundtrip() {
        assert_eq!(
            provider_type_from_db(provider_type_to_db(ProviderType::Individual)),
            ProviderType::Individual
        );
        assert_eq!(
            provider_type_from_db(provider_type_to_db(ProviderType::Company)),
            ProviderType::Company
        );
    }

    #[test]
    fn cents_to_money_positive() {
        let money = cents_to_money(1530050, "ARS");
        assert_eq!(money.amount, Decimal::from(1530050) / Decimal::from(100));
        assert_eq!(money.currency, "ARS");
    }

    #[test]
    fn cents_to_money_zero() {
        let money = cents_to_money(0, "ARS");
        assert_eq!(money.amount, Decimal::ZERO);
        assert_eq!(money.currency, "ARS");
    }

    #[test]
    fn money_to_cents_whole() {
        let money = Money::ars(Decimal::from(15000));
        assert_eq!(money_to_cents(&money), 1_500_000);
    }

    #[test]
    fn money_to_cents_fractional() {
        let money = Money::ars(Decimal::new(1530050, 2)); // 15300.50
        assert_eq!(money_to_cents(&money), 1_530_050);
    }

    #[test]
    fn money_cents_roundtrip() {
        let original = Money::ars(Decimal::new(999999, 2)); // 9999.99
        let cents = money_to_cents(&original);
        let roundtripped = cents_to_money(cents, "ARS");
        assert_eq!(original.amount, roundtripped.amount);
    }
}
