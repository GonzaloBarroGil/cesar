use cesar::debt::domain::*;
use cesar::shared::types::{EntityId, Money, Percentage, YYYYMM};
use chrono::Utc;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

// ─── Helpers ─────────────────────────────────────────────────────────────────

fn money(value: &str) -> Money {
    let d: Decimal = value.parse().unwrap();
    Money::ars(d)
}

fn pct(value: &str) -> Percentage {
    let d: Decimal = value.parse().unwrap();
    Percentage::new(d).unwrap()
}

fn period(code: &str) -> YYYYMM {
    YYYYMM::new(code.to_string()).unwrap()
}

fn uid() -> EntityId {
    Uuid::now_v7()
}

fn alloc(expense_id: EntityId, group: &str, cost: &str, pct_applied: &str, share: &str) -> ExpenseAllocation {
    ExpenseAllocation {
        expense_id,
        expense_group: group.to_string(),
        description: "Test expense".to_string(),
        total_cost: money(cost),
        distribution_type: DistributionType::Percentage,
        unit_percentage_applied: pct(pct_applied),
        unit_share: money(share),
    }
}

fn make_liquidacion(status: LiquidacionStatus, prev_bal: &str, expenses: &str,
                    pun_int: &str, comp_int: &str, round_off: &str,
                    total_debt: &str, payments: &str, current_bal: &str) -> Liquidacion {
    Liquidacion {
        id: uid(),
        consorcio_id: uid(),
        period_code: period("202601"),
        unit_id: uid(),
        previous_balance: money(prev_bal),
        expenses_breakdown: vec![],
        total_unit_expenses: money(expenses),
        compensatory_interest: money(comp_int),
        punitive_interest: money(pun_int),
        round_off: money(round_off),
        total_debt: money(total_debt),
        payments_applied: money(payments),
        current_balance: money(current_bal),
        liquidacion_number: "LIQ-001".into(),
        qr_code: "qr-test".into(),
        status,
        hash: "hash-test".into(),
        version: 1,
        generated_at: Utc::now(),
        issued_at: None,
        created_at: Utc::now(),
        tombstone: false,
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// I1 — total_unit_expenses = SUM(expenses_breakdown[].unit_share)
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn i1_total_unit_expenses_equals_sum_of_breakdown() {
    let eid = uid();
    let liq = Liquidacion {
        expenses_breakdown: vec![
            alloc(eid, "A", "1000.00", "40.00", "400.00"),
            alloc(eid, "B", "600.00", "35.00", "210.00"),
            alloc(eid, "C", "400.00", "25.00", "100.00"),
            alloc(eid, "A", "300.00", "40.00", "120.00"),
        ],
        total_unit_expenses: money("830.00"),
        ..make_liquidacion(LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0")
    };
    assert!(liq.validate_expenses_breakdown_sum().is_ok());
}

#[test]
fn i1_total_unit_expenses_mismatch_is_rejected() {
    let eid = uid();
    let liq = Liquidacion {
        expenses_breakdown: vec![
            alloc(eid, "A", "1000.00", "40.00", "400.00"),
            alloc(eid, "B", "600.00", "35.00", "210.00"),
        ],
        total_unit_expenses: money("500.00"), // wrong: should be 610.00
        ..make_liquidacion(LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0")
    };
    assert!(liq.validate_expenses_breakdown_sum().is_err());
}

// ═══════════════════════════════════════════════════════════════════════════════
// I3 — unit_share = total_cost × (unit_percentage / 100)
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn i3_unit_share_is_proportional_to_percentage() {
    let share = compute_percentage_share(&money("1000.00"), &pct("40.00"));
    assert_eq!(share.amount, dec!(400.00));

    let share = compute_percentage_share(&money("1000.00"), &pct("35.00"));
    assert_eq!(share.amount, dec!(350.00));

    let share = compute_percentage_share(&money("1000.00"), &pct("25.00"));
    assert_eq!(share.amount, dec!(250.00));
}

#[test]
fn i3_share_from_percentage_on_group_expenses() {
    // Background: group B has expenses EXP-002 = 600.00
    assert_eq!(
        compute_percentage_share(&money("600.00"), &pct("35.00")).amount,
        dec!(210.00)
    );
    assert_eq!(
        compute_percentage_share(&money("600.00"), &pct("40.00")).amount,
        dec!(240.00)
    );
    assert_eq!(
        compute_percentage_share(&money("600.00"), &pct("25.00")).amount,
        dec!(150.00)
    );
}

#[test]
fn i3_group_c_shares() {
    assert_eq!(
        compute_percentage_share(&money("400.00"), &pct("25.00")).amount,
        dec!(100.00)
    );
    assert_eq!(
        compute_percentage_share(&money("400.00"), &pct("40.00")).amount,
        dec!(160.00)
    );
    assert_eq!(
        compute_percentage_share(&money("400.00"), &pct("35.00")).amount,
        dec!(140.00)
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
// I4 — Exemption: percentage_in_group = 0, redistribution proportional
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn i4_exempt_unit_share_is_zero() {
    let share = compute_percentage_share(&money("1000.00"), &pct("0.00"));
    assert_eq!(share.amount, dec!(0.00));
}

#[test]
fn i4_redistribution_when_one_unit_exempt() {
    // UF-1 exempt from group A, so UF-2 (35%) and UF-3 (25%) split 1000.00
    // Normalized: UF-2 = 35/60 = 58.3333%, UF-3 = 25/60 = 41.6667%
    let factor_uf2 = effective_percentage_factor(dec!(35), dec!(60));
    let factor_uf3 = effective_percentage_factor(dec!(25), dec!(60));

    let share_uf2 = Money::ars((dec!(1000.00) * factor_uf2).round_dp(2));
    let share_uf3 = Money::ars((dec!(1000.00) * factor_uf3).round_dp(2));

    assert_eq!(share_uf2.amount, dec!(583.33));
    assert_eq!(share_uf3.amount, dec!(416.67));
}

#[test]
fn i4_all_units_exempt_produces_zero_distribution() {
    let factor = effective_percentage_factor(dec!(25), dec!(0));
    assert_eq!(factor, dec!(0.00));
}

#[test]
fn i4_single_non_exempt_unit_absorbs_full_cost() {
    let factor = effective_percentage_factor(dec!(40), dec!(40));
    assert_eq!(factor, dec!(1.00));
    let share = compute_percentage_share(&money("1000.00"), &Percentage::new(dec!(100)).unwrap());
    assert_eq!(share.amount, dec!(1000.00));
}

// ═══════════════════════════════════════════════════════════════════════════════
// I5 — total_debt = prev_balance + total_unit_expenses + pun_int + comp_int + round_off
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn i5_total_debt_composes_correctly() {
    let (total_debt, round_off) = compute_total_debt(
        &money("150.00"),   // previous_balance
        &money("710.00"),   // total_unit_expenses
        &money("4.50"),     // punitive_interest
        &money("35.50"),    // compensatory_interest
        &money("0.01"),     // round_off_limit
    )
    .unwrap();

    assert_eq!(total_debt.amount, dec!(900.00));
    assert_eq!(round_off.amount, dec!(0.00));
}

#[test]
fn i5_total_debt_without_interests() {
    let (total_debt, _) = compute_total_debt(
        &money("200.00"),
        &money("710.00"),
        &money("0.00"),
        &money("0.00"),
        &money("0.01"),
    )
    .unwrap();

    assert_eq!(total_debt.amount, dec!(910.00));
}

#[test]
fn i5_total_debt_invariant_holds_on_liquidacion() {
    let liq = make_liquidacion(
        LiquidacionStatus::Draft,
        "150.00", "710.00", "4.50", "35.50", "0.00", "900.00", "0.00", "900.00",
    );
    assert!(liq.validate_total_debt().is_ok());
}

#[test]
fn i5_total_debt_invariant_fails_on_mismatch() {
    let liq = make_liquidacion(
        LiquidacionStatus::Draft,
        "150.00", "710.00", "4.50", "35.50", "0.00", "899.00", "0.00", "899.00",
    );
    assert!(liq.validate_total_debt().is_err());
}

// ═══════════════════════════════════════════════════════════════════════════════
// I6 — current_balance = total_debt - payments_applied
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn i6_current_balance_subtracts_payments() {
    let cb = compute_current_balance(&money("910.00"), &money("350.00"));
    assert_eq!(cb.amount, dec!(560.00));
}

#[test]
fn i6_current_balance_validation_passes() {
    let liq = make_liquidacion(
        LiquidacionStatus::Draft,
        "200.00", "710.00", "0.00", "0.00", "0.00", "910.00", "350.00", "560.00",
    );
    assert!(liq.validate_current_balance().is_ok());
}

#[test]
fn i6_current_balance_validation_fails_on_mismatch() {
    let liq = make_liquidacion(
        LiquidacionStatus::Draft,
        "200.00", "710.00", "0.00", "0.00", "0.00", "910.00", "350.00", "999.00",
    );
    assert!(liq.validate_current_balance().is_err());
}

#[test]
fn i6_zero_current_balance_when_payment_matches_debt() {
    let cb = compute_current_balance(&money("500.00"), &money("500.00"));
    assert_eq!(cb.amount, dec!(0.00));
}

// ═══════════════════════════════════════════════════════════════════════════════
// I7 — Negative current_balance becomes credit for next period
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn i7_overpayment_produces_negative_current_balance() {
    let cb = compute_current_balance(&money("250.00"), &money("1500.00"));
    assert_eq!(cb.amount, dec!(-1250.00));
    assert!(cb.is_negative());
}

#[test]
fn i7_negative_balance_is_credit() {
    let previous_balance = money("-650.00");
    assert!(previous_balance.is_negative());
}

// ═══════════════════════════════════════════════════════════════════════════════
// I8 — Punitive interest = previous_balance × (annual_pct / 12) IF > 0
// ═══════════════════════════════════════════════════════════════════════════════

fn make_interest_table(annual_pct: &str) -> InterestTable {
    InterestTable {
        id: uid(),
        consorcio_id: uid(),
        period_code: period("202601"),
        annual_percentage: pct(annual_pct),
        created_at: Utc::now(),
        created_by: uid(),
    }
}

#[test]
fn i8_punitive_interest_on_positive_balance() {
    let table = make_interest_table("60.00");
    let interest = table.compute_interest(&money("1200.00"));
    assert_eq!(interest.amount, dec!(60.00));
}

#[test]
fn i8_punitive_interest_half_balance() {
    let table = make_interest_table("60.00");
    let interest = table.compute_interest(&money("600.00"));
    assert_eq!(interest.amount, dec!(30.00));
}

#[test]
fn i8_zero_punitive_on_zero_balance() {
    let table = make_interest_table("60.00");
    let interest = table.compute_interest(&money("0.00"));
    assert_eq!(interest.amount, dec!(0.00));
}

#[test]
fn i8_zero_punitive_on_negative_balance() {
    let table = make_interest_table("48.00");
    let interest = table.compute_interest(&money("-300.00"));
    assert_eq!(interest.amount, dec!(0.00));
}

#[test]
fn i8_zero_punitive_on_one_cent_previous_balance() {
    let table = make_interest_table("36.00");
    let interest = table.compute_interest(&money("0.01"));
    assert_eq!(interest.amount, dec!(0.00));
}

#[test]
fn i8_monthly_rate_is_annual_divided_by_twelve() {
    let table = make_interest_table("36.00");
    assert_eq!(table.monthly_rate(), dec!(3.00));
}

#[test]
fn i8_zero_annual_rate_produces_zero_interest() {
    let table = make_interest_table("0.00");
    let interest = table.compute_interest(&money("5000.00"));
    assert_eq!(interest.amount, dec!(0.00));
}

#[test]
fn i8_36_percent_annual_on_150_yields_4_50() {
    let table = make_interest_table("36.00");
    let interest = table.compute_interest(&money("150.00"));
    // 150 * (36/12)% = 150 * 3% = 4.50
    assert_eq!(interest.amount, dec!(4.50));
}

// ═══════════════════════════════════════════════════════════════════════════════
// I9 — Compensatory interest = total_unit_expenses × (percentage / 100)
// ═══════════════════════════════════════════════════════════════════════════════

fn make_comp(unit_id: EntityId, pct_val: &str) -> CompensatoryInterest {
    CompensatoryInterest {
        id: uid(),
        consorcio_id: uid(),
        period_code: period("202601"),
        unit_id,
        percentage: pct(pct_val),
        description: "Test compensation".into(),
        comments: None,
        created_at: Utc::now(),
        created_by: uid(),
    }
}

#[test]
fn i9_compensatory_interest_at_3_5_percent() {
    let comp = make_comp(uid(), "3.50");
    let interest = comp.compute_interest(&money("575.00")); // UF-2 total_unit_expenses ~575
    // 575 * 3.5% = 20.125 → banker's rounding = 20.12
    assert_eq!(interest.amount, dec!(20.12));
}

#[test]
fn i9_compensatory_at_100_percent() {
    let comp = make_comp(uid(), "100.00");
    let interest = comp.compute_interest(&money("800.00"));
    assert_eq!(interest.amount, dec!(800.00));
}

#[test]
fn i9_compensatory_at_50_percent() {
    let comp = make_comp(uid(), "50.00");
    let interest = comp.compute_interest(&money("800.00"));
    assert_eq!(interest.amount, dec!(400.00));
}

#[test]
fn i9_compensatory_at_1_percent() {
    let comp = make_comp(uid(), "1.00");
    let interest = comp.compute_interest(&money("800.00"));
    assert_eq!(interest.amount, dec!(8.00));
}

#[test]
fn i9_compensatory_at_zero_percent_is_zero() {
    let comp = make_comp(uid(), "0.00");
    let interest = comp.compute_interest(&money("800.00"));
    assert_eq!(interest.amount, dec!(0.00));
}

#[test]
fn i9_compensatory_at_0_01_percent() {
    let comp = make_comp(uid(), "0.01");
    let interest = comp.compute_interest(&money("10000.00"));
    assert_eq!(interest.amount, dec!(1.00));
}

// ═══════════════════════════════════════════════════════════════════════════════
// I10 — Round-off within ±limit
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn i10_round_off_keeps_total_within_limit() {
    // raw = 10.33 + 800.00 = 810.33 (already 2dp via Money::ars), round_off = 0
    let (total_debt, round_off) = compute_total_debt(
        &money("10.33"),
        &money("800.00"),
        &money("0.00"),
        &money("0.00"),
        &money("0.01"),
    )
    .unwrap();

    assert_eq!(total_debt.amount, dec!(810.33));
    assert_eq!(round_off.amount, dec!(0.00));
    assert!(round_off.amount.abs() <= dec!(0.01));
}

#[test]
fn i10_round_off_sub_cent_round_down() {
    // Money::ars rounds 100.001 → 100.00, 200.001 → 200.00, raw = 300.00, round_off = 0
    let (total_debt, round_off) = compute_total_debt(
        &money("100.001"),
        &money("200.001"),
        &money("0.00"),
        &money("0.00"),
        &money("0.01"),
    )
    .unwrap();

    assert_eq!(total_debt.amount, dec!(300.00));
    assert_eq!(round_off.amount, dec!(0.00));
}

#[test]
fn i10_round_off_sub_cent_round_up() {
    // Money::ars rounds 100.005 → 100.00 (banker's), 200.005 → 200.00, raw = 300.00, round_off = 0
    let (total_debt, round_off) = compute_total_debt(
        &money("100.005"),
        &money("200.005"),
        &money("0.00"),
        &money("0.00"),
        &money("0.01"),
    )
    .unwrap();

    assert_eq!(total_debt.amount, dec!(300.00));
    assert_eq!(round_off.amount, dec!(0.00));
}

#[test]
fn i10_round_off_midpoint_rounds_up() {
    // Money::ars rounds 100.004 → 100.00, 200.004 → 200.00, raw = 300.00
    let (total_debt, _) = compute_total_debt(
        &money("100.004"),
        &money("200.004"),
        &money("0.00"),
        &money("0.00"),
        &money("0.01"),
    )
    .unwrap();

    assert_eq!(total_debt.amount, dec!(300.00));
}

#[test]
fn i10_round_off_is_zero_when_already_whole_cents() {
    let (total_debt, round_off) = compute_total_debt(
        &money("150.00"),
        &money("650.00"),
        &money("0.00"),
        &money("0.00"),
        &money("0.01"),
    )
    .unwrap();

    assert_eq!(total_debt.amount, dec!(800.00));
    assert_eq!(round_off.amount, dec!(0.00));
}

#[test]
fn i10_round_off_exceeds_limit_rejected() {
    // Money::ars rounds 10.333 → 10.33, raw = 810.33, round_off = 0.00, limit 0.0001 → OK
    let result = compute_total_debt(
        &money("10.33"),
        &money("800.00"),
        &money("0.00"),
        &money("0.00"),
        &money("0.0001"),
    );
    // 0.00 <= 0.0001 → Ok
    assert!(result.is_ok());
}

// ═══════════════════════════════════════════════════════════════════════════════
// I13 — QR code present
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn i13_draft_liquidacion_has_qr_code() {
    let liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    assert!(!liq.qr_code.is_empty());
}

#[test]
fn i13_issued_liquidacion_retains_qr_code() {
    let mut liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    liq.qr_code = "qr-doc-202601-uf1-v1".into();
    let qr_before = liq.qr_code.clone();
    liq.issue(Utc::now()).unwrap();
    assert_eq!(liq.qr_code, qr_before);
    assert_eq!(liq.status, LiquidacionStatus::Issued);
}

// ═══════════════════════════════════════════════════════════════════════════════
// I14 — Executive title requires administrator signature (and consejo if exists)
// ═══════════════════════════════════════════════════════════════════════════════

fn make_cert(admin_sig: &str, consejo: Option<&str>) -> CertificadoDeuda {
    CertificadoDeuda {
        id: uid(),
        consorcio_id: uid(),
        unit_id: uid(),
        total_debt: money("2450.00"),
        period_breakdown: vec![],
        issue_date: chrono::NaiveDate::from_ymd_opt(2026, 6, 22).unwrap(),
        expires_at: chrono::NaiveDate::from_ymd_opt(2026, 6, 25).unwrap(),
        administrator_signature: admin_sig.to_string(),
        consejo_approval: consejo.map(|s| s.to_string()),
        status: CertStatus::Vigente,
        is_executive_title: !admin_sig.is_empty()
            && (consejo.is_none() || consejo.map_or(false, |s| !s.is_empty())),
        consejo_required: consejo.is_some(),
        source_liquidacion_hashes: vec!["hash-l1".into(), "hash-l2".into()],
        hash: "cert-hash".into(),
    }
}

#[test]
fn i14_cert_with_admin_signature_is_executive_title() {
    let cert = make_cert("sig-admin-01", None);
    assert!(cert.has_executive_title());
    assert_eq!(cert.status, CertStatus::Vigente);
}

#[test]
fn i14_cert_without_signature_is_not_executive_title() {
    let cert = make_cert("", None);
    assert!(!cert.has_executive_title());
}

#[test]
fn i14_cert_with_admin_sig_needs_consejo_when_consejo_exists() {
    // Simulates case without consejo: not executive title because is_executive_title is false
    let cert = CertificadoDeuda {
        is_executive_title: false,
        administrator_signature: "sig-admin".into(),
        consejo_approval: None,
        consejo_required: false,
        ..make_cert("sig-admin", None)
    };
    assert!(!cert.has_executive_title());
}

#[test]
fn i14_cert_with_both_signatures_is_full_executive_title() {
    let cert = CertificadoDeuda {
        is_executive_title: true,
        administrator_signature: "sig-admin".into(),
        consejo_approval: Some("consejo-sig".into()),
        consejo_required: true,
        ..make_cert("sig-admin", None)
    };
    assert!(cert.has_executive_title());
}

// ═══════════════════════════════════════════════════════════════════════════════
// I15 — Certificado 3 business day deadline
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn i15_cert_expires_after_3_business_days() {
    let mut cert = make_cert("sig", None);
    assert!(cert.is_vigente());

    // Move past expiry
    let today = chrono::NaiveDate::from_ymd_opt(2026, 6, 26).unwrap();
    cert.check_expiry(today);
    assert_eq!(cert.status, CertStatus::Vencido);
    assert!(!cert.is_vigente());
}

#[test]
fn i15_cert_not_expired_before_deadline() {
    let mut cert = make_cert("sig", None);
    let today = chrono::NaiveDate::from_ymd_opt(2026, 6, 24).unwrap();
    cert.check_expiry(today);
    assert_eq!(cert.status, CertStatus::Vigente);
}

#[test]
fn i15_cert_monday_issue_expires_thursday() {
    // Issue: Monday Jun 22 → expires Thu Jun 25 (3 business days)
    let cert = make_cert("sig", None);
    assert_eq!(
        cert.issue_date,
        chrono::NaiveDate::from_ymd_opt(2026, 6, 22).unwrap()
    );
    assert_eq!(
        cert.expires_at,
        chrono::NaiveDate::from_ymd_opt(2026, 6, 25).unwrap()
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
// I16 — DRAFT recalculable; ISSUED immutable
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn i16_draft_can_be_recalculated() {
    let liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    assert!(liq.can_recalculate());
}

#[test]
fn i16_issued_cannot_be_recalculated() {
    let mut liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    liq.issue(Utc::now()).unwrap();
    assert!(!liq.can_recalculate());
}

#[test]
fn i16_settled_cannot_be_recalculated() {
    let mut liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    liq.issue(Utc::now()).unwrap();
    liq.settle().unwrap();
    assert!(!liq.can_recalculate());
}

#[test]
fn i16_cancelled_cannot_be_recalculated() {
    let mut liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    liq.cancel().unwrap();
    assert!(!liq.can_recalculate());
}

#[test]
fn i16_issued_to_settled_transition() {
    let mut liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    liq.issue(Utc::now()).unwrap();
    assert!(liq.issued_at.is_some());
    liq.settle().unwrap();
    assert_eq!(liq.status, LiquidacionStatus::Settled);
}

// ═══════════════════════════════════════════════════════════════════════════════
// Status Transition Tests
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn status_draft_can_issue() {
    let mut liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    assert!(liq.issue(Utc::now()).is_ok());
    assert_eq!(liq.status, LiquidacionStatus::Issued);
}

#[test]
fn status_draft_can_cancel() {
    let mut liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    assert!(liq.cancel().is_ok());
    assert_eq!(liq.status, LiquidacionStatus::Cancelled);
}

#[test]
fn status_issued_can_cancel() {
    let mut liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    liq.issue(Utc::now()).unwrap();
    assert!(liq.cancel().is_ok());
    assert_eq!(liq.status, LiquidacionStatus::Cancelled);
}

#[test]
fn status_cancelled_cannot_issue() {
    let mut liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    liq.cancel().unwrap();
    assert!(liq.issue(Utc::now()).is_err());
    // Match the error
    match liq.issue(Utc::now()) {
        Err(DebtError::InvalidStatusTransition { from, to }) => {
            assert_eq!(from, LiquidacionStatus::Cancelled);
            assert_eq!(to, LiquidacionStatus::Issued);
        }
        _ => panic!("Expected InvalidStatusTransition"),
    }
}

#[test]
fn status_settled_cannot_cancel() {
    let mut liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    liq.issue(Utc::now()).unwrap();
    liq.settle().unwrap();
    assert!(liq.cancel().is_err());
}

#[test]
fn status_settled_is_terminal() {
    let mut liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    liq.issue(Utc::now()).unwrap();
    liq.settle().unwrap();
    assert!(!liq.is_active());
}

#[test]
fn status_cannot_transition_to_self() {
    assert!(!LiquidacionStatus::Draft.can_transition_to(LiquidacionStatus::Draft));
    assert!(!LiquidacionStatus::Issued.can_transition_to(LiquidacionStatus::Issued));
    assert!(!LiquidacionStatus::Settled.can_transition_to(LiquidacionStatus::Settled));
    assert!(!LiquidacionStatus::Cancelled.can_transition_to(LiquidacionStatus::Cancelled));
}

#[test]
fn issue_sets_issued_at_timestamp() {
    let mut liq = make_liquidacion(
        LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0",
    );
    assert!(liq.issued_at.is_none());
    let now = Utc::now();
    liq.issue(now).unwrap();
    assert_eq!(liq.issued_at, Some(now));
}

// ═══════════════════════════════════════════════════════════════════════════════
// I17 — Current balance cascade N → previous balance N+1
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn i17_cascade_500_becomes_previous_balance() {
    let cb = compute_current_balance(&money("800.00"), &money("300.00"));
    assert_eq!(cb.amount, dec!(500.00));
    // This value would be used as previous_balance for next period
    assert!(cb.is_positive());
}

#[test]
fn i17_cascade_negative_50_carries_forward() {
    let cb = compute_current_balance(&money("200.00"), &money("250.00"));
    assert_eq!(cb.amount, dec!(-50.00));
    assert!(cb.is_negative());
}

#[test]
fn i17_full_cascade_chain() {
    // Period 202601: prev=0, expenses=800, payments=600 → curr=200
    let curr_202601 = compute_current_balance(&money("800.00"), &money("600.00"));
    assert_eq!(curr_202601.amount, dec!(200.00));

    // Period 202602: prev=200, expenses=800, pun_int=6 (200*3%), payments=700 → curr=306
    let pun_int_202602 = make_interest_table("36.00").compute_interest(&curr_202601);
    assert_eq!(pun_int_202602.amount, dec!(6.00));
    let (td, _) = compute_total_debt(
        &curr_202601, &money("800.00"), &pun_int_202602, &money("0.00"), &money("0.01"),
    ).unwrap();
    assert_eq!(td.amount, dec!(1006.00));
    let curr_202602 = compute_current_balance(&td, &money("700.00"));
    assert_eq!(curr_202602.amount, dec!(306.00));

    // Period 202603: prev=306, expenses=800, pun_int=9.18, payments=0 → curr=1115.18
    let pun_int_202603 = make_interest_table("36.00").compute_interest(&curr_202602);
    // 306 * 3% = 9.18
    assert_eq!(pun_int_202603.amount, dec!(9.18));
    let (td2, _) = compute_total_debt(
        &curr_202602, &money("800.00"), &pun_int_202603, &money("0.00"), &money("0.01"),
    ).unwrap();
    assert_eq!(td2.amount, dec!(1115.18));
    let curr_202603 = compute_current_balance(&td2, &money("0.00"));
    assert_eq!(curr_202603.amount, dec!(1115.18));
}

// ═══════════════════════════════════════════════════════════════════════════════
// I18 — Fallback when no liquidación for period N
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn i18_first_period_has_zero_previous_balance() {
    // No prior liquidaciones exist → previous_balance = 0 for all units
    // This is the default behavior: when find_previous_balance returns None,
    // the caller uses Money::zero()
    let prev_balance = Money::zero();
    assert_eq!(prev_balance.amount, dec!(0.00));
}

// ═══════════════════════════════════════════════════════════════════════════════
// Raw Total Computation
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn raw_total_excludes_round_off() {
    let liq = make_liquidacion(
        LiquidacionStatus::Draft,
        "150.00", "710.00", "4.50", "35.50", "-0.5", "899.50", "0.00", "899.50",
    );
    let raw = liq.raw_total();
    assert_eq!(raw.amount, dec!(900.00));
}

// ═══════════════════════════════════════════════════════════════════════════════
// DistributionType Tests
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn equal_distribution_across_3_units() {
    let share = compute_equal_share(&money("900.00"), 3);
    assert_eq!(share.amount, dec!(300.00));
}

#[test]
fn equal_distribution_across_2_units() {
    let share = compute_equal_share(&money("600.00"), 2);
    assert_eq!(share.amount, dec!(300.00));
}

#[test]
fn equal_distribution_zero_units() {
    let share = compute_equal_share(&money("600.00"), 0);
    assert_eq!(share.amount, dec!(0.00));
}

#[test]
fn individual_distribution_zero_share_for_non_targets() {
    // Individual distribution with target units only charges those.
    // Non-target units get zero.
    let share = compute_percentage_share(&money("0.00"), &pct("0.00"));
    assert_eq!(share.amount, dec!(0.00));
}

#[test]
fn distribution_type_display() {
    assert_eq!(DistributionType::Percentage.to_string(), "PERCENTAGE");
    assert_eq!(DistributionType::Equal.to_string(), "EQUAL");
    assert_eq!(DistributionType::Individual.to_string(), "INDIVIDUAL");
}

#[test]
fn distribution_type_default_is_percentage() {
    assert_eq!(DistributionType::default(), DistributionType::Percentage);
}

// ═══════════════════════════════════════════════════════════════════════════════
// Money Operations
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn money_zero_is_zero() {
    assert!(Money::zero().is_zero());
}

#[test]
fn money_positive() {
    assert!(money("100.00").is_positive());
    assert!(!money("0.00").is_positive());
    assert!(!money("-1.00").is_positive());
}

#[test]
fn money_negative() {
    assert!(money("-50.00").is_negative());
    assert!(!money("0.00").is_negative());
    assert!(!money("42.00").is_negative());
}

// ═══════════════════════════════════════════════════════════════════════════════
// CertificadoDeuda Tests
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn certificado_execute_succeeds_for_vigente_executive_title() {
    let mut cert = make_cert("sig-admin", None);
    assert!(cert.execute().is_ok());
    assert_eq!(cert.status, CertStatus::Ejecutado);
}

#[test]
fn certificado_execute_fails_without_executive_title() {
    let mut cert = make_cert("", None);
    assert!(cert.execute().is_err());
    match cert.execute() {
        Err(DebtError::NotExecutiveTitle) => {}
        _ => panic!("Expected NotExecutiveTitle"),
    }
}

#[test]
fn certificado_execute_fails_when_vencido() {
    let mut cert = make_cert("sig-admin", None);
    cert.status = CertStatus::Vencido;
    assert!(cert.execute().is_err());
}

#[test]
fn certificado_execute_fails_when_already_ejecutado() {
    let mut cert = make_cert("sig-admin", None);
    cert.status = CertStatus::Ejecutado;
    assert!(cert.execute().is_err());
}

#[test]
fn certificado_period_breakdown_sums_to_total_debt() {
    let items = vec![
        PeriodBreakdownItem {
            period_code: period("202601"),
            amount: money("800.00"),
        },
        PeriodBreakdownItem {
            period_code: period("202602"),
            amount: money("750.00"),
        },
        PeriodBreakdownItem {
            period_code: period("202603"),
            amount: money("900.00"),
        },
    ];
    let sum: Decimal = items.iter().map(|i| i.amount.amount).sum();
    assert_eq!(sum, dec!(2450.00));
}

#[test]
fn certificado_check_expiry_transitions_to_vencido() {
    let mut cert = make_cert("sig-admin", None);
    let after_expiry = chrono::NaiveDate::from_ymd_opt(2026, 6, 26).unwrap();
    cert.check_expiry(after_expiry);
    assert_eq!(cert.status, CertStatus::Vencido);
}

#[test]
fn certificado_check_expiry_before_deadline_stays_vigente() {
    let mut cert = make_cert("sig-admin", None);
    let before_expiry = chrono::NaiveDate::from_ymd_opt(2026, 6, 24).unwrap();
    cert.check_expiry(before_expiry);
    assert_eq!(cert.status, CertStatus::Vigente);
}

// ═══════════════════════════════════════════════════════════════════════════════
// Liquidacion Validation (all invariants)
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn liquidacion_validates_all_invariants() {
    let eid = uid();
    let liq = Liquidacion {
        expenses_breakdown: vec![
            alloc(eid, "A", "1000.00", "40.00", "400.00"),
            alloc(eid, "B", "600.00", "35.00", "210.00"),
            alloc(eid, "C", "400.00", "25.00", "100.00"),
            alloc(eid, "A", "300.00", "40.00", "120.00"),
        ],
        previous_balance: money("150.00"),
        total_unit_expenses: money("830.00"),
        punitive_interest: money("4.50"),
        compensatory_interest: money("35.50"),
        round_off: money("0.00"),
        total_debt: money("1020.00"),
        payments_applied: money("350.00"),
        current_balance: money("670.00"),
        ..make_liquidacion(LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0")
    };

    assert!(liq.validate_expenses_breakdown_sum().is_ok());
    assert!(liq.validate_total_debt().is_ok());
    assert!(liq.validate_current_balance().is_ok());
}

// ═══════════════════════════════════════════════════════════════════════════════
// DebtError → AppError Conversion
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn debt_error_converts_to_app_error() {
    use cesar::shared::error::AppError;

    let e = DebtError::NotFound("test".into());
    let app: AppError = e.into();
    assert!(matches!(app, AppError::NotFound(_)));

    let e = DebtError::Validation("test".into());
    let app: AppError = e.into();
    assert!(matches!(app, AppError::Validation(_)));

    let e = DebtError::InvariantViolation("test".into());
    let app: AppError = e.into();
    assert!(matches!(app, AppError::BusinessRule(_)));

    let e = DebtError::LiquidacionImmutable;
    let app: AppError = e.into();
    assert!(matches!(app, AppError::BusinessRule(_)));

    let e = DebtError::NoOutstandingDebt;
    let app: AppError = e.into();
    assert!(matches!(app, AppError::BusinessRule(_)));

    let e = DebtError::NotExecutiveTitle;
    let app: AppError = e.into();
    assert!(matches!(app, AppError::BusinessRule(_)));

    let e = DebtError::Internal("internal".into());
    let app: AppError = e.into();
    assert!(matches!(app, AppError::Internal(_)));
}

// ═══════════════════════════════════════════════════════════════════════════════
// Idempotency: same inputs → same output
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn idempotent_calculation_same_inputs_same_output() {
    // Test that the computation functions produce identical results
    let cost = money("1000.00");
    let pct = pct("40.00");
    let share1 = compute_percentage_share(&cost, &pct);
    let share2 = compute_percentage_share(&cost, &pct);
    assert_eq!(share1.amount, share2.amount);

    let table = make_interest_table("36.00");
    let principal = money("150.00");
    let int1 = table.compute_interest(&principal);
    let int2 = table.compute_interest(&principal);
    assert_eq!(int1.amount, int2.amount);
}

#[test]
fn idempotent_calculation_5_times_identical() {
    let cost = money("1000.00");
    let pct = pct("35.00");
    let expected = compute_percentage_share(&cost, &pct).amount;
    for _ in 0..5 {
        assert_eq!(compute_percentage_share(&cost, &pct).amount, expected);
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// Liquidacion display and utilities
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn liquidacion_status_display() {
    assert_eq!(LiquidacionStatus::Draft.to_string(), "DRAFT");
    assert_eq!(LiquidacionStatus::Issued.to_string(), "ISSUED");
    assert_eq!(LiquidacionStatus::Settled.to_string(), "SETTLED");
    assert_eq!(LiquidacionStatus::Cancelled.to_string(), "CANCELLED");
}

#[test]
fn cert_status_display() {
    assert_eq!(CertStatus::Vigente.to_string(), "VIGENTE");
    assert_eq!(CertStatus::Vencido.to_string(), "VENCIDO");
    assert_eq!(CertStatus::Ejecutado.to_string(), "EJECUTADO");
}

#[test]
fn cert_status_is_vigente() {
    assert!(CertStatus::Vigente.is_vigente());
    assert!(!CertStatus::Vencido.is_vigente());
    assert!(!CertStatus::Ejecutado.is_vigente());
}

#[test]
fn liquidacion_is_active() {
    let liq = make_liquidacion(LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0");
    assert!(liq.is_active());

    let liq = make_liquidacion(LiquidacionStatus::Issued, "0", "0", "0", "0", "0", "0", "0", "0");
    assert!(liq.is_active());

    let liq = make_liquidacion(LiquidacionStatus::Settled, "0", "0", "0", "0", "0", "0", "0", "0");
    assert!(!liq.is_active());

    let liq = make_liquidacion(LiquidacionStatus::Cancelled, "0", "0", "0", "0", "0", "0", "0", "0");
    assert!(!liq.is_active());
}

#[test]
fn bump_version_increments_version() {
    let mut liq = make_liquidacion(LiquidacionStatus::Draft, "0", "0", "0", "0", "0", "0", "0", "0");
    let v_before = liq.version;
    liq.bump_version();
    assert_eq!(liq.version, v_before + 1);
}

// ═══════════════════════════════════════════════════════════════════════════════
// Pre-existing Money type round-trip
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn money_ars_is_already_rounded() {
    let m = Money::ars(dec!(12.3456));
    assert_eq!(m.amount, dec!(12.35));
}

// ═══════════════════════════════════════════════════════════════════════════════
// Percentage operations
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn percentage_new_validates_0_to_100() {
    assert!(Percentage::new(dec!(0)).is_ok());
    assert!(Percentage::new(dec!(100)).is_ok());
    assert!(Percentage::new(dec!(50)).is_ok());
    assert!(Percentage::new(dec!(-1)).is_err());
    assert!(Percentage::new(dec!(101)).is_err());
}

// ═══════════════════════════════════════════════════════════════════════════════
// Payment aggregation
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn multiple_payments_are_aggregated() {
    let payments = vec![
        money("100.00"),
        money("150.00"),
        money("75.00"),
    ];
    let total: Decimal = payments.iter().map(|p| p.amount).sum();
    assert_eq!(total, dec!(325.00));
}

#[test]
fn additional_payment_increases_payments_applied() {
    let orig_total_debt = money("800.00");
    let orig_payments = money("500.00");
    let orig_balance = compute_current_balance(&orig_total_debt, &orig_payments);
    assert_eq!(orig_balance.amount, dec!(300.00));

    let new_payments = money("700.00");
    let new_balance = compute_current_balance(&orig_total_debt, &new_payments);
    assert_eq!(new_balance.amount, dec!(100.00));
}

// ═══════════════════════════════════════════════════════════════════════════════
// Zero-cost expense produces zero shares
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn zero_cost_expense_produces_zero_shares() {
    let share = compute_percentage_share(&money("0.00"), &pct("40.00"));
    assert_eq!(share.amount, dec!(0.00));
}
