use crate::consorcio::domain::{
    PeriodRepository, PeriodStatus, UnidadFuncionalRepository,
};
use crate::invoices::domain::{PuntoVenta, Recibo, ReciboRepository, ReceiptType};
use crate::payments::domain::{
    Payment, PaymentError, PaymentFilters, PaymentHistoryEntry, PaymentMethod,
    PaymentRepository, UnitBalance,
};
use crate::shared::error::AppError;
use crate::shared::types::{EntityId, IvaCondition, Money, YYYYMM};
use chrono::NaiveDate;
use std::sync::Arc;
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Error conversion
// ---------------------------------------------------------------------------

impl From<PaymentError> for AppError {
    fn from(err: PaymentError) -> Self {
        match &err {
            PaymentError::PaymentNotFound(_) | PaymentError::NotFound(_) => {
                AppError::NotFound(err.to_string())
            }
            PaymentError::PaymentAlreadyReversed(_)
                | PaymentError::PeriodArchived { .. }
                | PaymentError::PeriodClosed { .. } => {
                AppError::Conflict(err.to_string())
            }
            PaymentError::ConsorcioIvaNotConfigured(_) | PaymentError::BusinessRule(_) => {
                AppError::BusinessRule(err.to_string())
            }
            PaymentError::Database(_) | PaymentError::UnitNotFound { .. } | PaymentError::UnitNotInConsorcio { .. } => {
                AppError::Internal(err.to_string())
            }
            _ => AppError::Validation(err.to_string()),
        }
    }
}

// ---------------------------------------------------------------------------
// Service parameters
// ---------------------------------------------------------------------------

/// Input parameters for creating a payment.
#[derive(Debug, Clone)]
pub struct CreatePaymentParams {
    pub consorcio_id: EntityId,
    pub unit_id: EntityId,
    pub period_code: YYYYMM,
    pub consorcio_iva: IvaCondition,
    pub payment_date: NaiveDate,
    pub amount: Money,
    pub method: PaymentMethod,
    pub has_voucher: bool,
    pub voucher_ref: Option<String>,
    pub notes: Option<String>,
    pub created_by: EntityId,
}

// ---------------------------------------------------------------------------
// PaymentService
// ---------------------------------------------------------------------------

/// Domain service for payment operations.
///
/// Coordinates payment creation, reversal, balance queries, and automatic
/// Recibo B/C generation via `ReciboRepository`.
pub struct PaymentService {
    payment_repo: Arc<dyn PaymentRepository>,
    recibo_repo: Arc<dyn ReciboRepository>,
    punto_venta: u16,
    period_repo: Arc<dyn PeriodRepository>,
    uf_repo: Arc<dyn UnidadFuncionalRepository>,
}

impl PaymentService {
    pub fn new(
        payment_repo: Arc<dyn PaymentRepository>,
        recibo_repo: Arc<dyn ReciboRepository>,
        punto_venta: u16,
        period_repo: Arc<dyn PeriodRepository>,
        uf_repo: Arc<dyn UnidadFuncionalRepository>,
    ) -> Self {
        Self {
            payment_repo,
            recibo_repo,
            punto_venta,
            period_repo,
            uf_repo,
        }
    }

    /// Registers a new ACTIVE payment and auto-generates a Recibo B/C.
    ///
    /// # Workflow
    /// 1. Validates amount > 0 and date ≤ today (via `Payment::new`).
    /// 2. For CASH payments without a voucher, appends a NO_VOUCHER warning note.
    /// 3. Creates and persists a `Recibo` (type B or C).
    /// 4. Attaches the recibo to the payment and persists it.
    #[tracing::instrument(skip(self), fields(
        consorcio_id = %params.consorcio_id,
        unit_id = %params.unit_id,
        period_code = %params.period_code,
    ))]
    pub async fn create_payment(
        &self,
        params: CreatePaymentParams,
        today: NaiveDate,
    ) -> Result<Payment, AppError> {
        // ── Validate period exists, is not ARCHIVED ──
        let period = self
            .period_repo
            .find_by_code(params.consorcio_id, params.period_code.as_str())
            .await
            .map_err(|e| AppError::Internal(format!("Period lookup failed: {e}")))?
            .ok_or(AppError::Validation("Period not found".into()))?;

        if period.status == PeriodStatus::Archived {
            return Err(AppError::from(PaymentError::PeriodArchived {
                period_code: params.period_code.as_str().to_string(),
            }));
        }

        // ── Validate unit exists and belongs to consorcio ──
        let uf = self
            .uf_repo
            .find_by_id(params.unit_id)
            .await
            .map_err(|e| AppError::Internal(format!("Unit lookup failed: {e}")))?
            .ok_or(AppError::from(PaymentError::UnitNotFound {
                unit_id: params.unit_id.to_string(),
                consorcio_id: params.consorcio_id,
            }))?;

        if uf.consorcio_id != params.consorcio_id {
            return Err(AppError::from(PaymentError::UnitNotInConsorcio {
                unit_id: uf.code.to_string(),
                consorcio_id: params.consorcio_id,
            }));
        }

        let payment_id = Uuid::now_v7();

        let mut notes = params.notes;

        // ── I4: Cash without voucher → append warning ──
        let no_voucher = params.method == PaymentMethod::Cash && !params.has_voucher;
        if no_voucher {
            let warning = "[NO_VOUCHER] Pago en efectivo sin comprobante físico";
            notes = match notes {
                Some(existing) => Some(format!("{}. {}", existing, warning)),
                None => Some(warning.to_string()),
            };
        }

        let mut payment = Payment::new(
            payment_id,
            params.consorcio_id,
            params.unit_id,
            params.period_code,
            params.payment_date,
            params.amount,
            params.method,
            params.has_voucher,
            params.voucher_ref,
            notes,
            params.created_by,
            today,
        )
        .map_err(AppError::from)?;

        // ── Auto-generate Recibo B/C ──
        let recibo = self.create_recibo(&payment, params.consorcio_iva).await?;
        payment.attach_recibo(recibo.id);

        // ── Persist ──
        self.payment_repo
            .create(&payment)
            .await
            .map_err(AppError::from)
    }

    /// Reverses an existing payment by creating a compensating REVERSED entry.
    ///
    /// # Workflow
    /// 1. Loads the original payment by id.
    /// 2. Validates it is not already reversed (via `Payment::reverse`).
    /// 3. Creates a new REVERSED payment with the original amount.
    /// 4. The reversal does **not** carry the original's recibo or voucher.
    #[tracing::instrument(skip(self), fields(
        original_payment_id = %payment_id,
    ))]
    pub async fn reverse_payment(
        &self,
        payment_id: EntityId,
        reason: String,
        created_by: EntityId,
        today: NaiveDate,
    ) -> Result<Payment, AppError> {
        let original = self.payment_repo.get(payment_id).await.map_err(AppError::from)?;

        // ── Validate period is not ARCHIVED ──
        let period = self
            .period_repo
            .find_by_code(original.consorcio_id, original.period_code.as_str())
            .await
            .map_err(|e| AppError::Internal(format!("Period lookup failed: {e}")))?
            .ok_or(AppError::Validation("Period not found".into()))?;

        if period.status == PeriodStatus::Archived {
            return Err(AppError::from(PaymentError::PeriodArchived {
                period_code: original.period_code.as_str().to_string(),
            }));
        }

        if period.status == PeriodStatus::Closed {
            return Err(AppError::from(PaymentError::PeriodClosed {
                period_code: original.period_code.as_str().to_string(),
            }));
        }

        let reversal_id = Uuid::now_v7();

        let reversal = original
            .reverse(reversal_id, reason, created_by, today)
            .map_err(AppError::from)?;

        self.payment_repo
            .create(&reversal)
            .await
            .map_err(AppError::from)?;

        // ── Cancel linked Recibo ──
        if let Some(recibo_id) = original.recibo_id {
            if let Some(recibo) = self
                .recibo_repo
                .find_by_id(recibo_id)
                .await
                .map_err(|e| AppError::Internal(format!("Recibo lookup failed: {e}")))?
            {
                let anulado = recibo
                    .anular()
                    .map_err(|e| AppError::BusinessRule(e.to_string()))?;
                self.recibo_repo
                    .update(&anulado)
                    .await
                    .map_err(|e| AppError::Internal(format!("Recibo update failed: {e}")))?;
            }
        }

        Ok(reversal)
    }

    /// Returns the payment history for a unit, ordered by payment date descending.
    #[tracing::instrument(skip(self), fields(
        consorcio_id = %consorcio_id,
        unit_id = %unit_id,
    ))]
    pub async fn get_payment_history(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
    ) -> Result<Vec<PaymentHistoryEntry>, AppError> {
        self.payment_repo
            .get_payment_history(consorcio_id, unit_id)
            .await
            .map_err(AppError::from)
    }

    /// Computes the balance summary for a unit across all periods.
    ///
    /// Returns `UnitBalance` containing total debt, total paid, outstanding,
    /// and overpayment amounts.
    #[tracing::instrument(skip(self), fields(
        consorcio_id = %consorcio_id,
        unit_id = %unit_id,
    ))]
    pub async fn get_unit_balance(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
    ) -> Result<UnitBalance, AppError> {
        self.payment_repo
            .get_unit_balance(consorcio_id, unit_id)
            .await
            .map_err(AppError::from)
    }

    /// Retrieves a payment by id.
    #[tracing::instrument(skip(self), fields(payment_id = %id))]
    pub async fn get_payment(&self, id: EntityId) -> Result<Payment, AppError> {
        self.payment_repo
            .get(id)
            .await
            .map_err(AppError::from)
    }

    /// Lists payments for a consorcio with optional filters.
    #[tracing::instrument(skip(self), fields(consorcio_id = %consorcio_id))]
    pub async fn list_payments(
        &self,
        consorcio_id: EntityId,
        filters: PaymentFilters,
    ) -> Result<Vec<Payment>, AppError> {
        self.payment_repo
            .list(consorcio_id, filters)
            .await
            .map_err(AppError::from)
    }

    // ------------------------------------------------------------------
    // Private helpers
    // ------------------------------------------------------------------

    /// Creates and persists a Recibo B/C for the given payment.
    async fn create_recibo(&self, payment: &Payment, consorcio_iva: IvaCondition) -> Result<Recibo, AppError> {
        let recibo_type = match consorcio_iva {
            IvaCondition::ResponsableInscripto => ReceiptType::ReciboB,
            _ => ReceiptType::ReciboC,
        };

        let numero = self
            .recibo_repo
            .next_numero_comprobante(recibo_type, PuntoVenta::new(self.punto_venta).unwrap())
            .await
            .map_err(|e| AppError::Internal(format!("Failed to get next recibo number: {e}")))?;

        // Placeholder liquidacion_ref: in a full implementation this would be
        // resolved from the period's liquidacion for the unit.
        let liquidacion_placeholder = Uuid::now_v7();

        let recibo = Recibo::new(
            payment.consorcio_id,
            recibo_type,
            PuntoVenta::new(self.punto_venta).unwrap(),
            numero,
            chrono::Utc::now().date_naive(),
            payment.payment_date,
            payment.amount.clone(),
            payment.method.to_string(),
            None, // factura_asociada_id
            Some(liquidacion_placeholder),
        )
        .map_err(|e| AppError::BusinessRule(e.to_string()))?;

        self.recibo_repo
            .insert(&recibo)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to insert recibo: {e}")))
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::invoices::domain::InvoiceError;
    use crate::payments::domain::{PaymentFilters, PaymentStatus};
    use crate::consorcio::domain::{ConsorcioError, Period, PeriodStatus, UnidadFuncional, UfCode};
    use crate::shared::types::{Percentage, TaxId};
    use async_trait::async_trait;
    use chrono::Utc;

    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;
    use std::sync::Mutex;

    // ── Helpers ──────────────────────────────────────────────────────────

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

    // ── Mock repositories ────────────────────────────────────────────────

    struct MockPaymentRepo {
        payments: Mutex<Vec<Payment>>,
    }

    impl MockPaymentRepo {
        fn new() -> Self {
            Self {
                payments: Mutex::new(Vec::new()),
            }
        }
    }

    #[async_trait]
    impl PaymentRepository for MockPaymentRepo {
        async fn create(&self, payment: &Payment) -> Result<Payment, PaymentError> {
            self.payments.lock().unwrap().push(payment.clone());
            Ok(payment.clone())
        }

        async fn get(&self, id: EntityId) -> Result<Payment, PaymentError> {
            self.payments
                .lock()
                .unwrap()
                .iter()
                .find(|p| p.id == id)
                .cloned()
                .ok_or(PaymentError::PaymentNotFound(id))
        }

        async fn list(
            &self,
            _consorcio_id: EntityId,
            _filters: PaymentFilters,
        ) -> Result<Vec<Payment>, PaymentError> {
            Ok(self.payments.lock().unwrap().clone())
        }

        async fn get_unit_balance(
            &self,
            _consorcio_id: EntityId,
            _unit_id: EntityId,
        ) -> Result<UnitBalance, PaymentError> {
            Ok(UnitBalance {
                total_debt: make_money(dec!(15000.00)),
                total_paid: make_money(dec!(5000.00)),
                outstanding: make_money(dec!(10000.00)),
                overpayment: make_money(dec!(0.00)),
            })
        }

        async fn get_payment_history(
            &self,
            _consorcio_id: EntityId,
            _unit_id: EntityId,
        ) -> Result<Vec<PaymentHistoryEntry>, PaymentError> {
            let payments = self.payments.lock().unwrap();
            Ok(payments
                .iter()
                .map(|p| PaymentHistoryEntry {
                    payment_id: p.id,
                    period_code: p.period_code.as_str().to_string(),
                    amount: p.amount.clone(),
                    method: p.method,
                    payment_date: p.payment_date,
                    status: p.status,
                    reversed_from: p.reversed_from,
                    reversal_reason: match p.status {
                        PaymentStatus::Reversed => p.notes.clone(),
                        _ => None,
                    },
                    no_voucher_warning: p.no_voucher_warning(),
                })
                .collect())
        }
    }

    struct MockReciboRepo {
        next_numero: Mutex<u32>,
    }

    impl MockReciboRepo {
        fn new() -> Self {
            Self {
                next_numero: Mutex::new(1),
            }
        }
    }

    #[async_trait]
    impl ReciboRepository for MockReciboRepo {
        async fn find_by_id(&self, _id: Uuid) -> Result<Option<Recibo>, InvoiceError> {
            Ok(None)
        }

        async fn insert(&self, recibo: &Recibo) -> Result<Recibo, InvoiceError> {
            Ok(recibo.clone())
        }

        async fn update(&self, recibo: &Recibo) -> Result<Recibo, InvoiceError> {
            Ok(recibo.clone())
        }

        async fn next_numero_comprobante(
            &self,
            _tipo: ReceiptType,
            _punto_venta: PuntoVenta,
        ) -> Result<u32, InvoiceError> {
            let mut n = self.next_numero.lock().unwrap();
            let current = *n;
            *n += 1;
            Ok(current)
        }
    }

    struct MockPeriodRepo {
        status: Mutex<PeriodStatus>,
    }

    impl MockPeriodRepo {
        fn new() -> Self {
            Self {
                status: Mutex::new(PeriodStatus::Open),
            }
        }

        fn with_status(status: PeriodStatus) -> Self {
            Self {
                status: Mutex::new(status),
            }
        }
    }

    #[async_trait]
    impl PeriodRepository for MockPeriodRepo {
        async fn save(&self, _p: &Period) -> Result<(), AppError> { Ok(()) }
        async fn find_by_id(&self, _id: EntityId) -> Result<Option<Period>, AppError> { Ok(None) }
        async fn find_by_code(
            &self,
            _consorcio_id: EntityId,
            code: &str,
        ) -> Result<Option<Period>, AppError> {
            let period = Period::new(
                Uuid::now_v7(),
                Uuid::now_v7(),
                YYYYMM::new(code.to_string()).unwrap(),
                NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
                NaiveDate::from_ymd_opt(2026, 1, 31).unwrap(),
                NaiveDate::from_ymd_opt(2026, 2, 28).unwrap(),
                Utc::now(),
            )
            .unwrap();
            let mut p = period;
            p.status = *self.status.lock().unwrap();
            Ok(Some(p))
        }
        async fn find_open_period(&self, _consorcio_id: EntityId) -> Result<Option<Period>, AppError> { Ok(None) }
        async fn find_by_consorcio(&self, _consorcio_id: EntityId) -> Result<Vec<Period>, AppError> { Ok(vec![]) }
        async fn find_by_status(&self, _consorcio_id: EntityId, _status: PeriodStatus) -> Result<Vec<Period>, AppError> { Ok(vec![]) }
        async fn delete(&self, _id: EntityId) -> Result<(), AppError> { Ok(()) }
    }

    struct MockUfRepo;

    #[async_trait]
    impl UnidadFuncionalRepository for MockUfRepo {
        async fn save(&self, _uf: &UnidadFuncional) -> Result<(), AppError> { Ok(()) }
        async fn save_bulk(&self, _ufs: &[UnidadFuncional]) -> Result<(), AppError> { Ok(()) }
        async fn find_by_id(&self, id: EntityId) -> Result<Option<UnidadFuncional>, AppError> {
            let uf = UnidadFuncional::new(
                id,
                test_consorcio_id(),
                UfCode::new("UF-001".to_string()).unwrap(),
                Percentage::new(dec!(100.00)).unwrap(),
                None, None, None, None, vec![],
            )
            .unwrap();
            Ok(Some(uf))
        }
        async fn find_by_consorcio(&self, _consorcio_id: EntityId) -> Result<Vec<UnidadFuncional>, AppError> { Ok(vec![]) }
        async fn find_by_code(&self, _consorcio_id: EntityId, _code: &str) -> Result<Option<UnidadFuncional>, AppError> { Ok(None) }
        async fn delete(&self, _id: EntityId) -> Result<(), AppError> { Ok(()) }
        async fn has_liquidaciones(&self, _id: EntityId) -> Result<bool, AppError> { Ok(false) }
        async fn sum_percentages(&self, _consorcio_id: EntityId) -> Result<Decimal, AppError> { Ok(Decimal::ZERO) }
        async fn count_active(&self, _consorcio_id: EntityId) -> Result<usize, AppError> { Ok(0) }
    }

    fn test_consorcio_id() -> EntityId {
        Uuid::parse_str("11111111-1111-1111-1111-111111111111").unwrap()
    }

    fn test_unit_id() -> EntityId {
        Uuid::parse_str("22222222-2222-2222-2222-222222222222").unwrap()
    }

    // ── Tests ────────────────────────────────────────────────────────────

    fn make_service() -> PaymentService {
        PaymentService::new(
            Arc::new(MockPaymentRepo::new()),
            Arc::new(MockReciboRepo::new()),
            1,
            Arc::new(MockPeriodRepo::new()),
            Arc::new(MockUfRepo),
        )
    }

    fn valid_params() -> CreatePaymentParams {
        CreatePaymentParams {
            consorcio_id: test_consorcio_id(),
            unit_id: test_unit_id(),
            period_code: make_yyyy_mm("202601"),
            consorcio_iva: IvaCondition::ResponsableInscripto,
            payment_date: today(),
            amount: make_money(dec!(10000.00)),
            method: PaymentMethod::Transfer,
            has_voucher: true,
            voucher_ref: Some("COMP-001".into()),
            notes: Some("Pago expensas enero".into()),
            created_by: make_id(),
        }
    }

    #[tokio::test]
    async fn create_payment_succeeds() {
        let svc = make_service();
        let params = valid_params();
        let result = svc.create_payment(params, today()).await;
        assert!(result.is_ok());
        let payment = result.unwrap();
        assert_eq!(payment.status, PaymentStatus::Active);
        assert!(payment.recibo_id.is_some());
        assert!(!payment.no_voucher_warning());
    }

    #[tokio::test]
    async fn create_payment_cash_with_voucher_no_warning() {
        let svc = make_service();
        let params = CreatePaymentParams {
            method: PaymentMethod::Cash,
            has_voucher: true,
            voucher_ref: Some("REC-055".into()),
            ..valid_params()
        };
        let result = svc.create_payment(params, today()).await;
        assert!(result.is_ok());
        let payment = result.unwrap();
        assert!(!payment.no_voucher_warning());
        assert!(payment.voucher_ref.is_some());
    }

    #[tokio::test]
    async fn create_payment_cash_without_voucher_adds_warning_note() {
        let svc = make_service();
        let params = CreatePaymentParams {
            method: PaymentMethod::Cash,
            has_voucher: false,
            voucher_ref: None,
            notes: None,
            ..valid_params()
        };
        let result = svc.create_payment(params, today()).await;
        assert!(result.is_ok());
        let payment = result.unwrap();
        assert!(payment.no_voucher_warning());
        assert!(payment
            .notes
            .as_deref()
            .unwrap_or("")
            .contains("[NO_VOUCHER]"));
    }

    #[tokio::test]
    async fn create_payment_rejects_zero_amount() {
        let svc = make_service();
        let params = CreatePaymentParams {
            amount: make_money(Decimal::ZERO),
            ..valid_params()
        };
        let result = svc.create_payment(params, today()).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn reverse_payment_succeeds() {
        let svc = make_service();
        let params = valid_params();
        let payment = svc.create_payment(params, today()).await.unwrap();

        let reversal = svc
            .reverse_payment(payment.id, "Pago erróneo".into(), make_id(), today())
            .await
            .unwrap();

        assert_eq!(reversal.status, PaymentStatus::Reversed);
        assert_eq!(reversal.reversed_from, Some(payment.id));
        assert_eq!(reversal.amount.amount, payment.amount.amount);
        assert!(reversal.recibo_id.is_none());
        assert!(!reversal.has_voucher);
        assert!(reversal.voucher_ref.is_none());
    }

    #[tokio::test]
    async fn reverse_payment_not_found() {
        let svc = make_service();
        let result = svc
            .reverse_payment(make_id(), "Test".into(), make_id(), today())
            .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn reverse_payment_already_reversed() {
        let svc = make_service();
        let params = valid_params();
        let payment = svc.create_payment(params, today()).await.unwrap();

        let reversal = svc
            .reverse_payment(payment.id, "First".into(), make_id(), today())
            .await
            .unwrap();

        // Attempting to reverse the reversal itself should fail
        let result = svc
            .reverse_payment(reversal.id, "Second".into(), make_id(), today())
            .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn reverse_original_after_reversal_still_possible() {
        // The original stays ACTIVE, so reversing it again should work
        let svc = make_service();
        let params = valid_params();
        let payment = svc.create_payment(params, today()).await.unwrap();

        // First reversal
        let _rev1 = svc
            .reverse_payment(payment.id, "First".into(), make_id(), today())
            .await
            .unwrap();

        // Second reversal of the same original (original is still ACTIVE)
        let rev2 = svc
            .reverse_payment(payment.id, "Second".into(), make_id(), today())
            .await;
        assert!(rev2.is_ok());
    }

    #[tokio::test]
    async fn get_payment_history_returns_entries() {
        let svc = make_service();
        let consorcio_id = test_consorcio_id();
        let unit_id = test_unit_id();

        let params = CreatePaymentParams {
            consorcio_id,
            unit_id,
            ..valid_params()
        };
        svc.create_payment(params, today()).await.unwrap();

        let history = svc.get_payment_history(consorcio_id, unit_id).await.unwrap();
        assert!(!history.is_empty());
        assert_eq!(history[0].amount.amount, dec!(10000.00));
        assert_eq!(history[0].method, PaymentMethod::Transfer);
    }

    #[tokio::test]
    async fn get_unit_balance_returns_summary() {
        let svc = make_service();
        let balance = svc
            .get_unit_balance(make_id(), make_id())
            .await
            .unwrap();
        assert_eq!(balance.total_debt.amount, dec!(15000.00));
        assert_eq!(balance.total_paid.amount, dec!(5000.00));
        assert_eq!(balance.outstanding.amount, dec!(10000.00));
    }

    #[tokio::test]
    async fn payment_method_transfer_accepted() {
        let svc = make_service();
        let params = CreatePaymentParams {
            method: PaymentMethod::Transfer,
            ..valid_params()
        };
        let result = svc.create_payment(params, today()).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn payment_method_deposit_accepted() {
        let svc = make_service();
        let params = CreatePaymentParams {
            method: PaymentMethod::Deposit,
            ..valid_params()
        };
        let result = svc.create_payment(params, today()).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn payment_method_mercado_pago_accepted() {
        let svc = make_service();
        let params = CreatePaymentParams {
            method: PaymentMethod::MercadoPago,
            ..valid_params()
        };
        let result = svc.create_payment(params, today()).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn payment_method_other_accepted() {
        let svc = make_service();
        let params = CreatePaymentParams {
            method: PaymentMethod::Other,
            ..valid_params()
        };
        let result = svc.create_payment(params, today()).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn create_payment_appends_no_voucher_to_existing_notes() {
        let svc = make_service();
        let params = CreatePaymentParams {
            method: PaymentMethod::Cash,
            has_voucher: false,
            voucher_ref: None,
            notes: Some("Pago adelantado".into()),
            ..valid_params()
        };
        let result = svc.create_payment(params, today()).await;
        assert!(result.is_ok());
        let payment = result.unwrap();
        assert!(payment.no_voucher_warning());
        let n = payment.notes.unwrap();
        assert!(n.contains("Pago adelantado"));
        assert!(n.contains("[NO_VOUCHER]"));
    }

    #[tokio::test]
    async fn reversal_notes_contain_reason_and_original_id() {
        let svc = make_service();
        let params = valid_params();
        let payment = svc.create_payment(params, today()).await.unwrap();

        let reversal = svc
            .reverse_payment(payment.id, "Error administrativo".into(), make_id(), today())
            .await
            .unwrap();

        let notes = reversal.notes.unwrap();
        assert!(notes.contains("Error administrativo"));
        assert!(notes.contains(&payment.id.to_string()));
    }

    // ── Error conversion tests ───────────────────────────────────────────

    #[test]
    fn payment_error_not_found_converts_to_app_error_not_found() {
        let err: AppError = PaymentError::PaymentNotFound(make_id()).into();
        assert!(matches!(err, AppError::NotFound(_)));
    }

    #[test]
    fn payment_error_invalid_amount_converts_to_validation() {
        let err: AppError = PaymentError::InvalidAmount("test".into()).into();
        assert!(matches!(err, AppError::Validation(_)));
    }

    #[test]
    fn payment_error_future_date_converts_to_validation() {
        let err: AppError = PaymentError::FutureDate {
            payment_date: today(),
            today: today(),
        }
        .into();
        assert!(matches!(err, AppError::Validation(_)));
    }

    #[test]
    fn payment_error_payment_already_reversed_converts_to_conflict() {
        let err: AppError = PaymentError::PaymentAlreadyReversed(make_id()).into();
        assert!(matches!(err, AppError::Conflict(_)));
    }

    #[test]
    fn payment_error_period_archived_converts_to_conflict() {
        let err: AppError = PaymentError::PeriodArchived {
            period_code: "202512".into(),
        }
        .into();
        assert!(matches!(err, AppError::Conflict(_)));
    }

    #[test]
    fn payment_error_invalid_payment_method_converts_to_validation() {
        let err: AppError = PaymentError::InvalidPaymentMethod("BOGUS".into()).into();
        assert!(matches!(err, AppError::Validation(_)));
    }
}
