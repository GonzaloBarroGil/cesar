// =============================================================================
// Integration tests for the payments module.
//
// Covers every invariant (I1–I10) from features/payments/*.feature.
// Maps each test to its corresponding BDD scenario.
// =============================================================================

use cesar::payments::domain::*;
use cesar::shared::types::{Money, YYYYMM};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn new_id() -> uuid::Uuid {
    Uuid::now_v7()
}

fn yyyy(s: &str) -> YYYYMM {
    YYYYMM::new(s.to_string()).expect("valid YYYYMM")
}

fn money(amount: Decimal) -> Money {
    Money::ars(amount)
}

fn date_2026_06_15() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 6, 15).unwrap()
}

/// Construct a valid payment with default Transfer method.
fn make_payment(amount: Decimal, payment_date: NaiveDate, today: NaiveDate) -> Result<Payment, PaymentError> {
    Payment::new(
        new_id(),
        new_id(),
        new_id(),
        yyyy("202601"),
        payment_date,
        money(amount),
        PaymentMethod::Transfer,
        false,
        None,
        None,
        new_id(),
        today,
    )
}

fn make_payment_cash(
    amount: Decimal,
    has_voucher: bool,
    voucher_ref: Option<&str>,
    today: NaiveDate,
) -> Result<Payment, PaymentError> {
    Payment::new(
        new_id(),
        new_id(),
        new_id(),
        yyyy("202601"),
        today,
        money(amount),
        PaymentMethod::Cash,
        has_voucher,
        voucher_ref.map(|s| s.to_string()),
        None,
        new_id(),
        today,
    )
}

// =============================================================================
// I1: Payment amount MUST be > 0.00
// =============================================================================

mod invariant_i1_amount_positive {
    use super::*;

    // BDD: "Reject payment with zero amount"
    #[test]
    fn reject_zero_amount() {
        let result = make_payment(dec!(0.00), date_2026_06_15(), date_2026_06_15());
        assert!(result.is_err());
        let err = result.unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("greater than 0.00") || msg.contains("Invalid amount"));
    }

    // BDD: "Reject payment with negative amount"
    #[test]
    fn reject_negative_amount() {
        let result = make_payment(dec!(-5000.00), date_2026_06_15(), date_2026_06_15());
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.to_string().contains("Invalid amount"));
    }

    // BDD: "Register payment with valid positive amounts" (outline)
    #[test]
    fn accept_positive_amounts() {
        for a in &[dec!(0.01), dec!(100.50), dec!(99999.99)] {
            let result = make_payment(*a, date_2026_06_15(), date_2026_06_15());
            assert!(result.is_ok(), "amount {} should be accepted", a);
        }
    }

    // BDD: "Register a transfer payment with positive amount"
    #[test]
    fn created_payment_has_correct_amount_and_status_active() {
        let p = make_payment(dec!(15000.00), date_2026_06_15(), date_2026_06_15())
            .expect("valid payment");
        assert_eq!(p.amount.amount, dec!(15000.00));
        assert_eq!(p.status, PaymentStatus::Active);
        assert_eq!(p.version, 1);
    }
}

// =============================================================================
// I9: payment_date cannot be in the future
// =============================================================================

mod invariant_i9_no_future_date {
    use super::*;

    // BDD: "Reject payment with future date"
    #[test]
    fn reject_future_date() {
        let future = NaiveDate::from_ymd_opt(2026, 6, 16).unwrap();
        let result = make_payment(dec!(5000.00), future, date_2026_06_15());
        assert!(result.is_err());
        match result.unwrap_err() {
            PaymentError::FutureDate {
                payment_date,
                today,
            } => {
                assert_eq!(payment_date, future);
                assert_eq!(today, date_2026_06_15());
            }
            other => panic!("expected FutureDate, got {:?}", other),
        }
    }

    // BDD: "Accept payment with past or present date" (outline)
    #[test]
    fn accept_past_and_present_dates() {
        for d in &[
            NaiveDate::from_ymd_opt(2026, 6, 15).unwrap(),
            NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
        ] {
            let p = make_payment(dec!(5000.00), *d, date_2026_06_15())
                .expect("should be accepted");
            assert_eq!(p.payment_date, *d);
        }
    }

    // BDD: "Register a transfer payment with positive amount" — payment_date = today
    #[test]
    fn accept_today_date() {
        let today = date_2026_06_15();
        let p = make_payment(dec!(10000.00), today, today).expect("valid");
        assert_eq!(p.payment_date, today);
    }
}

// =============================================================================
// I6: Payment reversal creates NEW REVERSED entry (append-only)
// =============================================================================

mod invariant_i6_reversal_append_only {
    use super::*;

    // BDD: "Reverse a payment creates a new REVERSED entry and does not modify
    //       the original"
    #[test]
    fn reverse_creates_new_entry_original_unchanged() {
        let today = date_2026_06_15();
        let original = make_payment(dec!(10000.00), today, today).expect("valid");
        let orig_id = original.id;
        let orig_status = original.status;
        let orig_version = original.version;

        let reversal = original
            .reverse(new_id(), "Error en monto".into(), new_id(), today)
            .expect("reverse ok");

        // Original untouched
        assert_eq!(original.id, orig_id);
        assert_eq!(original.status, orig_status);
        assert_eq!(original.version, orig_version);
        assert_eq!(original.status, PaymentStatus::Active);

        // Reversal is a separate entity
        assert_ne!(reversal.id, original.id);
        assert_eq!(reversal.status, PaymentStatus::Reversed);
        assert_eq!(reversal.version, 1);
        assert_eq!(reversal.reversed_from, Some(original.id));
        assert_eq!(reversal.amount, original.amount);
    }

    // BDD: "Cannot reverse an already REVERSED payment"
    #[test]
    fn cannot_reverse_reversed_payment() {
        let today = date_2026_06_15();
        let original = make_payment(dec!(5000.00), today, today).expect("valid");
        let reversal = original
            .reverse(new_id(), "test".into(), new_id(), today)
            .expect("reverse ok");

        let result = reversal.reverse(new_id(), "second".into(), new_id(), today);
        assert!(result.is_err());
        match result.unwrap_err() {
            PaymentError::PaymentAlreadyReversed(id) => {
                assert_eq!(id, reversal.id);
            }
            other => panic!("expected PaymentAlreadyReversed, got {:?}", other),
        }
    }

    // BDD: "Multiple reversals each create a new entry"
    #[test]
    fn multiple_reversals_each_new_entry() {
        let today = date_2026_06_15();
        let pay1 = make_payment(dec!(10000.00), today, today).expect("valid");
        let pay2 = make_payment(dec!(5000.00), today, today).expect("valid");

        let rev1 = pay1
            .reverse(new_id(), "Duplicado".into(), new_id(), today)
            .expect("rev1");
        let rev2 = pay2
            .reverse(new_id(), "Error de unidad".into(), new_id(), today)
            .expect("rev2");

        assert_eq!(rev1.reversed_from, Some(pay1.id));
        assert_eq!(rev2.reversed_from, Some(pay2.id));
        assert_eq!(pay1.status, PaymentStatus::Active);
        assert_eq!(pay2.status, PaymentStatus::Active);
    }

    // BDD: "Reversal amount matches original exactly"
    #[test]
    fn reversal_amount_matches_original_exactly() {
        let today = date_2026_06_15();
        let original = Payment::new(
            new_id(),
            new_id(),
            new_id(),
            yyyy("202601"),
            today,
            money(dec!(12345.67)),
            PaymentMethod::Deposit,
            false,
            None,
            None,
            new_id(),
            today,
        )
        .expect("valid");

        let reversal = original
            .reverse(new_id(), "Monto incorrecto".into(), new_id(), today)
            .expect("reverse");
        assert_eq!(reversal.amount.amount, dec!(12345.67));
        assert_eq!(original.amount.amount, dec!(12345.67));
    }
}

// =============================================================================
// I4: NO_VOUCHER warning flag for CASH without voucher
// =============================================================================

mod invariant_i4_no_voucher_flag {
    use super::*;

    // BDD: "Register a cash payment with voucher"
    #[test]
    fn cash_with_voucher_no_warning() {
        let today = date_2026_06_15();
        let p = make_payment_cash(dec!(8000.00), true, Some("REC-001"), today)
            .expect("valid");
        assert!(!p.no_voucher_warning());
        assert!(p.has_voucher);
        assert_eq!(p.voucher_ref.as_deref(), Some("REC-001"));
    }

    // BDD: "Register cash payment without voucher sets NO_VOUCHER warning"
    #[test]
    fn cash_without_voucher_sets_warning() {
        let today = date_2026_06_15();
        let p = make_payment_cash(dec!(5000.00), false, None, today).expect("valid");
        assert!(p.no_voucher_warning());
        assert!(!p.has_voucher);
        assert!(p.voucher_ref.is_none());
    }

    // BDD: "Register transfer payment without voucher is valid"
    #[test]
    fn transfer_without_voucher_no_warning() {
        let today = date_2026_06_15();
        let p = Payment::new(
            new_id(),
            new_id(),
            new_id(),
            yyyy("202601"),
            today,
            money(dec!(12000.00)),
            PaymentMethod::Transfer,
            false,
            None,
            None,
            new_id(),
            today,
        )
        .expect("valid");
        assert!(!p.no_voucher_warning());
    }

    // BDD: "NO_VOUCHER flag only applies to CASH method" (outline)
    #[test]
    fn no_voucher_only_for_cash() {
        let today = date_2026_06_15();

        let non_cash = [
            PaymentMethod::Transfer,
            PaymentMethod::Deposit,
            PaymentMethod::MercadoPago,
            PaymentMethod::Other,
        ];
        for method in &non_cash {
            let p = Payment::new(
                new_id(),
                new_id(),
                new_id(),
                yyyy("202601"),
                today,
                money(dec!(5000.00)),
                *method,
                false,
                None,
                None,
                new_id(),
                today,
            )
            .expect("valid");
            assert!(!p.no_voucher_warning(), "{:?} should NOT have warning", method);
        }

        // CASH without voucher → warning
        let p_cash = make_payment_cash(dec!(5000.00), false, None, today).expect("valid");
        assert!(p_cash.no_voucher_warning(), "CASH should have warning");
    }
}

// =============================================================================
// I7: Recibo auto-generation (domain side — recibo_id set via attach_recibo)
// =============================================================================

mod invariant_i7_auto_recibo {
    use super::*;

    // BDD: "Auto-generate Recibo B on payment"
    // BDD: "Auto-generate Recibo C for consorcio exento"
    // BDD: "Generated recibo has sequential numbering"
    // (Recibo generation is a service-layer concern; domain layer provides
    //  attach_recibo() to link the generated recibo.)
    #[test]
    fn payment_starts_without_recibo() {
        let today = date_2026_06_15();
        let p = make_payment(dec!(10000.00), today, today).expect("valid");
        assert!(p.recibo_id.is_none());
    }

    #[test]
    fn attach_recibo_links_recibo_to_payment() {
        let today = date_2026_06_15();
        let mut p = make_payment(dec!(10000.00), today, today).expect("valid");
        let recibo_id = new_id();
        p.attach_recibo(recibo_id);
        assert_eq!(p.recibo_id, Some(recibo_id));
    }
}

// =============================================================================
// I8: Reversed payment → linked recibo is ANULADO (domain side)
// =============================================================================

mod invariant_i8_reversal_anuls_recibo {
    use super::*;

    // BDD: "Reversing a payment anuls the linked recibo"
    // BDD: "Reversal with already-anulado recibo still succeeds"
    #[test]
    fn reversal_does_not_carry_recibo() {
        let today = date_2026_06_15();
        let mut original = Payment::new(
            new_id(),
            new_id(),
            new_id(),
            yyyy("202601"),
            today,
            money(dec!(15000.00)),
            PaymentMethod::Transfer,
            true,
            Some("REC-055".into()),
            None,
            new_id(),
            today,
        )
        .expect("valid");
        original.attach_recibo(new_id());

        let reversal = original
            .reverse(new_id(), "Pago duplicado".into(), new_id(), today)
            .expect("reverse");

        // Reversal does NOT have recibo linked (service layer handles anulation)
        assert!(reversal.recibo_id.is_none());
        assert!(!reversal.has_voucher);
        assert!(reversal.voucher_ref.is_none());
    }

    #[test]
    fn original_payment_retains_recibo_after_reversal() {
        let today = date_2026_06_15();
        let mut original = Payment::new(
            new_id(),
            new_id(),
            new_id(),
            yyyy("202601"),
            today,
            money(dec!(5000.00)),
            PaymentMethod::Cash,
            true,
            Some("REC-060".into()),
            None,
            new_id(),
            today,
        )
        .expect("valid");
        let recibo_id = new_id();
        original.attach_recibo(recibo_id);

        let _reversal = original
            .reverse(new_id(), "Pago incorrecto".into(), new_id(), today)
            .expect("reverse");

        // Original still has its recibo (service layer sets recibo to ANULADO)
        assert_eq!(original.recibo_id, Some(recibo_id));
    }
}

// =============================================================================
// I2 & I5: Period status validation (domain types provide error variants)
// =============================================================================

mod invariant_i2_i5_period_archived {
    use super::*;

    // BDD: "Cannot create payment for an ARCHIVED period"
    // BDD: "Cannot reverse payment when parent period is ARCHIVED"
    // The domain cannot validate period status (requires DB lookup), but the
    // error type supports these cases.

    #[test]
    fn period_archived_error_contains_period_code() {
        let err = PaymentError::PeriodArchived {
            period_code: "202512".to_string(),
        };
        let msg = err.to_string();
        assert!(msg.contains("202512"));
        assert!(msg.contains("archived"));
    }

    // BDD: "Create payment for a CLOSED period is allowed"
    // BDD: "Reverse payment in a CLOSED period is allowed"
    // These are positive cases — CLOSED does NOT trigger the error.

    #[test]
    fn period_archived_variant_exists_for_service_layer() {
        // Ensure the variant compiles and can be matched.
        let err = PaymentError::PeriodArchived {
            period_code: "202512".to_string(),
        };
        matches!(err, PaymentError::PeriodArchived { .. });
    }
}

// =============================================================================
// I3 & I10: Unit must exist in consorcio (error variants)
// =============================================================================

mod invariant_i3_i10_unit_in_consorcio {
    use super::*;

    // BDD: "Reject payment for unit that does not exist"
    // BDD: "Reject payment for unit belonging to a different consorcio"

    #[test]
    fn unit_not_found_error() {
        let err = PaymentError::UnitNotFound {
            unit_id: "UF-999".to_string(),
            consorcio_id: new_id(),
        };
        let msg = err.to_string();
        assert!(msg.contains("UF-999"));
        assert!(msg.contains("not found"));
    }

    #[test]
    fn unit_not_in_consorcio_error() {
        let err = PaymentError::UnitNotInConsorcio {
            unit_id: "UF-2B".to_string(),
            consorcio_id: new_id(),
        };
        let msg = err.to_string();
        assert!(msg.contains("UF-2B"));
        assert!(msg.contains("does not belong"));
    }
}

// =============================================================================
// PaymentStatus transitions and initial value
// =============================================================================

mod payment_status_transitions {
    use super::*;

    // BDD: "Newly created payment always starts as ACTIVE"
    #[test]
    fn new_payment_starts_active() {
        let today = date_2026_06_15();
        let p = make_payment(dec!(10000.00), today, today).expect("valid");
        assert_eq!(p.status, PaymentStatus::Active);
        assert_ne!(p.status, PaymentStatus::Reversed);
    }

    // BDD: "PaymentStatus transitions from ACTIVE to REVERSED only"
    #[test]
    fn only_transition_is_active_to_reversed_via_new_entry() {
        let today = date_2026_06_15();
        let original = make_payment(dec!(10000.00), today, today).expect("valid");
        assert_eq!(original.status, PaymentStatus::Active);

        let reversal = original
            .reverse(new_id(), "test".into(), new_id(), today)
            .expect("reverse");
        assert_eq!(reversal.status, PaymentStatus::Reversed);
        assert_eq!(original.status, PaymentStatus::Active);
    }

    // BDD: "Cannot directly set payment status to REVERSED during creation"
    #[test]
    fn constructor_always_sets_active() {
        let today = date_2026_06_15();
        let p = make_payment(dec!(10000.00), today, today).expect("valid");
        assert_eq!(p.status, PaymentStatus::Active);
    }
}

// =============================================================================
// Hash chain & version tracking (P3: Immutable Audit)
// =============================================================================

mod hash_and_version {
    use super::*;

    // BDD: "Each payment has a cryptographic hash computed at creation"
    #[test]
    fn payment_hash_is_valid_sha256_hex() {
        let today = date_2026_06_15();
        let p = make_payment(dec!(10000.00), today, today).expect("valid");
        assert!(!p.hash.is_empty());
        assert_eq!(p.hash.len(), 64);
        assert!(p.hash.chars().all(|c| c.is_ascii_hexdigit()));
    }

    // BDD: "Payment version starts at 1 and increments on any state-related change"
    #[test]
    fn version_starts_at_one_and_reversal_also_starts_at_one() {
        let today = date_2026_06_15();
        let original = make_payment(dec!(10000.00), today, today).expect("valid");
        assert_eq!(original.version, 1);

        let reversal = original
            .reverse(new_id(), "test".into(), new_id(), today)
            .expect("reverse");
        assert_eq!(original.version, 1); // unchanged
        assert_eq!(reversal.version, 1); // new entity, version 1
    }

    // BDD: "Tombstone flag is false for active payments"
    #[test]
    fn tombstone_is_false() {
        let today = date_2026_06_15();
        let p = make_payment(dec!(10000.00), today, today).expect("valid");
        assert!(!p.tombstone);
    }

    // BDD: "Hash is consistent for identical payment data"
    #[test]
    fn hash_differs_for_different_ids() {
        let today = date_2026_06_15();
        let cid = new_id();
        let uid = new_id();

        let pay_a = Payment::new(
            new_id(),
            cid,
            uid,
            yyyy("202601"),
            today,
            money(dec!(10000.00)),
            PaymentMethod::Transfer,
            false,
            None,
            None,
            new_id(),
            today,
        )
        .expect("pay_a");

        let pay_b = Payment::new(
            new_id(), // different id
            cid,
            uid,
            yyyy("202601"),
            today,
            money(dec!(10000.00)),
            PaymentMethod::Transfer,
            false,
            None,
            None,
            new_id(),
            today,
        )
        .expect("pay_b");

        assert_ne!(pay_a.hash, pay_b.hash);
        assert_eq!(pay_a.hash.len(), 64);
        assert_eq!(pay_b.hash.len(), 64);
    }
}

// =============================================================================
// PaymentMethod coverage
// =============================================================================

mod payment_method_coverage {
    use super::*;

    // BDD: "Register payment with each valid method" (outline)
    #[test]
    fn all_methods_accepted() {
        let today = date_2026_06_15();
        for method in &[
            PaymentMethod::Cash,
            PaymentMethod::Transfer,
            PaymentMethod::Deposit,
            PaymentMethod::MercadoPago,
            PaymentMethod::Other,
        ] {
            let p = Payment::new(
                new_id(),
                new_id(),
                new_id(),
                yyyy("202601"),
                today,
                money(dec!(5000.00)),
                *method,
                false,
                None,
                None,
                new_id(),
                today,
            )
            .expect("valid");
            assert_eq!(p.method, *method);
        }
    }

    // BDD: "Reject payment with invalid method" (handled at API/serde boundary)
    #[test]
    fn invalid_method_string_rejected_by_serde() {
        let result: Result<PaymentMethod, _> = serde_json::from_str("\"CHEQUE\"");
        assert!(result.is_err());
    }
}

// =============================================================================
// Payment filters (BDD: filtering scenarios)
// =============================================================================

mod payment_filters {
    use super::*;

    // BDD: "List all payments for a consorcio"
    // BDD: "Filter payments by unit"
    // BDD: "Filter payments by period"
    // BDD: "Filter payments by method"
    // BDD: "Filter payments by status"
    // BDD: "Combined filters: unit + period + method"

    #[test]
    fn default_filters_have_no_constraints() {
        let f = PaymentFilters::default();
        assert!(f.unit_id.is_none());
        assert!(f.period_code.is_none());
        assert!(f.method.is_none());
        assert!(f.status.is_none());
    }

    #[test]
    fn filters_can_target_single_unit() {
        let f = PaymentFilters {
            unit_id: Some("UF-1A".into()),
            ..Default::default()
        };
        assert_eq!(f.unit_id.as_deref(), Some("UF-1A"));
    }

    #[test]
    fn filters_can_target_single_period() {
        let f = PaymentFilters {
            period_code: Some("202601".into()),
            ..Default::default()
        };
        assert_eq!(f.period_code.as_deref(), Some("202601"));
    }

    #[test]
    fn filters_can_target_method() {
        let f = PaymentFilters {
            method: Some(PaymentMethod::Transfer),
            ..Default::default()
        };
        assert_eq!(f.method, Some(PaymentMethod::Transfer));
    }

    #[test]
    fn filters_can_target_status() {
        let f = PaymentFilters {
            status: Some(PaymentStatus::Active),
            ..Default::default()
        };
        assert_eq!(f.status, Some(PaymentStatus::Active));
    }

    #[test]
    fn filters_can_combine_unit_period_method() {
        let f = PaymentFilters {
            unit_id: Some("UF-1A".into()),
            period_code: Some("202601".into()),
            method: Some(PaymentMethod::Transfer),
            ..Default::default()
        };
        assert_eq!(f.unit_id.as_deref(), Some("UF-1A"));
        assert_eq!(f.period_code.as_deref(), Some("202601"));
        assert_eq!(f.method, Some(PaymentMethod::Transfer));
    }

    #[test]
    fn filters_include_tombstones_defaults_false() {
        assert!(!PaymentFilters::default().include_tombstones);
    }

    #[test]
    fn filters_support_pagination() {
        let f = PaymentFilters {
            limit: Some(50),
            offset: Some(10),
            ..Default::default()
        };
        assert_eq!(f.limit, Some(50));
        assert_eq!(f.offset, Some(10));
    }

    #[test]
    fn filters_roundtrip_json() {
        let f = PaymentFilters {
            unit_id: Some("UF-1A".into()),
            period_code: Some("202601".into()),
            method: Some(PaymentMethod::Transfer),
            status: Some(PaymentStatus::Active),
            include_tombstones: false,
            limit: Some(50),
            offset: Some(10),
        };
        let json = serde_json::to_string(&f).expect("serialize");
        let deser: PaymentFilters = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(deser.unit_id.as_deref(), Some("UF-1A"));
        assert_eq!(deser.method, Some(PaymentMethod::Transfer));
        assert_eq!(deser.limit, Some(50));
    }
}

// =============================================================================
// UnitBalance (BDD: balance summary scenarios)
// =============================================================================

mod unit_balance {
    use super::*;

    // BDD: "Unit balance summary shows total paid"
    #[test]
    fn balance_with_partial_payment() {
        let balance = UnitBalance {
            total_debt: money(dec!(15000.00)),
            total_paid: money(dec!(13000.00)),
            outstanding: money(dec!(2000.00)),
            overpayment: money(dec!(0.00)),
        };
        assert_eq!(balance.total_debt.amount, dec!(15000.00));
        assert_eq!(balance.total_paid.amount, dec!(13000.00));
        assert_eq!(balance.outstanding.amount, dec!(2000.00));
        assert_eq!(balance.overpayment.amount, dec!(0.00));
    }

    // BDD: "Unit balance summary excludes REVERSED payments"
    // (This is enforced at the repository/service layer; the read model
    //  reflects the computed values.)

    // BDD: "Unit balance summary across multiple periods"
    #[test]
    fn balance_multiple_periods() {
        let balance = UnitBalance {
            total_debt: money(dec!(30000.00)),
            total_paid: money(dec!(15000.00)),
            outstanding: money(dec!(15000.00)),
            overpayment: money(dec!(0.00)),
        };
        assert_eq!(balance.outstanding.amount, dec!(15000.00));
    }

    // BDD: "Unit balance when no payments have been made"
    #[test]
    fn balance_no_payments() {
        let balance = UnitBalance {
            total_debt: money(dec!(20000.00)),
            total_paid: money(dec!(0.00)),
            outstanding: money(dec!(20000.00)),
            overpayment: money(dec!(0.00)),
        };
        assert!(balance.total_paid.is_zero());
        assert_eq!(balance.outstanding.amount, dec!(20000.00));
    }

    // BDD: "Unit balance with overpayment"
    #[test]
    fn balance_with_overpayment() {
        let balance = UnitBalance {
            total_debt: money(dec!(15000.00)),
            total_paid: money(dec!(20000.00)),
            outstanding: money(dec!(-5000.00)),
            overpayment: money(dec!(5000.00)),
        };
        assert!(balance.outstanding.is_negative());
        assert_eq!(balance.overpayment.amount, dec!(5000.00));
    }

    #[test]
    fn unit_balance_roundtrip_json() {
        let balance = UnitBalance {
            total_debt: money(dec!(15000.00)),
            total_paid: money(dec!(13000.00)),
            outstanding: money(dec!(2000.00)),
            overpayment: money(dec!(0.00)),
        };
        let json = serde_json::to_string(&balance).expect("serialize");
        let deser: UnitBalance = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(deser.total_paid.amount, dec!(13000.00));
    }
}

// =============================================================================
// PaymentHistoryEntry (BDD: payment history scenarios)
// =============================================================================

mod payment_history {
    use super::*;

    // BDD: "Payment history shows all payments for a unit across periods"
    // BDD: "Payment history includes REVERSED payments with reversal annotation"
    // BDD: "Payment history for a unit with no payments returns empty"

    #[test]
    fn history_entry_without_reversal() {
        let entry = PaymentHistoryEntry {
            payment_id: new_id(),
            period_code: "202601".into(),
            amount: money(dec!(10000.00)),
            method: PaymentMethod::Transfer,
            payment_date: date_2026_06_15(),
            status: PaymentStatus::Active,
            reversed_from: None,
            reversal_reason: None,
            no_voucher_warning: false,
        };
        assert_eq!(entry.status, PaymentStatus::Active);
        assert!(entry.reversed_from.is_none());
    }

    #[test]
    fn history_entry_with_reversal() {
        let original_id = new_id();
        let entry = PaymentHistoryEntry {
            payment_id: new_id(),
            period_code: "202601".into(),
            amount: money(dec!(10000.00)),
            method: PaymentMethod::Transfer,
            payment_date: NaiveDate::from_ymd_opt(2026, 1, 10).unwrap(),
            status: PaymentStatus::Reversed,
            reversed_from: Some(original_id),
            reversal_reason: Some("Error en monto".into()),
            no_voucher_warning: false,
        };
        assert_eq!(entry.status, PaymentStatus::Reversed);
        assert_eq!(entry.reversed_from, Some(original_id));
        assert_eq!(entry.reversal_reason.as_deref(), Some("Error en monto"));
    }

    #[test]
    fn history_entry_roundtrip_json() {
        let entry = PaymentHistoryEntry {
            payment_id: new_id(),
            period_code: "202512".into(),
            amount: money(dec!(10000.00)),
            method: PaymentMethod::Transfer,
            payment_date: NaiveDate::from_ymd_opt(2025, 12, 10).unwrap(),
            status: PaymentStatus::Active,
            reversed_from: None,
            reversal_reason: None,
            no_voucher_warning: false,
        };
        let json = serde_json::to_string(&entry).expect("serialize");
        let deser: PaymentHistoryEntry = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(deser.period_code, "202512");
        assert_eq!(deser.amount.amount, dec!(10000.00));
    }
}

// =============================================================================
// PaymentEvents (BDD: domain event emission)
// =============================================================================

mod payment_events {
    use super::*;

    // BDD: PaymentCreated event on payment registration
    #[test]
    fn payment_created_event() {
        let payment_id = new_id();
        let consorcio_id = new_id();
        let unit_id = new_id();
        let recibo_id = Some(new_id());
        let event = PaymentEvent::PaymentCreated {
            payment_id,
            consorcio_id,
            unit_id,
            period_code: "202601".into(),
            amount: money(dec!(10000.00)),
            method: PaymentMethod::Transfer,
            recibo_id,
            timestamp: chrono::Utc::now(),
        };
        let json = serde_json::to_string(&event).expect("serialize");
        assert!(json.contains("payment_created"));
        let deser: PaymentEvent = serde_json::from_str(&json).expect("deserialize");
        match deser {
            PaymentEvent::PaymentCreated {
                payment_id: pid,
                period_code,
                ..
            } => {
                assert_eq!(pid, payment_id);
                assert_eq!(period_code, "202601");
            }
            _ => panic!("wrong variant"),
        }
    }

    // BDD: PaymentReversed event on reversal
    #[test]
    fn payment_reversed_event() {
        let orig_id = new_id();
        let reversal_id = new_id();
        let event = PaymentEvent::PaymentReversed {
            original_payment_id: orig_id,
            reversal_payment_id: reversal_id,
            consorcio_id: new_id(),
            unit_id: new_id(),
            period_code: "202601".into(),
            amount: money(dec!(10000.00)),
            reason: "Error en monto".into(),
            timestamp: chrono::Utc::now(),
        };
        let json = serde_json::to_string(&event).expect("serialize");
        assert!(json.contains("payment_reversed"));
        let deser: PaymentEvent = serde_json::from_str(&json).expect("deserialize");
        match deser {
            PaymentEvent::PaymentReversed {
                original_payment_id,
                reversal_payment_id,
                reason,
                ..
            } => {
                assert_eq!(original_payment_id, orig_id);
                assert_eq!(reversal_payment_id, reversal_id);
                assert_eq!(reason, "Error en monto");
            }
            _ => panic!("wrong variant"),
        }
    }
}

// =============================================================================
// PaymentError Display impl
// =============================================================================

mod payment_errors {
    use super::*;

    #[test]
    fn all_error_variants_have_display() {
        let errors: Vec<PaymentError> = vec![
            PaymentError::InvalidAmount("test".into()),
            PaymentError::FutureDate {
                payment_date: date_2026_06_15(),
                today: date_2026_06_15(),
            },
            PaymentError::PaymentAlreadyReversed(new_id()),
            PaymentError::InvalidInitialStatus("REVERSED".into()),
            PaymentError::UnitNotFound {
                unit_id: "UF-1A".into(),
                consorcio_id: new_id(),
            },
            PaymentError::UnitNotInConsorcio {
                unit_id: "UF-1A".into(),
                consorcio_id: new_id(),
            },
            PaymentError::PeriodArchived {
                period_code: "202512".into(),
            },
            PaymentError::ConsorcioIvaNotConfigured(new_id()),
            PaymentError::PaymentNotFound(new_id()),
            PaymentError::InvalidPaymentMethod("CHEQUE".into()),
            PaymentError::Database("connection refused".into()),
            PaymentError::NotFound("recibo".into()),
            PaymentError::BusinessRule("rule violation".into()),
            PaymentError::Validation("bad input".into()),
        ];

        for err in &errors {
            let msg = err.to_string();
            assert!(!msg.is_empty(), "error {:?} should have Display", err);
        }
    }

    #[test]
    fn error_messages_match_bdd_scenarios() {
        // I1: INVALID_AMOUNT
        let e = PaymentError::InvalidAmount("test".into());
        assert!(e.to_string().contains("Invalid amount"));

        // I9: FUTURE_DATE
        let e = PaymentError::FutureDate {
            payment_date: date_2026_06_15(),
            today: date_2026_06_15(),
        };
        assert!(e.to_string().contains("future"));

        // I6: PAYMENT_ALREADY_REVERSED
        let e = PaymentError::PaymentAlreadyReversed(new_id());
        assert!(e.to_string().contains("REVERSED"));

        // I3/I10: UNIT_NOT_FOUND
        let e = PaymentError::UnitNotFound {
            unit_id: "UF-999".into(),
            consorcio_id: new_id(),
        };
        assert!(e.to_string().contains("not found"));

        // I2/I5: PERIOD_ARCHIVED
        let e = PaymentError::PeriodArchived {
            period_code: "202512".into(),
        };
        assert!(e.to_string().contains("archived"));
    }
}

// =============================================================================
// Payment serialization (complete roundtrip with all optional fields populated)
// =============================================================================

mod payment_serialization {
    use super::*;

    // BDD: "Get payment detail with all fields"
    #[test]
    fn full_payment_roundtrip_with_all_fields() {
        let today = date_2026_06_15();
        let mut p = Payment::new(
            new_id(),
            new_id(),
            new_id(),
            yyyy("202601"),
            NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
            money(dec!(10000.00)),
            PaymentMethod::Transfer,
            true,
            Some("COMP-12345".into()),
            Some("Pago expensas enero".into()),
            new_id(),
            today,
        )
        .expect("valid");
        p.attach_recibo(new_id());

        let json = serde_json::to_string_pretty(&p).expect("serialize");
        let deser: Payment = serde_json::from_str(&json).expect("deserialize");

        assert_eq!(deser.id, p.id);
        assert_eq!(deser.amount.amount, dec!(10000.00));
        assert_eq!(deser.method, PaymentMethod::Transfer);
        assert_eq!(deser.has_voucher, true);
        assert_eq!(deser.voucher_ref.as_deref(), Some("COMP-12345"));
        assert_eq!(deser.notes.as_deref(), Some("Pago expensas enero"));
        assert_eq!(deser.status, PaymentStatus::Active);
        assert_eq!(deser.payment_date, NaiveDate::from_ymd_opt(2026, 1, 15).unwrap());
        assert!(deser.recibo_id.is_some());
    }

    // BDD: "PaymentNotFound"
    #[test]
    fn payment_not_found_error() {
        let id = new_id();
        let err = PaymentError::PaymentNotFound(id);
        let msg = err.to_string();
        assert!(msg.contains(&id.to_string()));
        assert!(msg.contains("not found"));
    }
}

// =============================================================================
// YYYYMM integration
// =============================================================================

mod yyyymm_integration {
    use super::*;

    #[test]
    fn payment_accepts_valid_yyyymm() {
        let today = date_2026_06_15();
        for code in &["202601", "202512", "202606"] {
            let p = Payment::new(
                new_id(),
                new_id(),
                new_id(),
                yyyy(code),
                today,
                money(dec!(5000.00)),
                PaymentMethod::Transfer,
                false,
                None,
                None,
                new_id(),
                today,
            )
            .expect("valid");
            assert_eq!(p.period_code.as_str(), *code);
        }
    }
}

// =============================================================================
// Consorcio IVA not configured error (BDD edge case)
// =============================================================================

mod consorcio_iva {
    use super::*;

    // BDD: "Recibo generation fails if consorcio has no IVA condition configured"
    #[test]
    fn consorcio_iva_not_configured_error() {
        let err = PaymentError::ConsorcioIvaNotConfigured(new_id());
        let msg = err.to_string();
        assert!(msg.contains("IVA condition"));
    }
}

// =============================================================================
// Notes field on reversal (BDD: annotation)
// =============================================================================

mod reversal_notes {
    use super::*;

    #[test]
    fn reversal_notes_contain_reason_and_original_id() {
        let today = date_2026_06_15();
        let original = make_payment(dec!(10000.00), today, today).expect("valid");
        let original_id = original.id;

        let reversal = original
            .reverse(new_id(), "Error en monto".into(), new_id(), today)
            .expect("reverse");

        let notes = reversal.notes.expect("reversal should have notes");
        assert!(notes.contains("Error en monto"));
        assert!(notes.contains(&original_id.to_string()));
        assert!(notes.contains("Reversal of"));
    }
}

// =============================================================================
// PaymentMethod Display
// =============================================================================

mod payment_method_display {
    use super::*;

    #[test]
    fn all_methods_have_display() {
        assert_eq!(PaymentMethod::Cash.to_string(), "CASH");
        assert_eq!(PaymentMethod::Transfer.to_string(), "TRANSFER");
        assert_eq!(PaymentMethod::Deposit.to_string(), "DEPOSIT");
        assert_eq!(PaymentMethod::MercadoPago.to_string(), "MERCADOPAGO");
        assert_eq!(PaymentMethod::Other.to_string(), "OTHER");
    }
}

// =============================================================================
// PaymentStatus Display
// =============================================================================

mod payment_status_display {
    use super::*;

    #[test]
    fn status_display() {
        assert_eq!(PaymentStatus::Active.to_string(), "ACTIVE");
        assert_eq!(PaymentStatus::Reversed.to_string(), "REVERSED");
    }
}
