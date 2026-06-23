use crate::invoices::domain::{Recibo, ReciboRepository, ReceiptType};
use crate::payments::domain::{
    Payment, PaymentError, PaymentHistoryEntry, PaymentMethod,
    PaymentRepository, UnitBalance,
};
use crate::shared::error::AppError;
use crate::shared::types::{EntityId, Money, YYYYMM};
use chrono::NaiveDate;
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
            PaymentError::PaymentAlreadyReversed(_) | PaymentError::PeriodArchived { .. } => {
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
pub struct PaymentService<P: PaymentRepository, R: ReciboRepository> {
    payment_repo: P,
    recibo_repo: R,
    punto_venta: u16,
}

impl<P: PaymentRepository, R: ReciboRepository> PaymentService<P, R> {
    /// Creates a new `PaymentService`.
    ///
    /// `punto_venta` is the ARCA punto de venta used when generating Recibos.
    pub fn new(payment_repo: P, recibo_repo: R, punto_venta: u16) -> Self {
        Self {
            payment_repo,
            recibo_repo,
            punto_venta,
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
        let recibo = self.create_recibo(&payment).await?;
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

        let reversal_id = Uuid::now_v7();

        let reversal = original
            .reverse(reversal_id, reason, created_by, today)
            .map_err(AppError::from)?;

        self.payment_repo
            .create(&reversal)
            .await
            .map_err(AppError::from)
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

    // ------------------------------------------------------------------
    // Private helpers
    // ------------------------------------------------------------------

    /// Creates and persists a Recibo B/C for the given payment.
    async fn create_recibo(&self, payment: &Payment) -> Result<Recibo, AppError> {
        let numero = self
            .recibo_repo
            .next_numero_comprobante(ReceiptType::ReciboB, self.punto_venta)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to get next recibo number: {e}")))?;

        // Placeholder liquidacion_ref: in a full implementation this would be
        // resolved from the period's liquidacion for the unit.
        let liquidacion_placeholder = Uuid::now_v7();

        let recibo = Recibo::new(
            payment.consorcio_id,
            ReceiptType::ReciboB,
            self.punto_venta,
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
    use async_trait::async_trait;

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
            _punto_venta: u16,
        ) -> Result<u32, InvoiceError> {
            let mut n = self.next_numero.lock().unwrap();
            let current = *n;
            *n += 1;
            Ok(current)
        }
    }

    // ── Tests ────────────────────────────────────────────────────────────

    fn make_service() -> PaymentService<MockPaymentRepo, MockReciboRepo> {
        PaymentService::new(MockPaymentRepo::new(), MockReciboRepo::new(), 1)
    }

    fn valid_params() -> CreatePaymentParams {
        CreatePaymentParams {
            consorcio_id: make_id(),
            unit_id: make_id(),
            period_code: make_yyyy_mm("202601"),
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
        let consorcio_id = make_id();
        let unit_id = make_id();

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
