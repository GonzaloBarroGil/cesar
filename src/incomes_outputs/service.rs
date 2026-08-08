use super::domain::*;
use crate::consorcio::domain::{PeriodRepository, PeriodStatus};
use crate::invoices::domain::InvoiceRepository;
use crate::shared::error::AppError;
use crate::shared::types::{EntityId, IvaCondition, Money, Timestamp, YYYYMM};
use chrono::NaiveDate;
use std::collections::HashMap;
use std::sync::Arc;

/// Application service for income-output entries.
///
/// Coordinates between handlers and the domain/repository layers.
/// All business rules are enforced by the domain model; the service
/// orchestrates persistence and converts domain errors to `AppError`.
pub struct IncomeOutputService<R: IncomeOutputRepository> {
    repo: Arc<R>,
    period_repo: Arc<dyn PeriodRepository>,
    invoice_repo: Arc<dyn InvoiceRepository>,
}

impl<R: IncomeOutputRepository> IncomeOutputService<R> {
    pub fn new(
        repo: Arc<R>,
        period_repo: Arc<dyn PeriodRepository>,
        invoice_repo: Arc<dyn InvoiceRepository>,
    ) -> Self {
        Self { repo, period_repo, invoice_repo }
    }

    /// Creates a new income-output entry.
    ///
    /// Validates the entry via `IncomeOutput::new()` (amount > 0, direction-sub_type
    /// consistency, migration tags), validates period and date constraints,
    /// and persists it through the repository.
    #[tracing::instrument(skip(self))]
    pub async fn create_entry(
        &self,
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
        tags: Vec<String>,
        created_by: EntityId,
        created_at: Timestamp,
        renter_is_ri: bool,
    ) -> Result<IncomeOutput, AppError> {
        let entry = IncomeOutput::new(
            id,
            consorcio_id,
            period_code.clone(),
            direction,
            sub_type,
            date,
            amount,
            description,
            invoice_id,
            recibo_id,
            tags,
            created_by,
            created_at,
        )?;

        // ── Period validation ──
        let period = self
            .period_repo
            .find_by_code(consorcio_id, period_code.as_str())
            .await
            .map_err(|e| AppError::Internal(format!("Period lookup failed: {e}")))?
            .ok_or(AppError::Validation("Period not found".into()))?;

        if period.status == PeriodStatus::Archived {
            return Err(AppError::from(IncomeOutputError::PeriodArchived));
        }

        // ── Date within period range ──
        if date < period.start_date || date > period.end_date {
            return Err(AppError::from(IncomeOutputError::DateOutOfPeriodRange));
        }

        // ── INCOME_RENT + RI requires invoice ──
        if sub_type == FlowSubType::IncomeRent && renter_is_ri && invoice_id.is_none() {
            return Err(AppError::Validation(
                "INCOME_RENT from RI renter requires an invoice".into(),
            ));
        }

        // ── Invoice validation (I10) ──
        if let Some(inv_id) = invoice_id {
            let invoice = self
                .invoice_repo
                .find_by_id(inv_id)
                .await
                .map_err(|e| AppError::Internal(format!("Invoice lookup failed: {e}")))?
                .ok_or(AppError::from(IncomeOutputError::InvoiceNotFound))?;
            if invoice.consorcio_id != consorcio_id {
                return Err(AppError::from(IncomeOutputError::InvoiceWrongConsorcio));
            }
        }

        Ok(self.repo.create(&entry).await?)
    }

    /// Updates an existing income-output entry.
    ///
    /// Loads the current version, validates it is not cancelled, creates a new
    /// append-only version with an updated hash chain, and persists it.
    /// Direction is immutable (enforced by the absence of a `direction` field
    /// on `IncomeOutputUpdate`).
    #[tracing::instrument(skip(self, update))]
    pub async fn update_entry(
        &self,
        consorcio_id: EntityId,
        entry_id: EntityId,
        update: &IncomeOutputUpdate,
    ) -> Result<IncomeOutput, AppError> {
        let existing = self.repo.get(consorcio_id, entry_id).await?;
        let new_version = existing.new_version(update)?;
        Ok(self.repo.update_version(&existing, &new_version).await?)
    }

    /// Retrieves a single income-output entry by id.
    #[tracing::instrument(skip(self))]
    pub async fn get_entry(
        &self,
        consorcio_id: EntityId,
        entry_id: EntityId,
    ) -> Result<IncomeOutput, AppError> {
        Ok(self.repo.get(consorcio_id, entry_id).await?)
    }

    /// Cancels an income-output entry (append-only tombstone).
    ///
    /// Loads the current version, creates a new version with `tombstone = true`
    /// and `status = Cancelled`, and persists it. The original version is preserved.
    #[tracing::instrument(skip(self))]
    pub async fn cancel_entry(
        &self,
        consorcio_id: EntityId,
        entry_id: EntityId,
    ) -> Result<IncomeOutput, AppError> {
        let existing = self.repo.get(consorcio_id, entry_id).await?;
        let cancelled = existing.cancel()?;
        Ok(self.repo.update_version(&existing, &cancelled).await?)
    }

    /// Lists income-output entries matching the given filters.
    #[tracing::instrument(skip(self, filters))]
    pub async fn list(
        &self,
        consorcio_id: EntityId,
        filters: &ListFilters,
    ) -> Result<Vec<IncomeOutput>, AppError> {
        filters.validate_date_range()?;
        Ok(self.repo.list(consorcio_id, filters).await?)
    }

    /// Returns a financial summary for a single period.
    #[tracing::instrument(skip(self))]
    pub async fn get_financial_summary(
        &self,
        consorcio_id: EntityId,
        period_code: &YYYYMM,
    ) -> Result<FinancialSummary, AppError> {
        Ok(self.repo.get_financial_summary(consorcio_id, period_code).await?)
    }

    /// Returns cross-period financial summaries with opening/closing balances.
    #[tracing::instrument(skip(self))]
    pub async fn get_cross_period_summary(
        &self,
        consorcio_id: EntityId,
        start_period: &YYYYMM,
        end_period: &YYYYMM,
    ) -> Result<HashMap<String, FinancialSummary>, AppError> {
        Ok(self
            .repo
            .get_cross_period_summary(consorcio_id, start_period, end_period)
            .await?)
    }
}

// ── Unit tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consorcio::domain::Period;
    use crate::shared::types::{Percentage, Timestamp};
    use chrono::Utc;
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;
    use uuid::Uuid;

    // Reuse helpers identical to domain tests
    fn yyyymm(s: &str) -> YYYYMM {
        YYYYMM::new(s.to_string()).unwrap()
    }

    fn timestamp() -> Timestamp {
        Utc::now()
    }

    fn test_id() -> EntityId {
        Uuid::parse_str("a1b2c3d4-e5f6-7890-abcd-ef1234567890").unwrap()
    }

    fn consorcio_id() -> EntityId {
        Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap()
    }

    fn user_id() -> EntityId {
        Uuid::parse_str("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee").unwrap()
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
            Uuid::parse_str("b2c3d4e5-f6a7-8901-bcde-f12345678901").unwrap(),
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

    // ── Mock repository ───────────────────────────────────────────────────────

    /// In-memory repository for unit testing the service layer.
    struct MockIncomeOutputRepo {
        entries: tokio::sync::Mutex<Vec<IncomeOutput>>,
    }

    impl MockIncomeOutputRepo {
        fn new() -> Self {
            Self {
                entries: tokio::sync::Mutex::new(Vec::new()),
            }
        }
    }

    #[async_trait::async_trait]
    impl IncomeOutputRepository for MockIncomeOutputRepo {
        async fn create(&self, entry: &IncomeOutput) -> Result<IncomeOutput, IncomeOutputError> {
            let mut entries = self.entries.lock().await;
            entries.push(entry.clone());
            Ok(entry.clone())
        }

        async fn get(
            &self,
            _consorcio_id: EntityId,
            entry_id: EntityId,
        ) -> Result<IncomeOutput, IncomeOutputError> {
            let entries = self.entries.lock().await;
            entries
                .iter()
                .filter(|e| e.id == entry_id)
                .max_by_key(|e| e.version)
                .cloned()
                .ok_or(IncomeOutputError::EntryNotFound)
        }

        async fn get_versions(
            &self,
            _consorcio_id: EntityId,
            entry_id: EntityId,
        ) -> Result<Vec<IncomeOutput>, IncomeOutputError> {
            let entries = self.entries.lock().await;
            let versions: Vec<_> = entries.iter().filter(|e| e.id == entry_id).cloned().collect();
            if versions.is_empty() {
                Err(IncomeOutputError::EntryNotFound)
            } else {
                Ok(versions)
            }
        }

        async fn list(
            &self,
            _consorcio_id: EntityId,
            _filters: &ListFilters,
        ) -> Result<Vec<IncomeOutput>, IncomeOutputError> {
            let entries = self.entries.lock().await;
            let latest: HashMap<EntityId, &IncomeOutput> = entries
                .iter()
                .fold(HashMap::new(), |mut acc, e| {
                    acc.entry(e.id)
                        .and_modify(|prev| {
                            if e.version > prev.version {
                                *prev = e;
                            }
                        })
                        .or_insert(e);
                    acc
                });
            Ok(latest
                .into_values()
                .filter(|e| !e.tombstone)
                .cloned()
                .collect())
        }

        async fn update_version(
            &self,
            _previous: &IncomeOutput,
            new_version: &IncomeOutput,
        ) -> Result<IncomeOutput, IncomeOutputError> {
            let mut entries = self.entries.lock().await;
            entries.push(new_version.clone());
            Ok(new_version.clone())
        }

        async fn get_financial_summary(
            &self,
            _consorcio_id: EntityId,
            _period_code: &YYYYMM,
        ) -> Result<FinancialSummary, IncomeOutputError> {
            let entries = self.entries.lock().await;
            let latest: HashMap<EntityId, &IncomeOutput> = entries
                .iter()
                .fold(HashMap::new(), |mut acc, e| {
                    acc.entry(e.id)
                        .and_modify(|prev| {
                            if e.version > prev.version {
                                *prev = e;
                            }
                        })
                        .or_insert(e);
                    acc
                });

            let mut total_income = Decimal::ZERO;
            let mut total_output = Decimal::ZERO;

            for entry in latest.values().filter(|e| !e.tombstone) {
                match entry.direction {
                    FlowDirection::Income => total_income += entry.amount.amount,
                    FlowDirection::Output => total_output += entry.amount.amount,
                }
            }

            Ok(FinancialSummary {
                total_income: Money::ars(total_income),
                total_output: Money::ars(total_output),
                net_flow: Money::ars(total_income - total_output),
                opening_balance: None,
                closing_balance: None,
            })
        }

        async fn get_cross_period_summary(
            &self,
            consorcio_id: EntityId,
            _start_period: &YYYYMM,
            _end_period: &YYYYMM,
        ) -> Result<HashMap<String, FinancialSummary>, IncomeOutputError> {
            let summary = self.get_financial_summary(consorcio_id, _start_period).await?;
            let mut map = HashMap::new();
            map.insert(_start_period.as_str().to_string(), summary);
            Ok(map)
        }
    }

    fn service() -> IncomeOutputService<MockIncomeOutputRepo> {
        IncomeOutputService::new(
            Arc::new(MockIncomeOutputRepo::new()),
            Arc::new(MockPeriodRepo),
            Arc::new(MockInvoiceRepo),
        )
    }

    // ── Mock invoice repo ──────────────────────────────────────────────────────

    struct MockInvoiceRepo;

    #[async_trait::async_trait]
    impl InvoiceRepository for MockInvoiceRepo {
        async fn find_by_id(&self, _id: Uuid) -> Result<Option<crate::invoices::domain::Invoice>, crate::invoices::domain::InvoiceError> { Ok(None) }
        async fn find_by_cae(&self, _cae: &crate::invoices::domain::CAE) -> Result<Option<crate::invoices::domain::Invoice>, crate::invoices::domain::InvoiceError> { Ok(None) }
        async fn find_by_tipo_pv_numero(&self, _tipo: crate::invoices::domain::InvoiceType, _pv: crate::invoices::domain::PuntoVenta, _n: u32) -> Result<Option<crate::invoices::domain::Invoice>, crate::invoices::domain::InvoiceError> { Ok(None) }
        async fn find_nota_credito_by_id(&self, _id: Uuid) -> Result<Option<crate::invoices::domain::NotaCredito>, crate::invoices::domain::InvoiceError> { Ok(None) }
        async fn find_nota_debito_by_id(&self, _id: Uuid) -> Result<Option<crate::invoices::domain::NotaDebito>, crate::invoices::domain::InvoiceError> { Ok(None) }
        async fn next_numero_comprobante(&self, _tipo: crate::invoices::domain::InvoiceType, _pv: crate::invoices::domain::PuntoVenta) -> Result<u32, crate::invoices::domain::InvoiceError> { Ok(1) }
        async fn calculate_remaining_amount(&self, _invoice_id: Uuid) -> Result<Money, crate::invoices::domain::InvoiceError> { Ok(Money::zero()) }
        async fn insert(&self, invoice: &crate::invoices::domain::Invoice) -> Result<crate::invoices::domain::Invoice, crate::invoices::domain::InvoiceError> { Ok(invoice.clone()) }
        async fn insert_nota_credito(&self, nc: &crate::invoices::domain::NotaCredito) -> Result<crate::invoices::domain::NotaCredito, crate::invoices::domain::InvoiceError> { Ok(nc.clone()) }
        async fn insert_nota_debito(&self, nd: &crate::invoices::domain::NotaDebito) -> Result<crate::invoices::domain::NotaDebito, crate::invoices::domain::InvoiceError> { Ok(nd.clone()) }
        async fn update(&self, invoice: &crate::invoices::domain::Invoice) -> Result<crate::invoices::domain::Invoice, crate::invoices::domain::InvoiceError> { Ok(invoice.clone()) }
        async fn update_nota_credito(&self, nc: &crate::invoices::domain::NotaCredito) -> Result<crate::invoices::domain::NotaCredito, crate::invoices::domain::InvoiceError> { Ok(nc.clone()) }
        async fn update_nota_debito(&self, nd: &crate::invoices::domain::NotaDebito) -> Result<crate::invoices::domain::NotaDebito, crate::invoices::domain::InvoiceError> { Ok(nd.clone()) }
        async fn list(&self, _query: &crate::invoices::domain::ListInvoicesQuery) -> Result<Vec<crate::invoices::domain::Invoice>, crate::invoices::domain::InvoiceError> { Ok(vec![]) }
    }

    // ── Mock period repo ──────────────────────────────────────────────────────

    struct MockPeriodRepo;

    #[async_trait::async_trait]
    impl PeriodRepository for MockPeriodRepo {
        async fn save(&self, _p: &Period) -> Result<(), AppError> { Ok(()) }
        async fn find_by_id(&self, _id: EntityId) -> Result<Option<Period>, AppError> { Ok(None) }
        async fn find_by_code(&self, _consorcio_id: EntityId, code: &str) -> Result<Option<Period>, AppError> {
            let yyyymm = YYYYMM::new(code.to_string()).unwrap();
            let period = Period::new(
                Uuid::now_v7(),
                consorcio_id(),
                yyyymm,
                NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
                NaiveDate::from_ymd_opt(2026, 3, 31).unwrap(),
                NaiveDate::from_ymd_opt(2026, 4, 15).unwrap(),
                Utc::now(),
            )
            .unwrap();
            Ok(Some(period))
        }
        async fn find_open_period(&self, _consorcio_id: EntityId) -> Result<Option<Period>, AppError> { Ok(None) }
        async fn find_by_consorcio(&self, _consorcio_id: EntityId) -> Result<Vec<Period>, AppError> { Ok(vec![]) }
        async fn find_by_status(&self, _consorcio_id: EntityId, _status: PeriodStatus) -> Result<Vec<Period>, AppError> { Ok(vec![]) }
        async fn delete(&self, _id: EntityId) -> Result<(), AppError> { Ok(()) }
    }

    // ── create_entry tests ────────────────────────────────────────────────────

    #[tokio::test]
    async fn create_entry_success() {
        let svc = service();
        let entry = valid_income_entry();
        let result = svc
            .create_entry(
                entry.id,
                entry.consorcio_id,
                entry.period_code.clone(),
                entry.direction,
                entry.sub_type,
                entry.date,
                entry.amount.clone(),
                entry.description.clone(),
                entry.invoice_id,
                entry.recibo_id,
                entry.tags.clone(),
                entry.created_by,
                entry.created_at,
                false,
            )
            .await;

        assert!(result.is_ok());
        let created = result.unwrap();
        assert_eq!(created.id, entry.id);
        assert_eq!(created.status, IncomeOutputStatus::Active);
        assert_eq!(created.version, 1);
        assert!(!created.hash.is_empty());
    }

    #[tokio::test]
    async fn create_entry_zero_amount_rejected() {
        let svc = service();
        let result = svc
            .create_entry(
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
                false,
            )
            .await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::Validation(msg) => assert!(msg.contains("greater than zero")),
            other => panic!("Expected Validation, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn create_entry_direction_mismatch_rejected() {
        let svc = service();
        let result = svc
            .create_entry(
                test_id(),
                consorcio_id(),
                yyyymm("202603"),
                FlowDirection::Income,
                FlowSubType::OutputSalaryTemp, // mismatch
                NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(),
                Money::ars(dec!(5000.00)),
                "Mismatch".to_string(),
                None,
                None,
                vec![],
                user_id(),
                timestamp(),
                false,
            )
            .await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::Validation(msg) => assert!(msg.contains("does not match")),
            other => panic!("Expected Validation, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn create_entry_temp_output_auto_tags() {
        let svc = service();
        let entry = valid_output_entry();
        let result = svc
            .create_entry(
                entry.id,
                entry.consorcio_id,
                entry.period_code.clone(),
                entry.direction,
                entry.sub_type,
                entry.date,
                entry.amount.clone(),
                entry.description.clone(),
                entry.invoice_id,
                entry.recibo_id,
                vec![],
                entry.created_by,
                entry.created_at,
                false,
            )
            .await;

        let created = result.unwrap();
        assert!(created.tags.contains(&"MIGRATE_TO_SALARY_MODULE".to_string()));
    }

    // ── update_entry tests ────────────────────────────────────────────────────

    #[tokio::test]
    async fn update_entry_success() {
        let svc = service();
        let entry = valid_income_entry();

        svc.create_entry(
            entry.id,
            entry.consorcio_id,
            entry.period_code.clone(),
            entry.direction,
            entry.sub_type,
            entry.date,
            entry.amount.clone(),
            entry.description.clone(),
            entry.invoice_id,
            entry.recibo_id,
            entry.tags.clone(),
            entry.created_by,
            entry.created_at,
            false,
        )
        .await
        .unwrap();

        let update = IncomeOutputUpdate {
            description: Some("Updated description".to_string()),
            amount: Some(Money::ars(dec!(20000.00))),
            ..Default::default()
        };

        let result = svc.update_entry(consorcio_id(), entry.id, &update).await;

        assert!(result.is_ok());
        let updated = result.unwrap();
        assert_eq!(updated.version, 2);
        assert_eq!(updated.description, "Updated description");
        assert_eq!(updated.amount.amount, dec!(20000.00));
        assert_ne!(updated.hash, entry.hash);
    }

    #[tokio::test]
    async fn update_entry_not_found() {
        let svc = service();
        let update = IncomeOutputUpdate::default();
        let result = svc
            .update_entry(consorcio_id(), test_id(), &update)
            .await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::NotFound(msg) => assert!(msg.contains("not found")),
            other => panic!("Expected NotFound, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn update_entry_cancelled_fails() {
        let svc = service();
        let entry = valid_income_entry();

        svc.create_entry(
            entry.id,
            entry.consorcio_id,
            entry.period_code.clone(),
            entry.direction,
            entry.sub_type,
            entry.date,
            entry.amount.clone(),
            entry.description.clone(),
            entry.invoice_id,
            entry.recibo_id,
            entry.tags.clone(),
            entry.created_by,
            entry.created_at,
            false,
        )
        .await
        .unwrap();

        svc.cancel_entry(consorcio_id(), entry.id).await.unwrap();

        let update = IncomeOutputUpdate {
            description: Some("Should fail".to_string()),
            ..Default::default()
        };
        let result = svc.update_entry(consorcio_id(), entry.id, &update).await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::BusinessRule(msg) => assert!(msg.contains("CANCELLED")),
            other => panic!("Expected BusinessRule, got {:?}", other),
        }
    }

    // ── cancel_entry tests ────────────────────────────────────────────────────

    #[tokio::test]
    async fn cancel_entry_success() {
        let svc = service();
        let entry = valid_income_entry();

        svc.create_entry(
            entry.id,
            entry.consorcio_id,
            entry.period_code.clone(),
            entry.direction,
            entry.sub_type,
            entry.date,
            entry.amount.clone(),
            entry.description.clone(),
            entry.invoice_id,
            entry.recibo_id,
            entry.tags.clone(),
            entry.created_by,
            entry.created_at,
            false,
        )
        .await
        .unwrap();

        let result = svc.cancel_entry(consorcio_id(), entry.id).await;

        assert!(result.is_ok());
        let cancelled = result.unwrap();
        assert_eq!(cancelled.status, IncomeOutputStatus::Cancelled);
        assert!(cancelled.tombstone);
        assert_eq!(cancelled.version, 2);
    }

    #[tokio::test]
    async fn cancel_entry_not_found() {
        let svc = service();
        let result = svc.cancel_entry(consorcio_id(), test_id()).await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::NotFound(msg) => assert!(msg.contains("not found")),
            other => panic!("Expected NotFound, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn cancel_entry_already_cancelled_fails() {
        let svc = service();
        let entry = valid_income_entry();

        svc.create_entry(
            entry.id,
            entry.consorcio_id,
            entry.period_code.clone(),
            entry.direction,
            entry.sub_type,
            entry.date,
            entry.amount.clone(),
            entry.description.clone(),
            entry.invoice_id,
            entry.recibo_id,
            entry.tags.clone(),
            entry.created_by,
            entry.created_at,
            false,
        )
        .await
        .unwrap();

        svc.cancel_entry(consorcio_id(), entry.id).await.unwrap();

        let result = svc.cancel_entry(consorcio_id(), entry.id).await;
        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::BusinessRule(msg) => assert!(msg.contains("CANCELLED")),
            other => panic!("Expected BusinessRule, got {:?}", other),
        }
    }

    // ── list tests ────────────────────────────────────────────────────────────

    #[tokio::test]
    async fn list_returns_active_entries() {
        let svc = service();
        let e1 = valid_income_entry();
        let e2 = valid_output_entry();

        svc.create_entry(
            e1.id,
            e1.consorcio_id,
            e1.period_code.clone(),
            e1.direction,
            e1.sub_type,
            e1.date,
            e1.amount.clone(),
            e1.description.clone(),
            e1.invoice_id,
            e1.recibo_id,
            e1.tags.clone(),
            e1.created_by,
            e1.created_at,
            false,
        )
        .await
        .unwrap();

        svc.create_entry(
            e2.id,
            e2.consorcio_id,
            e2.period_code.clone(),
            e2.direction,
            e2.sub_type,
            e2.date,
            e2.amount.clone(),
            e2.description.clone(),
            e2.invoice_id,
            e2.recibo_id,
            e2.tags.clone(),
            e2.created_by,
            e2.created_at,
            false,
        )
        .await
        .unwrap();

        let entries = svc.list(consorcio_id(), &ListFilters::default()).await.unwrap();
        assert_eq!(entries.len(), 2);
    }

    #[tokio::test]
    async fn list_excludes_cancelled_entries() {
        let svc = service();
        let entry = valid_income_entry();

        svc.create_entry(
            entry.id,
            entry.consorcio_id,
            entry.period_code.clone(),
            entry.direction,
            entry.sub_type,
            entry.date,
            entry.amount.clone(),
            entry.description.clone(),
            entry.invoice_id,
            entry.recibo_id,
            entry.tags.clone(),
            entry.created_by,
            entry.created_at,
            false,
        )
        .await
        .unwrap();

        svc.cancel_entry(consorcio_id(), entry.id).await.unwrap();

        let entries = svc.list(consorcio_id(), &ListFilters::default()).await.unwrap();
        assert!(entries.is_empty());
    }

    #[tokio::test]
    async fn list_invalid_date_range_rejected() {
        let svc = service();
        let filters = ListFilters {
            date_from: Some(NaiveDate::from_ymd_opt(2026, 3, 20).unwrap()),
            date_to: Some(NaiveDate::from_ymd_opt(2026, 3, 10).unwrap()),
            ..Default::default()
        };

        let result = svc.list(consorcio_id(), &filters).await;
        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::Validation(msg) => assert!(msg.contains("date_from")),
            other => panic!("Expected Validation, got {:?}", other),
        }
    }

    // ── get_financial_summary tests ───────────────────────────────────────────

    #[tokio::test]
    async fn financial_summary_empty() {
        let svc = service();
        let summary = svc
            .get_financial_summary(consorcio_id(), &yyyymm("202603"))
            .await
            .unwrap();

        assert_eq!(summary.total_income.amount, Decimal::ZERO);
        assert_eq!(summary.total_output.amount, Decimal::ZERO);
        assert_eq!(summary.net_flow.amount, Decimal::ZERO);
    }

    #[tokio::test]
    async fn financial_summary_with_entries() {
        let svc = service();
        let income = valid_income_entry();
        let output = valid_output_entry();

        svc.create_entry(
            income.id,
            income.consorcio_id,
            income.period_code.clone(),
            income.direction,
            income.sub_type,
            income.date,
            income.amount.clone(),
            income.description.clone(),
            income.invoice_id,
            income.recibo_id,
            income.tags.clone(),
            income.created_by,
            income.created_at,
            false,
        )
        .await
        .unwrap();

        svc.create_entry(
            output.id,
            output.consorcio_id,
            output.period_code.clone(),
            output.direction,
            output.sub_type,
            output.date,
            output.amount.clone(),
            output.description.clone(),
            output.invoice_id,
            output.recibo_id,
            output.tags.clone(),
            output.created_by,
            output.created_at,
            false,
        )
        .await
        .unwrap();

        let summary = svc
            .get_financial_summary(consorcio_id(), &yyyymm("202603"))
            .await
            .unwrap();

        assert_eq!(summary.total_income.amount, dec!(15000.00));
        assert_eq!(summary.total_output.amount, dec!(85000.00));
        assert_eq!(summary.net_flow.amount, dec!(-70000.00));
    }

    #[tokio::test]
    async fn financial_summary_excludes_cancelled() {
        let svc = service();
        let income = valid_income_entry();

        svc.create_entry(
            income.id,
            income.consorcio_id,
            income.period_code.clone(),
            income.direction,
            income.sub_type,
            income.date,
            income.amount.clone(),
            income.description.clone(),
            income.invoice_id,
            income.recibo_id,
            income.tags.clone(),
            income.created_by,
            income.created_at,
            false,
        )
        .await
        .unwrap();

        svc.cancel_entry(consorcio_id(), income.id).await.unwrap();

        let summary = svc
            .get_financial_summary(consorcio_id(), &yyyymm("202603"))
            .await
            .unwrap();

        assert_eq!(summary.total_income.amount, Decimal::ZERO);
        assert_eq!(summary.net_flow.amount, Decimal::ZERO);
    }

    // ── get_cross_period_summary tests ────────────────────────────────────────

    #[tokio::test]
    async fn cross_period_summary_returns_map() {
        let svc = service();
        let result = svc
            .get_cross_period_summary(consorcio_id(), &yyyymm("202601"), &yyyymm("202603"))
            .await
            .unwrap();

        assert!(result.contains_key("202601"));
    }
}
