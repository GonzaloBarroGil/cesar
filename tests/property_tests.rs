use cesar::consorcio::domain::PeriodStatus;
use cesar::debt::domain::{
    compute_equal_share, compute_percentage_share, compute_round_off, compute_total_debt,
    effective_percentage_factor, CompensatoryInterest, InterestTable,
};
use cesar::invoices::domain::{CAE, InvoiceLine, IvaRate};
use cesar::payments::domain::{Payment, PaymentMethod, PaymentStatus};
use cesar::shared::types::{CUIT, Money, Percentage, YYYYMM};
use chrono::NaiveDate;
use proptest::prelude::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

// ─── Helper: generate a valid CUIT checksum digit ────────────────────

fn compute_cuit_checksum(first10: &str) -> u32 {
    let multipliers: [u32; 10] = [5, 4, 3, 2, 7, 6, 5, 4, 3, 2];
    let sum: u32 = first10
        .chars()
        .enumerate()
        .map(|(i, c)| c.to_digit(10).unwrap() * multipliers[i])
        .sum();
    let remainder = sum % 11;
    match 11 - remainder {
        11 => 0,
        r => r,
    }
}

/// Only valid when checksum is a single digit (0-9), not 10.
fn is_valid_cuit_checksum(first10: &str) -> bool {
    compute_cuit_checksum(first10) < 10
}

fn default_today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 6, 15).unwrap()
}

fn valid_period() -> YYYYMM {
    YYYYMM::new("202601".to_string()).unwrap()
}

// ─── Existing tests (block form) ─────────────────────────────────────

proptest! {
    #[test]
    fn cuit_validation_never_panics_on_random_input(input in "[0-9]{0,20}") {
        let _ = CUIT::new(input);
    }

    #[test]
    fn cuit_rejects_wrong_length(input in "[0-9]{1,10}") {
        assert!(CUIT::new(input).is_err());
    }

    #[test]
    fn cuit_rejects_too_long(input in "[0-9]{12,20}") {
        assert!(CUIT::new(input).is_err());
    }

    #[test]
    fn percentage_accepts_valid_range(pct in 0.0f64..100.0) {
        let d = Decimal::try_from(pct).unwrap_or(Decimal::new(0, 0));
        if d <= Decimal::ONE_HUNDRED {
            let result = Percentage::new(d);
            assert!(result.is_ok(), "Failed for valid percentage: {pct}");
        }
    }

    #[test]
    fn percentage_rejects_negative(pct in -100.0f64..0.0) {
        let d = Decimal::try_from(pct.abs()).unwrap_or(Decimal::ZERO);
        if d > Decimal::ZERO && d <= Decimal::ONE_HUNDRED {
            let p = Percentage::new(d).unwrap();
            assert!(p.value() >= Decimal::ZERO);
        }
        let neg = Decimal::try_from(pct).unwrap_or(Decimal::ZERO);
        if neg < Decimal::ZERO {
            assert!(Percentage::new(neg).is_err());
        }
    }

    #[test]
    fn percentage_rejects_above_100(pct in 100.01f64..1000.0) {
        let d = Decimal::try_from(pct).unwrap_or(Decimal::new(10001, 2));
        assert!(Percentage::new(d).is_err(), "Accepted out-of-range: {pct}");
    }

    #[test]
    fn yyyyymm_rejects_random_garbage(s in "\\PC*") {
        if !(s.len() == 6 && s.chars().all(|c| c.is_ascii_digit())) {
            assert!(YYYYMM::new(s).is_err());
        }
    }

    #[test]
    fn yyyyymm_rejects_bad_month(month in 13..99u8) {
        let s = format!("2024{:02}", month);
        assert!(YYYYMM::new(s).is_err(), "Accepted month {month}");
    }

    #[test]
    fn money_rounding_preserves_sign(amount in -10000i32..10000) {
        let d = Decimal::new(amount as i64, 2);
        let m = Money::ars(d);
        assert_eq!(m.amount, d.round_dp(2));
    }
}

// ─── CUIT: valid CUITs pass validation ───────────────────────────────

proptest! {
    #[test]
    fn cuit_accepts_valid_checksum(
        prefix in 20u32..40,
        body in 0u32..100_000_000,
    ) {
        let first10 = format!("{:02}{:0>8}", prefix, body % 100_000_000);
        if !is_valid_cuit_checksum(&first10) {
            return Ok(());
        }
        let checksum = compute_cuit_checksum(&first10);
        let full = format!("{}{}", first10, checksum);
        assert_eq!(full.len(), 11);
        let result = CUIT::new(full);
        prop_assert!(result.is_ok(), "Valid CUIT rejected: {:?}", result.err());
    }
}

proptest! {
    #[test]
    fn cuit_rejects_wrong_checksum(
        first10 in "[0-9]{10}",
        bad_digit in 0u32..9,
    ) {
        let correct = compute_cuit_checksum(&first10);
        let wrong = (correct + 1 + bad_digit) % 10;
        if wrong != correct {
            let full = format!("{}{}", first10, wrong);
            assert!(CUIT::new(full.clone()).is_err(), "Accepted CUIT with wrong checksum: {full}");
        }
    }
}

// ─── CUIT: serde roundtrip preserves value ───────────────────────────

proptest! {
    #[test]
    fn cuit_serde_roundtrip(
        prefix in 20u32..40,
        body in 0u32..100_000_000,
    ) {
        let first10 = format!("{:02}{:0>8}", prefix, body % 100_000_000);
        if !is_valid_cuit_checksum(&first10) {
            return Ok(());
        }
        let checksum = compute_cuit_checksum(&first10);
        let full = format!("{}{}", first10, checksum);
        let cuit = CUIT::new(full).unwrap();
        let json = serde_json::to_string(&cuit).unwrap();
        let decoded: CUIT = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(cuit, decoded);
    }
}

// ─── Period: state machine transitions ───────────────────────────────

#[test]
fn period_valid_transitions_accepted() {
    assert!(PeriodStatus::Open.can_transition_to(PeriodStatus::Closed));
    assert!(PeriodStatus::Closed.can_transition_to(PeriodStatus::Archived));
}

#[test]
fn period_reverse_transitions_rejected() {
    assert!(!PeriodStatus::Closed.can_transition_to(PeriodStatus::Open));
    assert!(!PeriodStatus::Archived.can_transition_to(PeriodStatus::Closed));
    assert!(!PeriodStatus::Archived.can_transition_to(PeriodStatus::Open));
}

#[test]
fn period_no_skip_or_self_transitions() {
    assert!(!PeriodStatus::Open.can_transition_to(PeriodStatus::Archived));
    assert!(!PeriodStatus::Open.can_transition_to(PeriodStatus::Open));
    assert!(!PeriodStatus::Closed.can_transition_to(PeriodStatus::Closed));
    assert!(!PeriodStatus::Archived.can_transition_to(PeriodStatus::Archived));
}

proptest! {
    #[test]
    fn period_transitions_are_exactly_two(
        from in proptest::sample::select(&[
            PeriodStatus::Open,
            PeriodStatus::Closed,
            PeriodStatus::Archived,
        ]),
        to in proptest::sample::select(&[
            PeriodStatus::Open,
            PeriodStatus::Closed,
            PeriodStatus::Archived,
        ]),
    ) {
        let result = from.can_transition_to(to);
        let expected = matches!(
            (from, to),
            (PeriodStatus::Open, PeriodStatus::Closed)
                | (PeriodStatus::Closed, PeriodStatus::Archived)
        );
        prop_assert_eq!(result, expected,
            "can_transition_to({:?},{:?}) returned {}, expected {}",
            from, to, result, expected
        );
    }
}

// ─── CAE: format validation ──────────────────────────────────────────

proptest! {
    #[test]
    fn cae_accepts_valid_alphanumeric(len in 10u32..30) {
        let chars: [char; 36] = [
            'A','B','C','D','E','F','G','H','I','J','K','L','M',
            'N','O','P','Q','R','S','T','U','V','W','X','Y','Z',
            '0','1','2','3','4','5','6','7','8','9',
        ];
        let mut s = String::with_capacity(len as usize);
        let base = len as u64;
        for i in 0..len {
            let idx = (base.wrapping_mul(i as u64).wrapping_add(i as u64)) as usize % chars.len();
            s.push(chars[idx]);
        }
        let result = CAE::new(s);
        prop_assert!(result.is_ok(), "Valid CAE rejected: {:?}", result.err());
    }
}

#[test]
fn cae_rejects_too_short() {
    assert!(CAE::new("ABC123".to_string()).is_err());
    assert!(CAE::new("123456789".to_string()).is_err());
}

#[test]
fn cae_rejects_non_alphanumeric() {
    assert!(CAE::new("ABC-DEFG-HI".to_string()).is_err());
    assert!(CAE::new("AB CDEFGHIJ".to_string()).is_err());
    assert!(CAE::new("CAE@#123456".to_string()).is_err());
}

// ─── InvoiceLine: IVA = subtotal × rate ──────────────────────────────

proptest! {
    #[test]
    fn invoice_line_iva_matches_subtotal_times_rate(
        cantidad in 1.0f64..1000.0,
        precio in 0.01f64..1000000.0,
    ) {
        let qty = Decimal::try_from(cantidad).unwrap_or(Decimal::ONE).round_dp(2);
        let price = Decimal::try_from(precio).unwrap_or(Decimal::ONE).round_dp(2);
        if qty <= Decimal::ZERO || price <= Decimal::ZERO {
            return Ok(());
        }
        let rates = [
            IvaRate::Veintiuno,
            IvaRate::DiezComaCinco,
            IvaRate::Veintisiete,
            IvaRate::Cero,
            IvaRate::Exento,
        ];
        for &rate in &rates {
            let line = InvoiceLine::new(
                Uuid::now_v7(),
                1,
                "Property test item".into(),
                qty,
                "unidades".into(),
                Money::ars(price),
                rate,
            );
            if let Ok(line) = line {
                let expected_iva = (line.subtotal.amount * rate.as_multiplier()).round_dp(2);
                prop_assert_eq!(
                    line.importe_iva.amount, expected_iva,
                    "IVA mismatch for rate {:?}: subtotal={}, expected_iva={}, got={}",
                    rate, line.subtotal.amount, expected_iva, line.importe_iva.amount
                );
            }
        }
    }
}

proptest! {
    #[test]
    fn invoice_line_total_linea_is_subtotal_plus_iva(
        cantidad in 1.0f64..100.0,
        precio in 1.0f64..10000.0,
    ) {
        let qty = Decimal::try_from(cantidad).unwrap_or(Decimal::ONE).round_dp(2);
        let price = Decimal::try_from(precio).unwrap_or(Decimal::ONE).round_dp(2);
        if qty <= Decimal::ZERO || price <= Decimal::ZERO {
            return Ok(());
        }
        for &rate in &[IvaRate::Veintiuno, IvaRate::Exento] {
            if let Ok(line) = InvoiceLine::new(
                Uuid::now_v7(), 1, "Test".into(), qty, "u".into(),
                Money::ars(price), rate,
            ) {
                let total = line.total_linea();
                let expected = Money::ars(line.subtotal.amount + line.importe_iva.amount);
                prop_assert_eq!(total.amount, expected.amount);
            }
        }
    }
}

// ─── Debt: compute_percentage_share ──────────────────────────────────

proptest! {
    #[test]
    fn percentage_share_proportional(
        total_cents in 1i64..1_000_000_000,
        pct_cents in 1u32..10_000,
    ) {
        let total = Money::ars(Decimal::new(total_cents, 2));
        let pct = Percentage::new(Decimal::new(pct_cents as i64, 2)).unwrap();
        let share = compute_percentage_share(&total, &pct);
        let expected = (total.amount * pct.value() / dec!(100)).round_dp(2);
        prop_assert_eq!(share.amount, expected);
        prop_assert!(share.amount >= Decimal::ZERO);
        prop_assert!(share.amount <= total.amount);
    }
}

#[test]
fn percentage_share_boundary() {
    let total = Money::ars(dec!(1000.00));
    let zero = compute_percentage_share(&total, &Percentage::new(Decimal::ZERO).unwrap());
    assert_eq!(zero.amount, Decimal::ZERO);

    let full = compute_percentage_share(&total, &Percentage::new(Decimal::ONE_HUNDRED).unwrap());
    assert_eq!(full.amount, dec!(1000.00));
}

// ─── Debt: prorrateo shares sum invariant ────────────────────────────

proptest! {
    #[test]
    fn prorrateo_shares_approximate_total(
        total_cents in 100i64..10_000_000,
        num_units in 2usize..15,
    ) {
        let total = Money::ars(Decimal::new(total_cents, 2));
        // Generate percentages that sum to exactly 100.00
        // Partition 10_000 into num_units parts deterministically
        let mut raw: Vec<u32> = Vec::with_capacity(num_units);
        let mut remaining: u32 = 10_000;
        for i in 0..num_units - 1 {
            // Deterministic but pseudo-random split
            let seed = (total_cents as u32).wrapping_add(i as u32).wrapping_mul(7);
            let max_val = remaining.saturating_sub((num_units - 1 - i) as u32);
            if max_val == 0 {
                raw.push(1);
                remaining = remaining.saturating_sub(1);
            } else {
                let val = 1 + (seed % max_val.max(1));
                raw.push(val);
                remaining = remaining.saturating_sub(val);
            }
        }
        raw.push(remaining.max(1));

        let percentages: Vec<Percentage> = raw.iter()
            .map(|&v| Percentage::new(Decimal::new(v as i64, 2)).unwrap())
            .collect();
        let pct_sum: Decimal = percentages.iter().map(|p| p.value()).sum();
        prop_assert_eq!(pct_sum, Decimal::ONE_HUNDRED,
            "Percentages must sum to 100.00, got {} with values {:?}", pct_sum, raw);

        let shares: Vec<Money> = percentages.iter()
            .map(|p| compute_percentage_share(&total, p))
            .collect();
        let shares_sum: Decimal = shares.iter().map(|m| m.amount).sum();
        let diff = (shares_sum - total.amount).abs();
        let max_diff = Decimal::new(num_units as i64, 2);
        prop_assert!(
            diff <= max_diff,
            "Shares sum {} differs from total {} by {} (max allowed {})",
            shares_sum, total.amount, diff, max_diff
        );
    }
}

// ─── Debt: equal share distribution ──────────────────────────────────

proptest! {
    #[test]
    fn equal_share_sum_approximates_total(
        total_cents in 100i64..10_000_000,
        num_units in 2u32..50,
    ) {
        let total = Money::ars(Decimal::new(total_cents, 2));
        let share = compute_equal_share(&total, num_units);
        let sum = share.amount * Decimal::from(num_units);
        let diff = (sum - total.amount).abs();
        let max_diff = Decimal::new(num_units as i64, 2);
        prop_assert!(diff <= max_diff);
    }
}

// ─── Debt: effective_percentage_factor sums to 1.0 ───────────────────

proptest! {
    #[test]
    fn effective_percentage_factors_sum_to_one(
        pcts in proptest::collection::vec(1u32..10000, 2..15),
    ) {
        let total_exempt: Decimal = pcts.iter()
            .map(|&v| Decimal::new(v as i64, 2))
            .sum();
        if total_exempt == Decimal::ZERO {
            return Ok(());
        }
        let factors: Vec<Decimal> = pcts.iter()
            .map(|&v| {
                let up = Decimal::new(v as i64, 2);
                effective_percentage_factor(up, total_exempt)
            })
            .collect();
        let sum: Decimal = factors.iter().sum();
        let diff = (sum - Decimal::ONE).abs();
        prop_assert!(diff <= Decimal::new(1, 9));
    }
}

#[test]
fn effective_percentage_factor_zero_when_all_exempt() {
    let factor = effective_percentage_factor(Decimal::new(2500, 2), Decimal::ZERO);
    assert_eq!(factor, Decimal::ZERO);
}

// ─── Debt: interest never negative ───────────────────────────────────

proptest! {
    #[test]
    fn punitive_interest_never_negative(
        principal_cents in 0i64..1_000_000_000,
        rate_cents in 0u32..10000,
    ) {
        let principal = Money::ars(Decimal::new(principal_cents, 2));
        let rate = Percentage::new(Decimal::new(rate_cents as i64, 2)).unwrap();
        let table = InterestTable {
            id: Uuid::now_v7(),
            consorcio_id: Uuid::now_v7(),
            period_code: valid_period(),
            annual_percentage: rate,
            created_at: chrono::Utc::now(),
            created_by: Uuid::now_v7(),
        };
        let interest = table.compute_interest(&principal);
        prop_assert!(interest.amount >= Decimal::ZERO);
    }

    #[test]
    fn compensatory_interest_never_negative(
        total_cents in 0i64..1_000_000_000,
        rate_cents in 0u32..10000,
    ) {
        let total = Money::ars(Decimal::new(total_cents, 2));
        let rate = Percentage::new(Decimal::new(rate_cents as i64, 2)).unwrap();
        let comp = CompensatoryInterest {
            id: Uuid::now_v7(),
            consorcio_id: Uuid::now_v7(),
            period_code: valid_period(),
            unit_id: Uuid::now_v7(),
            percentage: rate,
            description: "Test".into(),
            comments: None,
            created_at: chrono::Utc::now(),
            created_by: Uuid::now_v7(),
        };
        let interest = comp.compute_interest(&total);
        prop_assert!(interest.amount >= Decimal::ZERO);
    }
}

#[test]
fn interest_zero_when_principal_zero() {
    let principal = Money::zero();
    let rate = Percentage::new(dec!(50.00)).unwrap();
    let table = InterestTable {
        id: Uuid::now_v7(),
        consorcio_id: Uuid::now_v7(),
        period_code: valid_period(),
        annual_percentage: rate,
        created_at: chrono::Utc::now(),
        created_by: Uuid::now_v7(),
    };
    let interest = table.compute_interest(&principal);
    assert_eq!(interest.amount, Decimal::ZERO);
}

// ─── Debt: round_off magnitude < limit ───────────────────────────────

proptest! {
    #[test]
    fn round_off_less_than_limit(
        raw_cents_4dp in 0i64..100_000_000_000,
        limit_cents in 1i64..100_000,
    ) {
        let raw = Decimal::new(raw_cents_4dp, 4);
        let limit = Money::ars(Decimal::new(limit_cents, 2));
        if let Ok(round_off) = compute_round_off(raw, &limit) {
            prop_assert!(round_off.amount.abs() <= limit.amount + Decimal::new(1, 9));
        }
    }

    #[test]
    fn rounding_diff_never_exceeds_half_cent(
        raw_amount_cents_4dp in 0i64..1_000_000_000,
    ) {
        let raw = Decimal::new(raw_amount_cents_4dp, 4);
        let rounded = raw.round_dp(2);
        let diff = (rounded - raw).abs();
        prop_assert!(diff <= Decimal::new(5, 3));
    }
}

// ─── Debt: total_debt = sum of components + round_off (I5) ───────────

proptest! {
    #[test]
    fn compute_total_debt_includes_all_parts(
        prev_cents in 0i64..1_000_000_000,
        exp_cents in 0i64..1_000_000_000,
        pun_cents in 0i64..1_000_000,
        comp_cents in 0i64..1_000_000,
    ) {
        let limit = Money::ars(dec!(0.50));
        let pb = Money::ars(Decimal::new(prev_cents, 2));
        let te = Money::ars(Decimal::new(exp_cents, 2));
        let pi = Money::ars(Decimal::new(pun_cents, 2));
        let ci = Money::ars(Decimal::new(comp_cents, 2));

        if let Ok((total_debt, round_off)) = compute_total_debt(&pb, &te, &pi, &ci, &limit) {
            let recomputed = Money::ars(pb.amount + te.amount + pi.amount + ci.amount + round_off.amount);
            prop_assert_eq!(total_debt.amount, recomputed.amount);
        }
    }
}

// ─── Payments: amount always positive ────────────────────────────────

proptest! {
    #[test]
    fn payment_accepts_positive_amounts(amount_cents in 1i64..100_000_000) {
        let amount = Money::ars(Decimal::new(amount_cents, 2));
        let today = default_today();
        let result = Payment::new(
            Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7(),
            valid_period(), today, amount,
            PaymentMethod::Transfer, true,
            Some("COMP-001".into()), None, Uuid::now_v7(), today,
        );
        prop_assert!(result.is_ok(), "Positive amount rejected: {:?}", result.err());
    }

    #[test]
    fn payment_rejects_non_positive_amounts(amount_cents in 0i64..1) {
        let amount = Money::ars(Decimal::new(amount_cents, 2));
        let is_bad = amount_cents == 0 || amount.is_negative();
        let today = default_today();
        let result = Payment::new(
            Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7(),
            valid_period(), today, amount,
            PaymentMethod::Transfer, false,
            None, None, Uuid::now_v7(), today,
        );
        if is_bad {
            prop_assert!(result.is_err(), "Non-positive amount should be rejected");
        }
    }
}

// ─── Payments: reversal amount matches original ──────────────────────

proptest! {
    #[test]
    fn payment_reversal_amount_matches(
        amount_cents in 1i64..100_000_000,
    ) {
        let amount = Money::ars(Decimal::new(amount_cents, 2));
        let today = default_today();
        let original = Payment::new(
            Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7(),
            valid_period(), today, amount.clone(),
            PaymentMethod::Transfer, true,
            Some("COMP-001".into()), None, Uuid::now_v7(), today,
        ).unwrap();

        let reversal = original.reverse(
            Uuid::now_v7(), "Correction".into(), Uuid::now_v7(), today,
        ).unwrap();
        prop_assert_eq!(reversal.amount.amount, original.amount.amount);
        prop_assert_eq!(reversal.status, PaymentStatus::Reversed);
        prop_assert_eq!(original.status, PaymentStatus::Active);
    }
}

// ─── Payments: reversal cannot double-reverse ────────────────────────

proptest! {
    #[test]
    fn payment_cannot_double_reverse(amount_cents in 1i64..10_000_000) {
        let amount = Money::ars(Decimal::new(amount_cents, 2));
        let today = default_today();
        let original = Payment::new(
            Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7(),
            valid_period(), today, amount,
            PaymentMethod::Deposit, false,
            None, None, Uuid::now_v7(), today,
        ).unwrap();

        let reversal = original.reverse(
            Uuid::now_v7(), "First".into(), Uuid::now_v7(), today,
        ).unwrap();
        let double = reversal.reverse(
            Uuid::now_v7(), "Second".into(), Uuid::now_v7(), today,
        );
        prop_assert!(double.is_err());
    }
}

// ─── Payments: original unchanged after reversal ─────────────────────

proptest! {
    #[test]
    fn payment_original_unchanged_after_reversal(amount_cents in 1i64..10_000_000) {
        let amount = Money::ars(Decimal::new(amount_cents, 2));
        let today = default_today();
        let original = Payment::new(
            Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7(),
            valid_period(), today, amount.clone(),
            PaymentMethod::Cash, true,
            Some("REC-1".into()), Some("Notes".into()),
            Uuid::now_v7(), today,
        ).unwrap();

        let orig_id = original.id;
        let orig_status = original.status;
        let _ = original.reverse(
            Uuid::now_v7(), "Correction".into(), Uuid::now_v7(), today,
        ).unwrap();
        prop_assert_eq!(original.id, orig_id);
        prop_assert_eq!(original.status, orig_status);
        prop_assert_eq!(original.status, PaymentStatus::Active);
    }
}

// ─── IvaRate: constants and consistency ───────────────────────────────

#[test]
fn iva_rate_multiplier_consistent() {
    assert_eq!(IvaRate::Veintiuno.as_multiplier(), dec!(0.21));
    assert_eq!(IvaRate::DiezComaCinco.as_multiplier(), dec!(0.105));
    assert_eq!(IvaRate::Veintisiete.as_multiplier(), dec!(0.27));
    assert_eq!(IvaRate::Cero.as_multiplier(), Decimal::ZERO);
    assert_eq!(IvaRate::Exento.as_multiplier(), Decimal::ZERO);
}

#[test]
fn iva_rate_is_taxable() {
    assert!(IvaRate::Veintiuno.is_taxable());
    assert!(IvaRate::DiezComaCinco.is_taxable());
    assert!(IvaRate::Veintisiete.is_taxable());
    assert!(!IvaRate::Cero.is_taxable());
    assert!(!IvaRate::Exento.is_taxable());
}

// ─── Percentage: serde roundtrip ─────────────────────────────────────

proptest! {
    #[test]
    fn percentage_serde_roundtrip(pct_cents in 0u32..10000) {
        let d = Decimal::new(pct_cents as i64, 2);
        if d <= Decimal::ONE_HUNDRED {
            let p = Percentage::new(d).unwrap();
            let json = serde_json::to_string(&p).unwrap();
            let decoded: Percentage = serde_json::from_str(&json).unwrap();
            prop_assert_eq!(p.value(), decoded.value());
        }
    }
}

// ─── YYYYMM: serde roundtrip for valid periods ──────────────────────

proptest! {
    #[test]
    fn yyyyymm_serde_roundtrip(year in 2020u16..2099, month in 1u8..13) {
        let s = format!("{:04}{:02}", year, month);
        if let Ok(period) = YYYYMM::new(s) {
            let json = serde_json::to_string(&period).unwrap();
            let decoded: YYYYMM = serde_json::from_str(&json).unwrap();
            prop_assert_eq!(period, decoded);
        }
    }
}

// ─── Money: addition preserves 2dp precision ─────────────────────────

proptest! {
    #[test]
    fn money_addition_rounds_to_2dp(a in -100000i64..100000, b in -100000i64..100000) {
        let ma = Money::ars(Decimal::new(a, 3));
        let mb = Money::ars(Decimal::new(b, 3));
        let sum = ma + mb;
        prop_assert!(sum.amount.scale() <= 2);
    }
}
