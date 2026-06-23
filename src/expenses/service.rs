use crate::expenses::domain::{
    Category, CategoryRepository, Concept, ConceptGroup, ConceptRepository,
    Expense, ExpenseError, ExpenseFilters, ExpenseRepository, ExpenseType,
    Provider, ProviderRepository,
};
use crate::shared::types::{CUIT, IvaCondition, Money, YYYYMM};
use std::sync::Arc;
use uuid::Uuid;

// ────────────────────────────────────────────────────────────
// ExpenseService
// ────────────────────────────────────────────────────────────

pub struct ExpenseService<R: ?Sized> {
    repo: Arc<R>,
}

impl<R: ExpenseRepository + ?Sized> ExpenseService<R> {
    pub fn new(repo: Arc<R>) -> Self {
        Self { repo }
    }

    /// Creates a new expense (or multiple if total_terms > 1).
    ///
    /// For multi-term expenses, one entry is created per term with consecutive
    /// period codes starting from `period_code`. Each entry receives the same
    /// cost, item, and metadata but a distinct term number (1..=total_terms).
    #[tracing::instrument(skip(self))]
    pub async fn create(
        &self,
        consorcio_id: Uuid,
        period_code: YYYYMM,
        category_id: Uuid,
        concept_id: Uuid,
        item: String,
        total_terms: u16,
        provider_id: Uuid,
        invoice_id: Option<Uuid>,
        cost: Money,
        expense_type: ExpenseType,
        created_by: Uuid,
    ) -> Result<Vec<Expense>, ExpenseError> {
        if total_terms < 1 {
            return Err(ExpenseError::TotalTermsMustBeAtLeastOne);
        }

        let mut entries = Vec::with_capacity(total_terms as usize);
        let mut current_period = period_code;

        for term in 1..=total_terms {
            let expense = Expense::new(
                Uuid::now_v7(),
                consorcio_id,
                current_period.clone(),
                category_id,
                concept_id,
                item.clone(),
                term,
                total_terms,
                provider_id,
                invoice_id,
                cost.clone(),
                expense_type,
                created_by,
            )?;

            self.repo.save(&expense).await?;
            entries.push(expense);

            if term < total_terms {
                current_period = current_period.next().map_err(|e| {
                    ExpenseError::Internal(format!("Failed to compute next period: {}", e))
                })?;
            }
        }

        Ok(entries)
    }

    /// Lists expenses matching the given filters.
    #[tracing::instrument(skip(self))]
    pub async fn list(&self, filters: &ExpenseFilters) -> Result<Vec<Expense>, ExpenseError> {
        self.repo.list(filters).await
    }

    /// Returns the full version history for an expense, verifying the hash
    /// chain integrity.
    #[tracing::instrument(skip(self))]
    pub async fn get_version_history(&self, id: &Uuid) -> Result<Vec<Expense>, ExpenseError> {
        let versions = self.repo.list_versions(id).await?;
        if versions.is_empty() {
            return Err(ExpenseError::NotFound(id.to_string()));
        }
        Expense::verify_chain(&versions)?;
        Ok(versions)
    }

    /// Logically deletes an expense by creating a tombstone version.
    #[tracing::instrument(skip(self))]
    pub async fn tombstone(&self, id: Uuid, created_by: Uuid) -> Result<Expense, ExpenseError> {
        let current = self
            .repo
            .find_by_id(&id)
            .await?
            .ok_or_else(|| ExpenseError::NotFound(id.to_string()))?;

        let tombstoned = current.tombstone(id, created_by)?;
        self.repo.save(&tombstoned).await?;
        Ok(tombstoned)
    }

    /// Approves a pending extraordinary expense. Fails if the expense is not
    /// extraordinary or not in `Pending` status.
    #[tracing::instrument(skip(self))]
    pub async fn approve(&self, id: &Uuid) -> Result<Expense, ExpenseError> {
        let current = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| ExpenseError::NotFound(id.to_string()))?;

        let approved = current.approve()?;
        self.repo.save(&approved).await?;
        Ok(approved)
    }

    /// Rejects a pending extraordinary expense. Fails if the expense is not
    /// extraordinary or not in `Pending` status.
    #[tracing::instrument(skip(self))]
    pub async fn reject(&self, id: &Uuid) -> Result<Expense, ExpenseError> {
        let current = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| ExpenseError::NotFound(id.to_string()))?;

        let rejected = current.reject()?;
        self.repo.save(&rejected).await?;
        Ok(rejected)
    }
}

// ────────────────────────────────────────────────────────────
// ConceptService
// ────────────────────────────────────────────────────────────

pub struct ConceptService<R: ?Sized> {
    repo: Arc<R>,
}

impl<R: ConceptRepository + ?Sized> ConceptService<R> {
    pub fn new(repo: Arc<R>) -> Self {
        Self { repo }
    }

    /// Creates a new concept if the name is unique within the group.
    #[tracing::instrument(skip(self))]
    pub async fn create(&self, name: String, group: ConceptGroup) -> Result<Concept, ExpenseError> {
        let existing = self.repo.find_by_name_and_group(&name, group).await?;
        if existing.is_some() {
            return Err(ExpenseError::DuplicateConcept {
                name,
                group: group.to_string(),
            });
        }
        let concept = Concept::new(Uuid::now_v7(), name, group)?;
        self.repo.save(&concept).await?;
        Ok(concept)
    }

    /// Retrieves a concept by id.
    #[tracing::instrument(skip(self))]
    pub async fn get(&self, id: &Uuid) -> Result<Concept, ExpenseError> {
        self.repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| ExpenseError::NotFound(format!("Concept {}", id)))
    }

    /// Lists all concepts.
    #[tracing::instrument(skip(self))]
    pub async fn list(&self) -> Result<Vec<Concept>, ExpenseError> {
        self.repo.list_all().await
    }

    /// Lists concepts belonging to a specific group.
    #[tracing::instrument(skip(self))]
    pub async fn list_by_group(
        &self,
        group: ConceptGroup,
    ) -> Result<Vec<Concept>, ExpenseError> {
        self.repo.list_by_group(group).await
    }
}

// ────────────────────────────────────────────────────────────
// CategoryService
// ────────────────────────────────────────────────────────────

pub struct CategoryService<R: ?Sized> {
    repo: Arc<R>,
}

impl<R: CategoryRepository + ?Sized> CategoryService<R> {
    pub fn new(repo: Arc<R>) -> Self {
        Self { repo }
    }

    /// Creates a new category if the name is unique.
    #[tracing::instrument(skip(self))]
    pub async fn create(
        &self,
        name: String,
        default_concept_id: Option<Uuid>,
    ) -> Result<Category, ExpenseError> {
        let existing = self.repo.find_by_name(&name).await?;
        if existing.is_some() {
            return Err(ExpenseError::DuplicateCategory(name));
        }
        let category = Category::new(Uuid::now_v7(), name, default_concept_id)?;
        self.repo.save(&category).await?;
        Ok(category)
    }

    /// Retrieves a category by id.
    #[tracing::instrument(skip(self))]
    pub async fn get(&self, id: &Uuid) -> Result<Category, ExpenseError> {
        self.repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| ExpenseError::NotFound(format!("Category {}", id)))
    }

    /// Lists all categories.
    #[tracing::instrument(skip(self))]
    pub async fn list(&self) -> Result<Vec<Category>, ExpenseError> {
        self.repo.list_all().await
    }
}

// ────────────────────────────────────────────────────────────
// ProviderService
// ────────────────────────────────────────────────────────────

pub struct ProviderService<R: ?Sized> {
    repo: Arc<R>,
}

impl<R: ProviderRepository + ?Sized> ProviderService<R> {
    pub fn new(repo: Arc<R>) -> Self {
        Self { repo }
    }

    /// Registers a new provider. Validates CUIT uniqueness, name, and email
    /// format.
    #[tracing::instrument(skip(self))]
    pub async fn register(
        &self,
        cuit: CUIT,
        name: String,
        iva_condition: IvaCondition,
        provider_type: crate::expenses::domain::ProviderType,
        contact_email: Option<String>,
        contact_phone: Option<String>,
    ) -> Result<Provider, ExpenseError> {
        let existing = self.repo.find_by_cuit(&cuit).await?;
        if existing.is_some() {
            return Err(ExpenseError::DuplicateProvider(cuit.to_string()));
        }
        let provider = Provider::new(
            Uuid::now_v7(),
            cuit,
            name,
            iva_condition,
            provider_type,
            contact_email,
            contact_phone,
        )?;
        self.repo.save(&provider).await?;
        Ok(provider)
    }

    /// Retrieves a provider by id.
    #[tracing::instrument(skip(self))]
    pub async fn get(&self, id: &Uuid) -> Result<Provider, ExpenseError> {
        self.repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| ExpenseError::NotFound(format!("Provider {}", id)))
    }

    /// Lists all providers.
    #[tracing::instrument(skip(self))]
    pub async fn list(&self) -> Result<Vec<Provider>, ExpenseError> {
        self.repo.list_all().await
    }

    /// Updates a provider's mutable fields. Validates name and email on the
    /// updated record.
    #[tracing::instrument(skip(self))]
    pub async fn update(
        &self,
        id: &Uuid,
        name: Option<String>,
        iva_condition: Option<IvaCondition>,
        provider_type: Option<crate::expenses::domain::ProviderType>,
        contact_email: Option<Option<String>>,
        contact_phone: Option<Option<String>>,
    ) -> Result<Provider, ExpenseError> {
        let current = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| ExpenseError::NotFound(format!("Provider {}", id)))?;

        let updated = current.update(
            name,
            iva_condition,
            provider_type,
            contact_email,
            contact_phone,
        )?;
        self.repo.save(&updated).await?;
        Ok(updated)
    }

    /// Tombstones a provider. Fails if the provider is referenced by any
    /// existing expenses.
    #[tracing::instrument(skip(self))]
    pub async fn tombstone(&self, id: &Uuid) -> Result<Provider, ExpenseError> {
        let current = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| ExpenseError::NotFound(format!("Provider {}", id)))?;

        let has_references = self.repo.exists_expense_reference(id).await?;
        if has_references {
            return Err(ExpenseError::ProviderReferencedByExpenses);
        }

        let tombstoned = current.tombstone();
        self.repo.save(&tombstoned).await?;
        Ok(tombstoned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expenses::domain::{
        ApprovalStatus, ExpenseType, ProviderType,
    };
    use crate::shared::types::{IvaCondition, Money, YYYYMM};
    use async_trait::async_trait;
    use rust_decimal_macros::dec;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use uuid::Uuid;

    // ────────────────────────────────────────────────────────
    // In-memory repositories for testing
    // ────────────────────────────────────────────────────────

    struct InMemoryExpenseRepo {
        // keyed by (id, version)
        versions: Mutex<HashMap<(Uuid, u32), Expense>>,
        // latest version index per id
        latest: Mutex<HashMap<Uuid, u32>>,
    }

    impl InMemoryExpenseRepo {
        fn new() -> Self {
            Self {
                versions: Mutex::new(HashMap::new()),
                latest: Mutex::new(HashMap::new()),
            }
        }
    }

    #[async_trait]
    impl ExpenseRepository for InMemoryExpenseRepo {
        async fn find_by_id(&self, id: &Uuid) -> Result<Option<Expense>, ExpenseError> {
            let v = {
                let latest = self.latest.lock().unwrap();
                latest.get(id).copied()
            };
            match v {
                Some(ver) => self.find_version(id, ver).await,
                None => Ok(None),
            }
        }

        async fn find_version(
            &self,
            id: &Uuid,
            version: u32,
        ) -> Result<Option<Expense>, ExpenseError> {
            let versions = self.versions.lock().unwrap();
            Ok(versions.get(&(*id, version)).cloned())
        }

        async fn list_versions(&self, id: &Uuid) -> Result<Vec<Expense>, ExpenseError> {
            let versions = self.versions.lock().unwrap();
            let mut entries: Vec<_> = versions
                .iter()
                .filter(|((i, _), _)| i == id)
                .map(|(_, e)| e.clone())
                .collect();
            entries.sort_by_key(|e| e.version);
            Ok(entries)
        }

        async fn list(&self, filters: &ExpenseFilters) -> Result<Vec<Expense>, ExpenseError> {
            let latest = self.latest.lock().unwrap();
            let versions = self.versions.lock().unwrap();
            let mut result: Vec<Expense> = Vec::new();
            for (id, max_ver) in latest.iter() {
                if let Some(expense) = versions.get(&(*id, *max_ver)) {
                    if !filters.include_deleted && expense.tombstone {
                        continue;
                    }
                    if let Some(ref pc) = filters.period_code {
                        if expense.period_code != *pc {
                            continue;
                        }
                    }
                    if let Some(et) = filters.expense_type {
                        if expense.expense_type != et {
                            continue;
                        }
                    }
                    if let Some(cid) = filters.concept_id {
                        if expense.concept_id != cid {
                            continue;
                        }
                    }
                    if let Some(pid) = filters.provider_id {
                        if expense.provider_id != pid {
                            continue;
                        }
                    }
                    if let Some(cat_id) = filters.category_id {
                        if expense.category_id != cat_id {
                            continue;
                        }
                    }
                    if let Some(status) = filters.approval_status {
                        if expense.approval_status != status {
                            continue;
                        }
                    }
                    result.push(expense.clone());
                }
            }
            Ok(result)
        }

        async fn save(&self, expense: &Expense) -> Result<(), ExpenseError> {
            let mut versions = self.versions.lock().unwrap();
            let mut latest = self.latest.lock().unwrap();
            let key = (expense.id, expense.version);
            versions.insert(key, expense.clone());
            let current_max = latest.get(&expense.id).copied();
            if current_max.map_or(true, |v| expense.version > v) {
                latest.insert(expense.id, expense.version);
            }
            Ok(())
        }
    }

    struct InMemoryConceptRepo {
        concepts: Mutex<HashMap<Uuid, Concept>>,
    }

    impl InMemoryConceptRepo {
        fn new() -> Self {
            Self {
                concepts: Mutex::new(HashMap::new()),
            }
        }
    }

    #[async_trait]
    impl ConceptRepository for InMemoryConceptRepo {
        async fn find_by_id(&self, id: &Uuid) -> Result<Option<Concept>, ExpenseError> {
            Ok(self.concepts.lock().unwrap().get(id).cloned())
        }

        async fn find_by_name_and_group(
            &self,
            name: &str,
            group: ConceptGroup,
        ) -> Result<Option<Concept>, ExpenseError> {
            Ok(self
                .concepts
                .lock()
                .unwrap()
                .values()
                .find(|c| c.name.eq_ignore_ascii_case(name) && c.group == group)
                .cloned())
        }

        async fn list_all(&self) -> Result<Vec<Concept>, ExpenseError> {
            Ok(self.concepts.lock().unwrap().values().cloned().collect())
        }

        async fn list_by_group(
            &self,
            group: ConceptGroup,
        ) -> Result<Vec<Concept>, ExpenseError> {
            Ok(self
                .concepts
                .lock()
                .unwrap()
                .values()
                .filter(|c| c.group == group)
                .cloned()
                .collect())
        }

        async fn save(&self, concept: &Concept) -> Result<(), ExpenseError> {
            self.concepts
                .lock()
                .unwrap()
                .insert(concept.id, concept.clone());
            Ok(())
        }
    }

    struct InMemoryCategoryRepo {
        categories: Mutex<HashMap<Uuid, Category>>,
    }

    impl InMemoryCategoryRepo {
        fn new() -> Self {
            Self {
                categories: Mutex::new(HashMap::new()),
            }
        }
    }

    #[async_trait]
    impl CategoryRepository for InMemoryCategoryRepo {
        async fn find_by_id(&self, id: &Uuid) -> Result<Option<Category>, ExpenseError> {
            Ok(self.categories.lock().unwrap().get(id).cloned())
        }

        async fn find_by_name(&self, name: &str) -> Result<Option<Category>, ExpenseError> {
            Ok(self
                .categories
                .lock()
                .unwrap()
                .values()
                .find(|c| c.name.eq_ignore_ascii_case(name))
                .cloned())
        }

        async fn list_all(&self) -> Result<Vec<Category>, ExpenseError> {
            Ok(self.categories.lock().unwrap().values().cloned().collect())
        }

        async fn save(&self, category: &Category) -> Result<(), ExpenseError> {
            self.categories
                .lock()
                .unwrap()
                .insert(category.id, category.clone());
            Ok(())
        }
    }

    struct InMemoryProviderRepo {
        providers: Mutex<HashMap<Uuid, Provider>>,
        expense_refs: Mutex<HashMap<Uuid, bool>>,
    }

    impl InMemoryProviderRepo {
        fn new() -> Self {
            Self {
                providers: Mutex::new(HashMap::new()),
                expense_refs: Mutex::new(HashMap::new()),
            }
        }

        fn set_expense_reference(&self, provider_id: Uuid, exists: bool) {
            self.expense_refs.lock().unwrap().insert(provider_id, exists);
        }
    }

    #[async_trait]
    impl ProviderRepository for InMemoryProviderRepo {
        async fn find_by_id(&self, id: &Uuid) -> Result<Option<Provider>, ExpenseError> {
            Ok(self.providers.lock().unwrap().get(id).cloned())
        }

        async fn find_by_cuit(&self, cuit: &CUIT) -> Result<Option<Provider>, ExpenseError> {
            Ok(self
                .providers
                .lock()
                .unwrap()
                .values()
                .find(|p| p.cuit == *cuit)
                .cloned())
        }

        async fn list_all(&self) -> Result<Vec<Provider>, ExpenseError> {
            Ok(self.providers.lock().unwrap().values().cloned().collect())
        }

        async fn save(&self, provider: &Provider) -> Result<(), ExpenseError> {
            self.providers
                .lock()
                .unwrap()
                .insert(provider.id, provider.clone());
            Ok(())
        }

        async fn exists_expense_reference(
            &self,
            provider_id: &Uuid,
        ) -> Result<bool, ExpenseError> {
            Ok(self
                .expense_refs
                .lock()
                .unwrap()
                .get(provider_id)
                .copied()
                .unwrap_or(false))
        }
    }

    // ────────────────────────────────────────────────────────
    // Helpers
    // ────────────────────────────────────────────────────────

    fn test_cuit() -> CUIT {
        CUIT::new("30546782197".to_string()).unwrap()
    }

    fn test_cuit_alt() -> CUIT {
        CUIT::new("30123456781".to_string()).unwrap()
    }

    fn test_period() -> YYYYMM {
        YYYYMM::new("202601".to_string()).unwrap()
    }

    fn test_money(amount: rust_decimal::Decimal) -> Money {
        Money::ars(amount)
    }

    fn test_uuids() -> (Uuid, Uuid, Uuid, Uuid) {
        (
            Uuid::parse_str("11111111-1111-1111-1111-111111111111").unwrap(),
            Uuid::parse_str("22222222-2222-2222-2222-222222222222").unwrap(),
            Uuid::parse_str("33333333-3333-3333-3333-333333333333").unwrap(),
            Uuid::parse_str("44444444-4444-4444-4444-444444444444").unwrap(),
        )
    }

    // ────────────────────────────────────────────────────────
    // ExpenseService tests
    // ────────────────────────────────────────────────────────

    #[tokio::test]
    async fn create_single_term_expense() {
        let repo = Arc::new(InMemoryExpenseRepo::new());
        let svc = ExpenseService::new(repo);
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let entries = svc
            .create(
                consorcio_id,
                test_period(),
                cat_id,
                con_id,
                "Factura de luz".into(),
                1,
                prov_id,
                None,
                test_money(dec!(15000.00)),
                ExpenseType::Ordinaria,
                created_by,
            )
            .await
            .unwrap();

        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.item, "Factura de luz");
        assert_eq!(e.term, 1);
        assert_eq!(e.total_terms, 1);
        assert_eq!(e.version, 0);
        assert!(!e.tombstone);
        assert_eq!(e.approval_status, ApprovalStatus::Approved);
    }

    #[tokio::test]
    async fn create_multi_term_expense() {
        let repo = Arc::new(InMemoryExpenseRepo::new());
        let svc = ExpenseService::new(repo);
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let entries = svc
            .create(
                consorcio_id,
                test_period(),
                cat_id,
                con_id,
                "Pintura edificio".into(),
                3,
                prov_id,
                None,
                test_money(dec!(900000.00)),
                ExpenseType::Extraordinaria,
                created_by,
            )
            .await
            .unwrap();

        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].term, 1);
        assert_eq!(entries[0].period_code.as_str(), "202601");
        assert_eq!(entries[1].term, 2);
        assert_eq!(entries[1].period_code.as_str(), "202602");
        assert_eq!(entries[2].term, 3);
        assert_eq!(entries[2].period_code.as_str(), "202603");

        for e in &entries {
            assert_eq!(e.total_terms, 3);
            assert_eq!(e.item, "Pintura edificio");
            assert_eq!(e.cost.amount, dec!(900000.00));
        }
    }

    #[tokio::test]
    async fn create_expense_zero_total_terms_rejected() {
        let repo = Arc::new(InMemoryExpenseRepo::new());
        let svc = ExpenseService::new(repo);
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let result = svc
            .create(
                consorcio_id,
                test_period(),
                cat_id,
                con_id,
                "Bad terms".into(),
                0,
                prov_id,
                None,
                test_money(dec!(1000.00)),
                ExpenseType::Ordinaria,
                created_by,
            )
            .await;

        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("total_terms must be at least 1"));
    }

    #[tokio::test]
    async fn list_expenses_applies_filters() {
        let repo = Arc::new(InMemoryExpenseRepo::new());
        let svc = ExpenseService::new(repo.clone());
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        svc.create(
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Ordinaria".into(),
            1,
            prov_id,
            None,
            test_money(dec!(1000.00)),
            ExpenseType::Ordinaria,
            created_by,
        )
        .await
        .unwrap();

        svc.create(
            consorcio_id,
            test_period(),
            cat_id,
            con_id,
            "Extra".into(),
            1,
            prov_id,
            None,
            test_money(dec!(5000.00)),
            ExpenseType::Extraordinaria,
            created_by,
        )
        .await
        .unwrap();

        let filters = ExpenseFilters {
            expense_type: Some(ExpenseType::Extraordinaria),
            ..Default::default()
        };
        let results = svc.list(&filters).await.unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].expense_type, ExpenseType::Extraordinaria);
    }

    #[tokio::test]
    async fn tombstone_expense_creates_new_version() {
        let repo = Arc::new(InMemoryExpenseRepo::new());
        let svc = ExpenseService::new(repo.clone());
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let entries = svc
            .create(
                consorcio_id,
                test_period(),
                cat_id,
                con_id,
                "To delete".into(),
                1,
                prov_id,
                None,
                test_money(dec!(5000.00)),
                ExpenseType::Ordinaria,
                created_by,
            )
            .await
            .unwrap();
        let expense_id = entries[0].id;

        let tombstoned = svc.tombstone(expense_id, created_by).await.unwrap();
        assert!(tombstoned.tombstone);
        assert_eq!(tombstoned.version, 1);

        let history = svc.get_version_history(&expense_id).await.unwrap();
        assert_eq!(history.len(), 2);
    }

    #[tokio::test]
    async fn tombstone_not_found_returns_error() {
        let repo = Arc::new(InMemoryExpenseRepo::new());
        let svc = ExpenseService::new(repo);

        let result = svc.tombstone(Uuid::new_v4(), Uuid::new_v4()).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not found"));
    }

    #[tokio::test]
    async fn approve_pending_extraordinary() {
        let repo = Arc::new(InMemoryExpenseRepo::new());
        let svc = ExpenseService::new(repo.clone());
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let entries = svc
            .create(
                consorcio_id,
                test_period(),
                cat_id,
                con_id,
                "Reparación ascensor".into(),
                1,
                prov_id,
                None,
                test_money(dec!(250000.00)),
                ExpenseType::Extraordinaria,
                created_by,
            )
            .await
            .unwrap();
        let expense_id = entries[0].id;

        let approved = svc.approve(&expense_id).await.unwrap();
        assert_eq!(approved.approval_status, ApprovalStatus::Approved);
    }

    #[tokio::test]
    async fn reject_pending_extraordinary() {
        let repo = Arc::new(InMemoryExpenseRepo::new());
        let svc = ExpenseService::new(repo.clone());
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let entries = svc
            .create(
                consorcio_id,
                test_period(),
                cat_id,
                con_id,
                "To reject".into(),
                1,
                prov_id,
                None,
                test_money(dec!(100000.00)),
                ExpenseType::Extraordinaria,
                created_by,
            )
            .await
            .unwrap();
        let expense_id = entries[0].id;

        let rejected = svc.reject(&expense_id).await.unwrap();
        assert_eq!(rejected.approval_status, ApprovalStatus::Rejected);
    }

    #[tokio::test]
    async fn cannot_approve_ordinary_expense() {
        let repo = Arc::new(InMemoryExpenseRepo::new());
        let svc = ExpenseService::new(repo.clone());
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let entries = svc
            .create(
                consorcio_id,
                test_period(),
                cat_id,
                con_id,
                "Ordinary".into(),
                1,
                prov_id,
                None,
                test_money(dec!(1000.00)),
                ExpenseType::Ordinaria,
                created_by,
            )
            .await
            .unwrap();

        let result = svc.approve(&entries[0].id).await;
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Only extraordinary expenses can be approved"));
    }

    #[tokio::test]
    async fn get_version_history_verifies_chain() {
        let repo = Arc::new(InMemoryExpenseRepo::new());
        let svc = ExpenseService::new(repo.clone());
        let (cat_id, con_id, prov_id, created_by) = test_uuids();
        let consorcio_id = Uuid::new_v4();

        let entries = svc
            .create(
                consorcio_id,
                test_period(),
                cat_id,
                con_id,
                "Chain test".into(),
                1,
                prov_id,
                None,
                test_money(dec!(1000.00)),
                ExpenseType::Ordinaria,
                created_by,
            )
            .await
            .unwrap();
        let expense_id = entries[0].id;

        svc.tombstone(expense_id, created_by).await.unwrap();

        let history = svc.get_version_history(&expense_id).await.unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].version, 0);
        assert_eq!(history[1].version, 1);
        assert!(history[1].tombstone);
    }

    // ────────────────────────────────────────────────────────
    // ConceptService tests
    // ────────────────────────────────────────────────────────

    #[tokio::test]
    async fn concept_create_and_get() {
        let repo = Arc::new(InMemoryConceptRepo::new());
        let svc = ConceptService::new(repo);

        let concept = svc
            .create("Luz".into(), ConceptGroup::Servicios)
            .await
            .unwrap();
        assert_eq!(concept.name, "Luz");

        let fetched = svc.get(&concept.id).await.unwrap();
        assert_eq!(fetched.name, "Luz");
    }

    #[tokio::test]
    async fn concept_duplicate_name_same_group_rejected() {
        let repo = Arc::new(InMemoryConceptRepo::new());
        let svc = ConceptService::new(repo);

        svc.create("Luz".into(), ConceptGroup::Servicios)
            .await
            .unwrap();
        let result = svc.create("Luz".into(), ConceptGroup::Servicios).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("already exists"));
    }

    #[tokio::test]
    async fn concept_same_name_different_group_allowed() {
        let repo = Arc::new(InMemoryConceptRepo::new());
        let svc = ConceptService::new(repo);

        svc.create("Luz".into(), ConceptGroup::Servicios)
            .await
            .unwrap();
        let result = svc.create("Luz".into(), ConceptGroup::Mantenimiento).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn concept_get_not_found() {
        let repo = Arc::new(InMemoryConceptRepo::new());
        let svc = ConceptService::new(repo);

        let result = svc.get(&Uuid::new_v4()).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not found"));
    }

    #[tokio::test]
    async fn concept_list_by_group() {
        let repo = Arc::new(InMemoryConceptRepo::new());
        let svc = ConceptService::new(repo);

        svc.create("Luz".into(), ConceptGroup::Servicios)
            .await
            .unwrap();
        svc.create("Agua".into(), ConceptGroup::Servicios)
            .await
            .unwrap();
        svc.create("Ascensor".into(), ConceptGroup::Mantenimiento)
            .await
            .unwrap();

        let servicios = svc.list_by_group(ConceptGroup::Servicios).await.unwrap();
        assert_eq!(servicios.len(), 2);

        let mantenimiento = svc.list_by_group(ConceptGroup::Mantenimiento).await.unwrap();
        assert_eq!(mantenimiento.len(), 1);
    }

    #[tokio::test]
    async fn concept_list_all() {
        let repo = Arc::new(InMemoryConceptRepo::new());
        let svc = ConceptService::new(repo);

        svc.create("Luz".into(), ConceptGroup::Servicios)
            .await
            .unwrap();
        svc.create("Ascensor".into(), ConceptGroup::Mantenimiento)
            .await
            .unwrap();

        let all = svc.list().await.unwrap();
        assert_eq!(all.len(), 2);
    }

    // ────────────────────────────────────────────────────────
    // CategoryService tests
    // ────────────────────────────────────────────────────────

    #[tokio::test]
    async fn category_create_and_get() {
        let repo = Arc::new(InMemoryCategoryRepo::new());
        let svc = CategoryService::new(repo);

        let category = svc.create("Servicios Públicos".into(), None).await.unwrap();
        assert_eq!(category.name, "Servicios Públicos");

        let fetched = svc.get(&category.id).await.unwrap();
        assert_eq!(fetched.name, "Servicios Públicos");
    }

    #[tokio::test]
    async fn category_duplicate_name_rejected() {
        let repo = Arc::new(InMemoryCategoryRepo::new());
        let svc = CategoryService::new(repo);

        svc.create("Mantenimiento".into(), None).await.unwrap();
        let result = svc.create("Mantenimiento".into(), None).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("already exists"));
    }

    #[tokio::test]
    async fn category_get_not_found() {
        let repo = Arc::new(InMemoryCategoryRepo::new());
        let svc = CategoryService::new(repo);

        let result = svc.get(&Uuid::new_v4()).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not found"));
    }

    #[tokio::test]
    async fn category_list_all() {
        let repo = Arc::new(InMemoryCategoryRepo::new());
        let svc = CategoryService::new(repo);

        svc.create("Cat A".into(), None).await.unwrap();
        svc.create("Cat B".into(), None).await.unwrap();

        let all = svc.list().await.unwrap();
        assert_eq!(all.len(), 2);
    }

    // ────────────────────────────────────────────────────────
    // ProviderService tests
    // ────────────────────────────────────────────────────────

    #[tokio::test]
    async fn provider_register_and_get() {
        let repo = Arc::new(InMemoryProviderRepo::new());
        let svc = ProviderService::new(repo);

        let provider = svc
            .register(
                test_cuit(),
                "EDENOR S.A.".into(),
                IvaCondition::ResponsableInscripto,
                ProviderType::Company,
                Some("facturas@edenor.com.ar".into()),
                None,
            )
            .await
            .unwrap();

        assert_eq!(provider.name, "EDENOR S.A.");
        assert!(!provider.tombstone);

        let fetched = svc.get(&provider.id).await.unwrap();
        assert_eq!(fetched.name, "EDENOR S.A.");
    }

    #[tokio::test]
    async fn provider_duplicate_cuit_rejected() {
        let repo = Arc::new(InMemoryProviderRepo::new());
        let svc = ProviderService::new(repo);

        svc.register(
            test_cuit(),
            "First".into(),
            IvaCondition::ResponsableInscripto,
            ProviderType::Company,
            None,
            None,
        )
        .await
        .unwrap();

        let result = svc
            .register(
                test_cuit(),
                "Second".into(),
                IvaCondition::Monotributista,
                ProviderType::Individual,
                None,
                None,
            )
            .await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("already exists"));
    }

    #[tokio::test]
    async fn provider_get_not_found() {
        let repo = Arc::new(InMemoryProviderRepo::new());
        let svc = ProviderService::new(repo);

        let result = svc.get(&Uuid::new_v4()).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not found"));
    }

    #[tokio::test]
    async fn provider_update() {
        let repo = Arc::new(InMemoryProviderRepo::new());
        let svc = ProviderService::new(repo);

        let provider = svc
            .register(
                test_cuit(),
                "Old Name".into(),
                IvaCondition::ResponsableInscripto,
                ProviderType::Company,
                None,
                None,
            )
            .await
            .unwrap();

        let updated = svc
            .update(
                &provider.id,
                Some("New Name".into()),
                None,
                None,
                None,
                None,
            )
            .await
            .unwrap();

        assert_eq!(updated.name, "New Name");
        assert!(updated.updated_at > provider.updated_at);
    }

    #[tokio::test]
    async fn provider_update_not_found() {
        let repo = Arc::new(InMemoryProviderRepo::new());
        let svc = ProviderService::new(repo);

        let result = svc
            .update(&Uuid::new_v4(), Some("X".into()), None, None, None, None)
            .await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not found"));
    }

    #[tokio::test]
    async fn provider_tombstone_success() {
        let repo = Arc::new(InMemoryProviderRepo::new());
        let svc = ProviderService::new(repo.clone());

        let provider = svc
            .register(
                test_cuit(),
                "To tombstone".into(),
                IvaCondition::ResponsableInscripto,
                ProviderType::Company,
                None,
                None,
            )
            .await
            .unwrap();

        // No expense references → tombstone allowed
        repo.set_expense_reference(provider.id, false);

        let tombstoned = svc.tombstone(&provider.id).await.unwrap();
        assert!(tombstoned.tombstone);
    }

    #[tokio::test]
    async fn provider_tombstone_with_references_rejected() {
        let repo = Arc::new(InMemoryProviderRepo::new());
        let svc = ProviderService::new(repo.clone());

        let provider = svc
            .register(
                test_cuit(),
                "Referenced provider".into(),
                IvaCondition::ResponsableInscripto,
                ProviderType::Company,
                None,
                None,
            )
            .await
            .unwrap();

        repo.set_expense_reference(provider.id, true);

        let result = svc.tombstone(&provider.id).await;
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("referenced by existing expenses"));
    }

    #[tokio::test]
    async fn provider_list_all() {
        let repo = Arc::new(InMemoryProviderRepo::new());
        let svc = ProviderService::new(repo);

        svc.register(
            test_cuit(),
            "A".into(),
            IvaCondition::ResponsableInscripto,
            ProviderType::Company,
            None,
            None,
        )
        .await
        .unwrap();
        svc.register(
            test_cuit_alt(),
            "B".into(),
            IvaCondition::Monotributista,
            ProviderType::Individual,
            None,
            None,
        )
        .await
        .unwrap();

        let all = svc.list().await.unwrap();
        assert_eq!(all.len(), 2);
    }

    #[tokio::test]
    async fn provider_register_with_invalid_email_rejected() {
        let repo = Arc::new(InMemoryProviderRepo::new());
        let svc = ProviderService::new(repo);

        let result = svc
            .register(
                test_cuit(),
                "Bad Email".into(),
                IvaCondition::ResponsableInscripto,
                ProviderType::Company,
                Some("not-an-email".into()),
                None,
            )
            .await;

        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("contact_email is invalid"));
    }
}
