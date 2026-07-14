use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{PgPool, QueryBuilder, Row};
use uuid::Uuid;

use crate::payments::domain::{
    Payment, PaymentError, PaymentFilters, PaymentHistoryEntry, PaymentMethod,
    PaymentRepository, PaymentStatus, UnitBalance,
};
use crate::shared::types::{EntityId, Money, YYYYMM};

// ─── DB Row Types ───────────────────────────────────────────────────────────

#[derive(Debug, sqlx::FromRow)]
struct PaymentRow {
    id: Uuid,
    version: i32,
    consorcio_id: Uuid,
    unit_id: Uuid,
    period_code: String,
    payment_date: NaiveDate,
    amount_cents: i64,
    method: String,
    has_voucher: bool,
    voucher_ref: Option<String>,
    recibo_id: Option<Uuid>,
    notes: Option<String>,
    status: String,
    reversed_from: Option<Uuid>,
    hash: String,
    created_at: DateTime<Utc>,
    created_by: Uuid,
    tombstone: bool,
}

// ─── Money ↔ cents ─────────────────────────────────────────────────────────

fn cents_to_money(cents: i64) -> Money {
    Money::ars(Decimal::from(cents) / Decimal::from(100))
}

fn money_to_cents(money: &Money) -> i64 {
    let cents = (money.amount * Decimal::from(100)).round_dp(0);
    i64::try_from(cents).expect("Money amount should be convertible to i64 cents")
}

// ─── Enum Conversions ──────────────────────────────────────────────────────

fn payment_method_from_db(s: &str) -> PaymentMethod {
    match s {
        "CASH" => PaymentMethod::Cash,
        "TRANSFER" => PaymentMethod::Transfer,
        "DEPOSIT" => PaymentMethod::Deposit,
        "MERCADOPAGO" => PaymentMethod::MercadoPago,
        "OTHER" => PaymentMethod::Other,
        other => panic!("invalid payment_method from DB: {other}"),
    }
}

fn payment_method_to_db(m: PaymentMethod) -> &'static str {
    match m {
        PaymentMethod::Cash => "CASH",
        PaymentMethod::Transfer => "TRANSFER",
        PaymentMethod::Deposit => "DEPOSIT",
        PaymentMethod::MercadoPago => "MERCADOPAGO",
        PaymentMethod::Other => "OTHER",
    }
}

fn payment_status_from_db(s: &str) -> PaymentStatus {
    match s {
        "ACTIVE" => PaymentStatus::Active,
        "REVERSED" => PaymentStatus::Reversed,
        other => panic!("invalid payment_status from DB: {other}"),
    }
}

fn payment_status_to_db(status: PaymentStatus) -> &'static str {
    match status {
        PaymentStatus::Active => "ACTIVE",
        PaymentStatus::Reversed => "REVERSED",
    }
}

// ─── Row → Domain Conversions ──────────────────────────────────────────────

fn row_to_payment(row: &PaymentRow) -> Payment {
    Payment {
        id: row.id,
        consorcio_id: row.consorcio_id,
        unit_id: row.unit_id,
        period_code: YYYYMM::new(row.period_code.clone())
            .expect("invalid period_code from DB"),
        payment_date: row.payment_date,
        amount: cents_to_money(row.amount_cents),
        method: payment_method_from_db(&row.method),
        has_voucher: row.has_voucher,
        voucher_ref: row.voucher_ref.clone(),
        recibo_id: row.recibo_id,
        notes: row.notes.clone(),
        status: payment_status_from_db(&row.status),
        reversed_from: row.reversed_from,
        hash: row.hash.clone(),
        version: row.version as u32,
        created_at: row.created_at,
        created_by: row.created_by,
        tombstone: row.tombstone,
    }
}

fn row_to_history_entry(row: &PaymentRow) -> PaymentHistoryEntry {
    let method = payment_method_from_db(&row.method);
    let status = payment_status_from_db(&row.status);
    PaymentHistoryEntry {
        payment_id: row.id,
        period_code: row.period_code.clone(),
        amount: cents_to_money(row.amount_cents),
        method,
        payment_date: row.payment_date,
        status,
        reversed_from: row.reversed_from,
        reversal_reason: match status {
            PaymentStatus::Reversed => row.notes.clone(),
            PaymentStatus::Active => None,
        },
        no_voucher_warning: method == PaymentMethod::Cash && !row.has_voucher,
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PgPaymentRepository
// ═══════════════════════════════════════════════════════════════════════════════

pub struct PgPaymentRepository {
    pool: PgPool,
}

impl PgPaymentRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl PaymentRepository for PgPaymentRepository {
    async fn create(&self, payment: &Payment) -> Result<Payment, PaymentError> {
        sqlx::query(
            r#"INSERT INTO payments (
                   id, version, consorcio_id, unit_id, period_code, payment_date,
                   amount_cents, method, has_voucher, voucher_ref, recibo_id, notes,
                   status, reversed_from, hash, created_at, created_by, tombstone
               ) VALUES (
                   $1, $2, $3, $4, $5, $6,
                   $7, $8::payment_method, $9, $10, $11, $12,
                   $13::payment_status, $14, $15, $16, $17, $18
               )
               ON CONFLICT (id, version) DO NOTHING"#,
        )
        .bind(payment.id)
        .bind(payment.version as i32)
        .bind(payment.consorcio_id)
        .bind(payment.unit_id)
        .bind(payment.period_code.as_str())
        .bind(payment.payment_date)
        .bind(money_to_cents(&payment.amount))
        .bind(payment_method_to_db(payment.method))
        .bind(payment.has_voucher)
        .bind(&payment.voucher_ref)
        .bind(payment.recibo_id)
        .bind(&payment.notes)
        .bind(payment_status_to_db(payment.status))
        .bind(payment.reversed_from)
        .bind(&payment.hash)
        .bind(payment.created_at)
        .bind(payment.created_by)
        .bind(payment.tombstone)
        .execute(&self.pool)
        .await
        .map_err(|e| PaymentError::Database(e.to_string()))?;

        Ok(payment.clone())
    }

    async fn get(&self, id: EntityId) -> Result<Payment, PaymentError> {
        let row = sqlx::query_as::<_, PaymentRow>(
            r#"SELECT id, version, consorcio_id, unit_id, period_code, payment_date,
                      amount_cents, method, has_voucher, voucher_ref, recibo_id, notes,
                      status, reversed_from, hash, created_at, created_by, tombstone
               FROM payments
               WHERE id = $1
               ORDER BY version DESC
               LIMIT 1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| PaymentError::Database(e.to_string()))?;

        row.as_ref()
            .map(row_to_payment)
            .ok_or(PaymentError::PaymentNotFound(id))
    }

    async fn list(
        &self,
        consorcio_id: EntityId,
        filters: PaymentFilters,
    ) -> Result<Vec<Payment>, PaymentError> {
        let mut builder = QueryBuilder::new(
            "SELECT DISTINCT ON (id) id, version, consorcio_id, unit_id, period_code, \
             payment_date, amount_cents, method, has_voucher, voucher_ref, recibo_id, \
             notes, status, reversed_from, hash, created_at, created_by, tombstone \
             FROM payments WHERE consorcio_id = ",
        );
        builder.push_bind(consorcio_id);

        if !filters.include_tombstones {
            builder.push(" AND tombstone = FALSE");
        }

        if let Some(ref uf_code) = filters.unit_id {
            builder.push(
                " AND unit_id IN (SELECT id FROM unidades_funcionales WHERE consorcio_id = ",
            );
            builder.push_bind(consorcio_id);
            builder.push(" AND code = ");
            builder.push_bind(uf_code);
            builder.push(")");
        }

        if let Some(ref pc) = filters.period_code {
            builder.push(" AND period_code = ");
            builder.push_bind(pc);
        }

        if let Some(method) = filters.method {
            builder.push(" AND method = ");
            builder.push_bind(payment_method_to_db(method));
            builder.push("::payment_method");
        }

        if let Some(status) = filters.status {
            builder.push(" AND status = ");
            builder.push_bind(payment_status_to_db(status));
            builder.push("::payment_status");
        }

        builder.push(" ORDER BY id, version DESC");

        if let Some(limit) = filters.limit {
            builder.push(" LIMIT ");
            builder.push_bind(limit as i64);
        }

        if let Some(offset) = filters.offset {
            builder.push(" OFFSET ");
            builder.push_bind(offset as i64);
        }

        let rows = builder
            .build_query_as::<PaymentRow>()
            .fetch_all(&self.pool)
            .await
            .map_err(|e| PaymentError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_payment).collect())
    }

    async fn get_unit_balance(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
    ) -> Result<UnitBalance, PaymentError> {
        let debt_row = sqlx::query(
            r#"SELECT COALESCE(SUM(total_debt_cents), 0)::bigint
               FROM (
                   SELECT DISTINCT ON (id) id, total_debt_cents, tombstone
                   FROM liquidaciones
                   WHERE consorcio_id = $1 AND unit_id = $2
                   ORDER BY id, version DESC
               ) latest
               WHERE tombstone = FALSE"#,
        )
        .bind(consorcio_id)
        .bind(unit_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| PaymentError::Database(e.to_string()))?;

        let total_debt_cents: i64 = debt_row.get(0);

        let paid_row = sqlx::query(
            r#"SELECT
                   COALESCE(SUM(amount_cents) FILTER (WHERE status = 'ACTIVE'), 0)::bigint,
                   COALESCE(SUM(amount_cents) FILTER (WHERE status = 'REVERSED'), 0)::bigint
               FROM (
                   SELECT DISTINCT ON (id) id, status, amount_cents, tombstone
                   FROM payments
                   WHERE consorcio_id = $1 AND unit_id = $2
                   ORDER BY id, version DESC
               ) latest
               WHERE tombstone = FALSE"#,
        )
        .bind(consorcio_id)
        .bind(unit_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| PaymentError::Database(e.to_string()))?;

        let active_cents: i64 = paid_row.get(0);
        let reversed_cents: i64 = paid_row.get(1);

        let total_paid_cents = active_cents - reversed_cents;
        let outstanding_cents = total_debt_cents - total_paid_cents;
        let overpayment_cents = if outstanding_cents < 0 {
            -outstanding_cents
        } else {
            0
        };

        Ok(UnitBalance {
            total_debt: cents_to_money(total_debt_cents),
            total_paid: cents_to_money(total_paid_cents),
            outstanding: cents_to_money(outstanding_cents),
            overpayment: cents_to_money(overpayment_cents),
        })
    }

    async fn get_payment_history(
        &self,
        consorcio_id: EntityId,
        unit_id: EntityId,
    ) -> Result<Vec<PaymentHistoryEntry>, PaymentError> {
        let rows = sqlx::query_as::<_, PaymentRow>(
            r#"SELECT id, version, consorcio_id, unit_id, period_code, payment_date,
                      amount_cents, method, has_voucher, voucher_ref, recibo_id, notes,
                      status, reversed_from, hash, created_at, created_by, tombstone
               FROM (
                   SELECT DISTINCT ON (id)
                          id, version, consorcio_id, unit_id, period_code, payment_date,
                          amount_cents, method, has_voucher, voucher_ref, recibo_id, notes,
                          status, reversed_from, hash, created_at, created_by, tombstone
                   FROM payments
                   WHERE consorcio_id = $1 AND unit_id = $2 AND tombstone = FALSE
                   ORDER BY id, version DESC
               ) latest
               ORDER BY payment_date DESC"#,
        )
        .bind(consorcio_id)
        .bind(unit_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| PaymentError::Database(e.to_string()))?;

        Ok(rows.iter().map(row_to_history_entry).collect())
    }
}

// ─── Unit Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    // ─── Money / cents roundtrip ──────────────────────────────────

    #[test]
    fn cents_to_money_positive() {
        let money = cents_to_money(15300_i64);
        assert_eq!(money.amount, dec!(153.00));
        assert_eq!(money.currency, "ARS");
    }

    #[test]
    fn cents_to_money_zero() {
        let money = cents_to_money(0);
        assert_eq!(money.amount, Decimal::ZERO);
    }

    #[test]
    fn cents_to_money_negative() {
        let money = cents_to_money(-500000);
        assert_eq!(money.amount, dec!(-5000.00));
        assert!(money.is_negative());
    }

    #[test]
    fn money_to_cents_whole() {
        let money = Money::ars(dec!(15000));
        assert_eq!(money_to_cents(&money), 1_500_000);
    }

    #[test]
    fn money_to_cents_fractional() {
        let money = Money::ars(dec!(15300.50));
        assert_eq!(money_to_cents(&money), 1_530_050);
    }

    #[test]
    fn money_cents_roundtrip() {
        let original = Money::ars(dec!(9999.99));
        let cents = money_to_cents(&original);
        let roundtripped = cents_to_money(cents);
        assert_eq!(original.amount, roundtripped.amount);
    }

    // ─── Enum roundtrip tests ─────────────────────────────────────

    #[test]
    fn payment_method_roundtrip() {
        let all = [
            PaymentMethod::Cash,
            PaymentMethod::Transfer,
            PaymentMethod::Deposit,
            PaymentMethod::MercadoPago,
            PaymentMethod::Other,
        ];
        for m in all {
            let db_val = payment_method_to_db(m);
            let parsed = payment_method_from_db(db_val);
            assert_eq!(parsed, m, "roundtrip failed for {:?}", m);
        }
    }

    #[test]
    fn payment_method_from_db_all_variants() {
        assert_eq!(payment_method_from_db("CASH"), PaymentMethod::Cash);
        assert_eq!(payment_method_from_db("TRANSFER"), PaymentMethod::Transfer);
        assert_eq!(payment_method_from_db("DEPOSIT"), PaymentMethod::Deposit);
        assert_eq!(
            payment_method_from_db("MERCADOPAGO"),
            PaymentMethod::MercadoPago
        );
        assert_eq!(payment_method_from_db("OTHER"), PaymentMethod::Other);
    }

    #[test]
    #[should_panic(expected = "invalid payment_method from DB")]
    fn payment_method_from_db_invalid_panics() {
        payment_method_from_db("CHEQUE");
    }

    #[test]
    fn payment_status_roundtrip() {
        assert_eq!(
            payment_status_from_db(payment_status_to_db(PaymentStatus::Active)),
            PaymentStatus::Active
        );
        assert_eq!(
            payment_status_from_db(payment_status_to_db(PaymentStatus::Reversed)),
            PaymentStatus::Reversed
        );
    }

    #[test]
    #[should_panic(expected = "invalid payment_status from DB")]
    fn payment_status_from_db_invalid_panics() {
        payment_status_from_db("PENDING");
    }

    // ─── Row → Domain conversions ─────────────────────────────────

    fn make_row(method: &str, status: &str, has_voucher: bool) -> PaymentRow {
        PaymentRow {
            id: Uuid::now_v7(),
            version: 1,
            consorcio_id: Uuid::now_v7(),
            unit_id: Uuid::now_v7(),
            period_code: "202601".to_string(),
            payment_date: NaiveDate::from_ymd_opt(2026, 6, 15).unwrap(),
            amount_cents: 1_000_000,
            method: method.to_string(),
            has_voucher,
            voucher_ref: None,
            recibo_id: None,
            notes: Some("Reversal of x: reason".to_string()),
            status: status.to_string(),
            reversed_from: None,
            hash: "a".repeat(64),
            created_at: Utc::now(),
            created_by: Uuid::now_v7(),
            tombstone: false,
        }
    }

    #[test]
    fn row_to_payment_maps_all_fields() {
        let row = make_row("TRANSFER", "ACTIVE", true);
        let payment = row_to_payment(&row);
        assert_eq!(payment.id, row.id);
        assert_eq!(payment.consorcio_id, row.consorcio_id);
        assert_eq!(payment.unit_id, row.unit_id);
        assert_eq!(payment.period_code.as_str(), "202601");
        assert_eq!(payment.amount.amount, dec!(10000.00));
        assert_eq!(payment.method, PaymentMethod::Transfer);
        assert_eq!(payment.status, PaymentStatus::Active);
        assert!(payment.has_voucher);
        assert_eq!(payment.version, 1);
        assert!(!payment.tombstone);
    }

    #[test]
    fn row_to_history_entry_active_has_no_reversal_reason() {
        let row = make_row("TRANSFER", "ACTIVE", true);
        let entry = row_to_history_entry(&row);
        assert_eq!(entry.status, PaymentStatus::Active);
        assert!(entry.reversal_reason.is_none());
        assert!(!entry.no_voucher_warning);
    }

    #[test]
    fn row_to_history_entry_reversed_carries_notes_as_reason() {
        let row = make_row("TRANSFER", "REVERSED", false);
        let entry = row_to_history_entry(&row);
        assert_eq!(entry.status, PaymentStatus::Reversed);
        assert_eq!(
            entry.reversal_reason.as_deref(),
            Some("Reversal of x: reason")
        );
    }

    #[test]
    fn row_to_history_entry_cash_without_voucher_sets_warning() {
        let row = make_row("CASH", "ACTIVE", false);
        let entry = row_to_history_entry(&row);
        assert!(entry.no_voucher_warning);
    }

    #[test]
    fn row_to_history_entry_cash_with_voucher_no_warning() {
        let row = make_row("CASH", "ACTIVE", true);
        let entry = row_to_history_entry(&row);
        assert!(!entry.no_voucher_warning);
    }
}
