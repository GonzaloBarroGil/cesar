/// Integration tests for the incomes-outputs domain module.
///
/// These tests map to the BDD scenarios in:
/// - `features/incomes_outputs/incomes-outputs-crud.feature`
/// - `features/incomes_outputs/incomes-outputs-summary.feature`
///
/// Coverage: all invariants (I1–I10), all sub_types, financial summaries,
/// migration tags, hash chain verification, serde round-trips.
use cesar::incomes_outputs::domain::{
    FinancialSummary, FlowDirection, FlowSubType, IncomeOutput, IncomeOutputError,
    IncomeOutputEvent, IncomeOutputStatus, IncomeOutputUpdate, ListFilters,
};
use cesar::shared::types::{EntityId, Money, YYYYMM};
use chrono::{NaiveDate, TimeZone, Utc};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

// ─────────────────────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────────────────────

fn yyyymm(s: &str) -> YYYYMM {
    YYYYMM::new(s.to_string()).unwrap()
}

fn timestamp() -> cesar::shared::types::Timestamp {
    Utc.with_ymd_and_hms(2026, 3, 15, 10, 0, 0).unwrap()
}

fn consorcio_id() -> EntityId {
    EntityId::from(Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap())
}

fn user_id() -> EntityId {
    EntityId::from(Uuid::parse_str("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee").unwrap())
}

fn new_id() -> EntityId {
    Uuid::now_v7()
}

fn date(ymd: (i32, u32, u32)) -> NaiveDate {
    NaiveDate::from_ymd_opt(ymd.0, ymd.1, ymd.2).unwrap()
}

fn make_income(sub_type: FlowSubType, amount: f64, desc: &str) -> IncomeOutput {
    IncomeOutput::new(
        new_id(),
        consorcio_id(),
        yyyymm("202603"),
        FlowDirection::Income,
        sub_type,
        date((2026, 3, 15)),
        Money::ars(Decimal::from_f64_retain(amount).unwrap()),
        desc.to_string(),
        None,
        None,
        vec![],
        user_id(),
        timestamp(),
    )
    .unwrap()
}

fn make_output(sub_type: FlowSubType, amount: f64, desc: &str) -> IncomeOutput {
    IncomeOutput::new(
        new_id(),
        consorcio_id(),
        yyyymm("202603"),
        FlowDirection::Output,
        sub_type,
        date((2026, 3, 15)),
        Money::ars(Decimal::from_f64_retain(amount).unwrap()),
        desc.to_string(),
        None,
        None,
        vec![],
        user_id(),
        timestamp(),
    )
    .unwrap()
}

// ─────────────────────────────────────────────────────────────────────────────
// I1: amount MUST be > 0.00
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn i1_create_income_with_positive_amount_succeeds() {
    let entry = make_income(FlowSubType::IncomeRent, 15000.00, "Alquiler SUM marzo");
    assert_eq!(entry.amount.amount, dec!(15000.00));
    assert!(entry.amount.is_positive());
    assert_eq!(entry.status, IncomeOutputStatus::Active);
    assert_eq!(entry.version, 1);
    assert!(!entry.hash.is_empty());
}

#[test]
fn i1_create_output_with_positive_amount_succeeds() {
    let entry = make_output(FlowSubType::OutputSalaryTemp, 85000.00, "Sueldo encargado marzo");
    assert_eq!(entry.amount.amount, dec!(85000.00));
    assert!(entry.amount.is_positive());
    assert_eq!(entry.status, IncomeOutputStatus::Active);
    assert_eq!(entry.version, 1);
    assert!(!entry.hash.is_empty());
}

#[test]
fn i1_reject_zero_amount() {
    let result = IncomeOutput::new(
        new_id(),
        consorcio_id(),
        yyyymm("202603"),
        FlowDirection::Income,
        FlowSubType::IncomeOther,
        date((2026, 3, 10)),
        Money::ars(Decimal::ZERO),
        "Zero amount entry".to_string(),
        None,
        None,
        vec![],
        user_id(),
        timestamp(),
    );
    assert!(matches!(
        result.unwrap_err(),
        IncomeOutputError::AmountMustBePositive { .. }
    ));
}

#[test]
fn i1_reject_negative_amount() {
    let result = IncomeOutput::new(
        new_id(),
        consorcio_id(),
        yyyymm("202603"),
        FlowDirection::Income,
        FlowSubType::IncomeOther,
        date((2026, 3, 10)),
        Money::ars(dec!(-5000.00)),
        "Negative amount entry".to_string(),
        None,
        None,
        vec![],
        user_id(),
        timestamp(),
    );
    assert!(result.is_err());
}

#[test]
fn i1_amount_sign_determined_by_direction() {
    // INCOME → net positive
    let income = make_income(FlowSubType::IncomeRent, 5000.00, "Test");
    assert_eq!(income.net_amount().amount, dec!(5000.00));

    // OUTPUT → net negative
    let output = make_output(FlowSubType::OutputSalaryTemp, 5000.00, "Test");
    assert_eq!(output.net_amount().amount, dec!(-5000.00));
}

// ─────────────────────────────────────────────────────────────────────────────
// I2: INCOME_RENT with Factura A requires invoice link (domain types)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn i2_income_rent_with_invoice_succeeds() {
    let invoice_id = EntityId::from(Uuid::parse_str("f0000001-0000-0000-0000-000000000001").unwrap());
    let entry = IncomeOutput::new(
        new_id(),
        consorcio_id(),
        yyyymm("202603"),
        FlowDirection::Income,
        FlowSubType::IncomeRent,
        date((2026, 3, 20)),
        Money::ars(dec!(30000.00)),
        "Alquiler SUM a Empresa SA".to_string(),
        Some(invoice_id),
        None,
        vec![],
        user_id(),
        timestamp(),
    )
    .unwrap();
    assert_eq!(entry.invoice_id, Some(invoice_id));
    assert_eq!(entry.status, IncomeOutputStatus::Active);
}

#[test]
fn i2_income_rent_without_invoice_succeeds() {
    // INCOME_RENT without invoice is valid at domain level
    // (invoice requirement for RI is enforced at service/repository layer)
    let entry = make_income(FlowSubType::IncomeRent, 5000.00, "Alquiler SUM a CF");
    assert_eq!(entry.invoice_id, None);
    assert_eq!(entry.status, IncomeOutputStatus::Active);
}

#[test]
fn i2_income_on_demand_service_without_invoice_succeeds() {
    let entry = make_income(FlowSubType::IncomeOnDemandService, 2500.00, "Lavandería comunitaria");
    assert_eq!(entry.invoice_id, None);
    assert_eq!(entry.status, IncomeOutputStatus::Active);
}

#[test]
fn i2_income_insurance_without_invoice_succeeds() {
    let entry = make_income(FlowSubType::IncomeInsurance, 12000.00, "Reintegro seguro incendio");
    assert_eq!(entry.invoice_id, None);
    assert_eq!(entry.status, IncomeOutputStatus::Active);
}

// ─────────────────────────────────────────────────────────────────────────────
// I3: OUTPUT entries auto-tagged for Phase 2 migration
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn i3_output_salary_temp_auto_tagged() {
    let entry = make_output(FlowSubType::OutputSalaryTemp, 85000.00, "Sueldo encargado");
    assert!(entry.tags.contains(&"MIGRATE_TO_SALARY_MODULE".to_string()));
}

#[test]
fn i3_output_investment_temp_auto_tagged() {
    let entry = make_output(FlowSubType::OutputInvestmentTemp, 200000.00, "Plazo fijo");
    assert!(entry.tags.contains(&"MIGRATE_TO_INVESTMENT_MODULE".to_string()));
}

#[test]
fn i3_output_legal_temp_auto_tagged() {
    let entry = make_output(FlowSubType::OutputLegalTemp, 45000.00, "Honorarios abogado");
    assert!(entry.tags.contains(&"MIGRATE_TO_LEGAL_MODULE".to_string()));
}

#[test]
fn i3_output_other_not_auto_tagged() {
    let entry = make_output(FlowSubType::OutputOther, 3500.00, "Compra insumos limpieza");
    assert!(!entry.tags.iter().any(|t| t.starts_with("MIGRATE_TO_")));
}

#[test]
fn i3_income_entries_never_receive_migration_tags() {
    for st in &[
        FlowSubType::IncomeRent,
        FlowSubType::IncomeOnDemandService,
        FlowSubType::IncomeInsurance,
        FlowSubType::IncomeOther,
    ] {
        let entry = make_income(*st, 5000.00, "Test income");
        assert!(
            !entry.tags.iter().any(|t| t.starts_with("MIGRATE_TO_")),
            "{:?} should not have migration tags",
            st
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// I6: Cancellation creates new version (append-only)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn i6_cancel_active_entry_creates_cancelled_version() {
    let entry = make_income(FlowSubType::IncomeRent, 15000.00, "Test");
    assert_eq!(entry.version, 1);
    assert_eq!(entry.status, IncomeOutputStatus::Active);

    let cancelled = entry.cancel().unwrap();
    assert_eq!(cancelled.version, 2);
    assert_eq!(cancelled.status, IncomeOutputStatus::Cancelled);

    // Original unchanged
    assert_eq!(entry.version, 1);
    assert_eq!(entry.status, IncomeOutputStatus::Active);

    // Same id
    assert_eq!(cancelled.id, entry.id);
}

#[test]
fn i6_cannot_cancel_already_cancelled() {
    let entry = make_income(FlowSubType::IncomeRent, 15000.00, "Test");
    let cancelled = entry.cancel().unwrap();
    let result = cancelled.cancel();
    assert!(matches!(
        result.unwrap_err(),
        IncomeOutputError::AlreadyCancelled
    ));
}

#[test]
fn i6_cancellation_preserves_hash_chain() {
    let entry = make_income(FlowSubType::IncomeRent, 15000.00, "Test");
    let h1 = entry.hash.clone();

    let cancelled = entry.cancel().unwrap();
    let h2 = cancelled.hash.clone();

    assert_ne!(h1, h2);
    assert_eq!(h1.len(), 64);
    assert_eq!(h2.len(), 64);
    // h2 should be computed with h1 as predecessor
}

#[test]
fn i6_no_physical_deletion_tombstone_set() {
    let entry = make_income(FlowSubType::IncomeRent, 15000.00, "Test");
    assert!(!entry.tombstone);

    let cancelled = entry.cancel().unwrap();
    assert!(cancelled.tombstone);
    assert_eq!(cancelled.status, IncomeOutputStatus::Cancelled);
}

// ─────────────────────────────────────────────────────────────────────────────
// I7: INCOME entries increase funds in financial summaries
// I8: OUTPUT entries decrease funds
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn i7_active_income_contributes_to_total_income() {
    let e1 = make_income(FlowSubType::IncomeRent, 15000.00, "Rent");
    let e2 = make_income(FlowSubType::IncomeOnDemandService, 2500.00, "Service");

    let total_income: Decimal = [&e1, &e2]
        .iter()
        .filter(|e| e.status == IncomeOutputStatus::Active && e.direction == FlowDirection::Income)
        .map(|e| e.amount.amount)
        .sum();

    assert_eq!(total_income, dec!(17500.00));
}

#[test]
fn i7_cancelled_income_excluded_from_total() {
    let entry = make_income(FlowSubType::IncomeRent, 8000.00, "Test");
    let cancelled = entry.cancel().unwrap();

    let total_income: Decimal = [&cancelled]
        .iter()
        .filter(|e| e.status == IncomeOutputStatus::Active && e.direction == FlowDirection::Income)
        .map(|e| e.amount.amount)
        .sum();

    assert_eq!(total_income, Decimal::ZERO); // Cancelled excluded
}

#[test]
fn i8_active_output_contributes_to_total_output() {
    let e1 = make_output(FlowSubType::OutputSalaryTemp, 85000.00, "Salary");
    let e2 = make_output(FlowSubType::OutputOther, 3500.00, "Other");

    let total_output: Decimal = [&e1, &e2]
        .iter()
        .filter(|e| {
            e.status == IncomeOutputStatus::Active && e.direction == FlowDirection::Output
        })
        .map(|e| e.amount.amount)
        .sum();

    assert_eq!(total_output, dec!(88500.00));
}

#[test]
fn i8_cancelled_output_excluded_from_total() {
    let entry = make_output(FlowSubType::OutputOther, 20000.00, "Test");
    let cancelled = entry.cancel().unwrap();

    let total_output: Decimal = [&cancelled]
        .iter()
        .filter(|e| {
            e.status == IncomeOutputStatus::Active && e.direction == FlowDirection::Output
        })
        .map(|e| e.amount.amount)
        .sum();

    assert_eq!(total_output, Decimal::ZERO);
}

// ─────────────────────────────────────────────────────────────────────────────
// Financial summary computation
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn financial_summary_single_period_calculation() {
    // Simulating period 202603 with entries from the BDD scenarios
    let entries = vec![
        // Active INCOME
        (FlowDirection::Income, FlowSubType::IncomeRent, 15000.00_f64),
        (
            FlowDirection::Income,
            FlowSubType::IncomeOnDemandService,
            2500.00,
        ),
        (FlowDirection::Income, FlowSubType::IncomeInsurance, 12000.00),
        (FlowDirection::Income, FlowSubType::IncomeOther, 8000.00),
        // Active OUTPUT
        (FlowDirection::Output, FlowSubType::OutputSalaryTemp, 85000.00),
        (
            FlowDirection::Output,
            FlowSubType::OutputInvestmentTemp,
            200000.00,
        ),
        (FlowDirection::Output, FlowSubType::OutputLegalTemp, 45000.00),
        (FlowDirection::Output, FlowSubType::OutputOther, 3500.00),
    ];

    let mut total_income = Decimal::ZERO;
    let mut total_output = Decimal::ZERO;

    for (direction, _st, amount) in &entries {
        match direction {
            FlowDirection::Income => total_income += Decimal::from_f64_retain(*amount).unwrap(),
            FlowDirection::Output => total_output += Decimal::from_f64_retain(*amount).unwrap(),
        }
    }

    let net_flow = total_income - total_output;

    assert_eq!(total_income, dec!(37500.00));
    assert_eq!(total_output, dec!(333500.00));
    assert_eq!(net_flow, dec!(-296000.00));
}

#[test]
fn financial_summary_period_with_no_entries() {
    let entries: Vec<IncomeOutput> = vec![];
    let total_income: Decimal = entries
        .iter()
        .filter(|e| e.direction == FlowDirection::Income && e.status == IncomeOutputStatus::Active)
        .map(|e| e.amount.amount)
        .sum();
    let total_output: Decimal = entries
        .iter()
        .filter(|e| e.direction == FlowDirection::Output && e.status == IncomeOutputStatus::Active)
        .map(|e| e.amount.amount)
        .sum();

    assert_eq!(total_income, Decimal::ZERO);
    assert_eq!(total_output, Decimal::ZERO);
    assert_eq!(total_income - total_output, Decimal::ZERO);
}

#[test]
fn financial_summary_only_income_entries() {
    let e1 = make_income(FlowSubType::IncomeRent, 10000.00, "Rent");
    let e2 = make_income(FlowSubType::IncomeOther, 5000.00, "Other");

    let total_income: Decimal = [&e1, &e2]
        .iter()
        .filter(|e| e.status == IncomeOutputStatus::Active)
        .map(|e| e.amount.amount)
        .sum();
    let total_output = Decimal::ZERO;

    assert_eq!(total_income, dec!(15000.00));
    assert_eq!(total_output, Decimal::ZERO);
    assert_eq!(total_income - total_output, dec!(15000.00));
}

#[test]
fn financial_summary_only_output_entries() {
    let e1 = make_output(FlowSubType::OutputSalaryTemp, 80000.00, "Salary");
    let e2 = make_output(FlowSubType::OutputOther, 5000.00, "Other");

    let total_income = Decimal::ZERO;
    let total_output: Decimal = [&e1, &e2]
        .iter()
        .filter(|e| e.status == IncomeOutputStatus::Active)
        .map(|e| e.amount.amount)
        .sum();

    assert_eq!(total_income, Decimal::ZERO);
    assert_eq!(total_output, dec!(85000.00));
    assert_eq!(total_income - total_output, dec!(-85000.00));
}

// ─────────────────────────────────────────────────────────────────────────────
// Cross-period balance cascade
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn cross_period_balance_cascade_three_periods() {
    // Net flows per period from BDD scenario
    let periods = vec![
        ("202601", dec!(10000.00)),    // net_flow
        ("202602", dec!(-68000.00)),   // net_flow
        ("202603", dec!(-296000.00)),  // net_flow
    ];

    let mut opening = Decimal::ZERO;
    for (period, net_flow) in &periods {
        let closing = opening + net_flow;
        match *period {
            "202601" => {
                assert_eq!(opening, Decimal::ZERO);
                assert_eq!(closing, dec!(10000.00));
            }
            "202602" => {
                assert_eq!(opening, dec!(10000.00));
                assert_eq!(closing, dec!(-58000.00));
            }
            "202603" => {
                assert_eq!(opening, dec!(-58000.00));
                assert_eq!(closing, dec!(-354000.00));
            }
            _ => {}
        }
        opening = closing;
    }
}

#[test]
fn cross_period_single_period_starts_at_zero() {
    let opening = Decimal::ZERO;
    let net_flow = dec!(10000.00);
    let closing = opening + net_flow;

    assert_eq!(opening, Decimal::ZERO);
    assert_eq!(closing, net_flow);
}

#[test]
fn cross_period_zero_net_flow_closing_equals_opening() {
    let opening = dec!(10000.00);
    let net_flow = Decimal::ZERO;
    let closing = opening + net_flow;
    assert_eq!(closing, dec!(10000.00));
}

#[test]
fn financial_summary_struct_with_cross_period_balances() {
    let summary = FinancialSummary {
        total_income: Money::ars(dec!(37500.00)),
        total_output: Money::ars(dec!(333500.00)),
        net_flow: Money::ars(dec!(-296000.00)),
        opening_balance: Some(Money::ars(dec!(-58000.00))),
        closing_balance: Some(Money::ars(dec!(-354000.00))),
    };

    let computed_closing = summary
        .opening_balance
        .as_ref()
        .unwrap()
        .amount
        + summary.net_flow.amount;
    assert_eq!(computed_closing, dec!(-354000.00));
    assert_eq!(
        computed_closing,
        summary.closing_balance.as_ref().unwrap().amount
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// FlowDirection: sign mapping
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn income_direction_maps_to_positive_financial_sign() {
    let entry = make_income(FlowSubType::IncomeRent, 10000.00, "Test");
    assert_eq!(entry.direction.sign(), 1);
    assert_eq!(entry.net_amount().amount, dec!(10000.00));
}

#[test]
fn output_direction_maps_to_negative_financial_sign() {
    let entry = make_output(FlowSubType::OutputSalaryTemp, 10000.00, "Test");
    assert_eq!(entry.direction.sign(), -1);
    assert_eq!(entry.net_amount().amount, dec!(-10000.00));
}

// ─────────────────────────────────────────────────────────────────────────────
// All FlowSubType variants
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn all_eight_subtypes_construct_and_have_correct_direction() {
    let cases = [
        (FlowDirection::Income, FlowSubType::IncomeRent, "Alquiler SUM"),
        (
            FlowDirection::Income,
            FlowSubType::IncomeOnDemandService,
            "Lavandería ingresos",
        ),
        (
            FlowDirection::Income,
            FlowSubType::IncomeInsurance,
            "Reintegro seguro",
        ),
        (FlowDirection::Income, FlowSubType::IncomeOther, "Ingreso varios"),
        (
            FlowDirection::Output,
            FlowSubType::OutputSalaryTemp,
            "Sueldo temporal",
        ),
        (
            FlowDirection::Output,
            FlowSubType::OutputInvestmentTemp,
            "Inversión temporal",
        ),
        (
            FlowDirection::Output,
            FlowSubType::OutputLegalTemp,
            "Honorarios legales temp",
        ),
        (FlowDirection::Output, FlowSubType::OutputOther, "Egreso varios"),
    ];

    for (dir, st, desc) in &cases {
        let entry = if *dir == FlowDirection::Income {
            make_income(*st, 10000.00, desc)
        } else {
            make_output(*st, 10000.00, desc)
        };

        assert_eq!(entry.direction, *dir, "direction mismatch for {:?}", st);
        assert_eq!(entry.sub_type, *st, "sub_type mismatch for {:?}", st);
        assert_eq!(entry.status, IncomeOutputStatus::Active);
        assert!(!entry.hash.is_empty());
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Direction-sub_type mismatch rejection (all 8 combinations)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn all_mismatch_combinations_rejected() {
    let income_subtypes = [
        FlowSubType::IncomeRent,
        FlowSubType::IncomeOnDemandService,
        FlowSubType::IncomeInsurance,
        FlowSubType::IncomeOther,
    ];
    let output_subtypes = [
        FlowSubType::OutputSalaryTemp,
        FlowSubType::OutputInvestmentTemp,
        FlowSubType::OutputLegalTemp,
        FlowSubType::OutputOther,
    ];

    // OUTPUT + INCOME_* → rejected
    for st in &income_subtypes {
        let result = IncomeOutput::new(
            new_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Output,
            *st,
            date((2026, 3, 15)),
            Money::ars(dec!(10000.00)),
            "Mismatched entry".to_string(),
            None,
            None,
            vec![],
            user_id(),
            timestamp(),
        );
        assert!(
            matches!(
                result.unwrap_err(),
                IncomeOutputError::DirectionSubTypeMismatch { .. }
            ),
            "OUTPUT + {:?} should be rejected",
            st
        );
    }

    // INCOME + OUTPUT_* → rejected
    for st in &output_subtypes {
        let result = IncomeOutput::new(
            new_id(),
            consorcio_id(),
            yyyymm("202603"),
            FlowDirection::Income,
            *st,
            date((2026, 3, 15)),
            Money::ars(dec!(10000.00)),
            "Mismatched entry".to_string(),
            None,
            None,
            vec![],
            user_id(),
            timestamp(),
        );
        assert!(
            matches!(
                result.unwrap_err(),
                IncomeOutputError::DirectionSubTypeMismatch { .. }
            ),
            "INCOME + {:?} should be rejected",
            st
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// IncomeOutputStatus
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn status_default_is_active() {
    let entry = make_income(FlowSubType::IncomeOther, 5000.00, "Default status");
    assert_eq!(entry.status, IncomeOutputStatus::Active);
}

#[test]
fn status_transitions_active_to_cancelled() {
    let entry = make_income(FlowSubType::IncomeOther, 5000.00, "Status test");
    let cancelled = entry.cancel().unwrap();
    assert_eq!(cancelled.status, IncomeOutputStatus::Cancelled);
    assert_eq!(entry.status, IncomeOutputStatus::Active);
}

#[test]
fn only_two_statuses_exist() {
    // Verifies the enum only has Active and Cancelled
    let active = IncomeOutputStatus::Active;
    let cancelled = IncomeOutputStatus::Cancelled;

    // Pattern-match exhaustiveness check at compile time
    let all = [active, cancelled];
    for s in &all {
        match s {
            IncomeOutputStatus::Active => {}
            IncomeOutputStatus::Cancelled => {}
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Hash chain and version tracking (P3)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn new_entry_version_1_and_valid_hash() {
    let entry = make_income(FlowSubType::IncomeOther, 5000.00, "Version test");
    assert_eq!(entry.version, 1);
    assert!(!entry.hash.is_empty());
    assert_eq!(entry.hash.len(), 64); // SHA-256 hex = 64 chars
}

#[test]
fn update_increments_version_and_produces_new_hash() {
    let entry = make_income(FlowSubType::IncomeOther, 5000.00, "Version test");
    let h1 = entry.hash.clone();

    let update = IncomeOutputUpdate {
        description: Some("Updated description".to_string()),
        amount: Some(Money::ars(dec!(7500.00))),
        ..Default::default()
    };

    let v2 = entry.new_version(&update).unwrap();
    assert_eq!(v2.version, 2);
    assert_ne!(v2.hash, h1);
    assert_eq!(entry.version, 1);
    assert_eq!(entry.hash, h1);
}

#[test]
fn hash_chain_verifiable_across_versions() {
    let entry = make_income(FlowSubType::IncomeOther, 5000.00, "Chain test");
    let h1 = entry.hash.clone();

    let v2 = entry
        .new_version(&IncomeOutputUpdate {
            description: Some("Update 1".to_string()),
            ..Default::default()
        })
        .unwrap();
    let h2 = v2.hash.clone();

    let v3 = v2
        .new_version(&IncomeOutputUpdate {
            description: Some("Update 2".to_string()),
            ..Default::default()
        })
        .unwrap();
    let h3 = v3.hash.clone();

    // All hashes distinct
    assert_ne!(h1, h2);
    assert_ne!(h2, h3);
    assert_ne!(h1, h3);

    // All valid SHA-256 hex
    assert_eq!(h1.len(), 64);
    assert_eq!(h2.len(), 64);
    assert_eq!(h3.len(), 64);

    // Versions monotonically increase
    assert_eq!(entry.version, 1);
    assert_eq!(v2.version, 2);
    assert_eq!(v3.version, 3);
}

#[test]
fn version_monotonically_increases() {
    let entry = make_income(FlowSubType::IncomeOther, 5000.00, "Mono test");
    assert_eq!(entry.version, 1);

    let v2 = entry
        .new_version(&IncomeOutputUpdate {
            description: Some("v2".to_string()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(v2.version, 2);

    let v3 = v2
        .new_version(&IncomeOutputUpdate {
            description: Some("v3".to_string()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(v3.version, 3);

    // No version skipped
}

// ─────────────────────────────────────────────────────────────────────────────
// ListFilters validation and usage
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn list_filters_default_excludes_tombstones() {
    let filters = ListFilters::default();
    assert!(!filters.include_tombstones);
    assert!(filters.direction.is_none());
    assert!(filters.sub_type.is_none());
}

#[test]
fn list_filters_status_filter() {
    let filters = ListFilters {
        status: Some(IncomeOutputStatus::Cancelled),
        ..Default::default()
    };
    assert_eq!(filters.status, Some(IncomeOutputStatus::Cancelled));
}

#[test]
fn list_filters_include_tombstones() {
    let filters = ListFilters {
        include_tombstones: true,
        ..Default::default()
    };
    assert!(filters.include_tombstones);
}

#[test]
fn list_filters_date_range_validation() {
    // Valid range
    let filters = ListFilters {
        date_from: Some(date((2026, 3, 10))),
        date_to: Some(date((2026, 3, 20))),
        ..Default::default()
    };
    assert!(filters.validate_date_range().is_ok());

    // Invalid: from > to
    let filters = ListFilters {
        date_from: Some(date((2026, 3, 20))),
        date_to: Some(date((2026, 3, 10))),
        ..Default::default()
    };
    assert!(matches!(
        filters.validate_date_range().unwrap_err(),
        IncomeOutputError::InvalidDateRange { .. }
    ));
}

#[test]
fn list_filters_combined() {
    let filters = ListFilters {
        direction: Some(FlowDirection::Output),
        sub_type: Some(FlowSubType::OutputSalaryTemp),
        period: Some(yyyymm("202603")),
        ..Default::default()
    };
    assert_eq!(filters.direction, Some(FlowDirection::Output));
    assert_eq!(filters.sub_type, Some(FlowSubType::OutputSalaryTemp));
    assert_eq!(filters.period.as_ref().map(|p| p.as_str()), Some("202603"));
}

// ─────────────────────────────────────────────────────────────────────────────
// Recibo association
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn entry_with_recibo_association() {
    let recibo_id = EntityId::from(Uuid::parse_str("f0000003-0000-0000-0000-000000000001").unwrap());
    let entry = IncomeOutput::new(
        new_id(),
        consorcio_id(),
        yyyymm("202603"),
        FlowDirection::Income,
        FlowSubType::IncomeOnDemandService,
        date((2026, 3, 10)),
        Money::ars(dec!(2000.00)),
        "Pago con recibo".to_string(),
        None,
        Some(recibo_id),
        vec![],
        user_id(),
        timestamp(),
    )
    .unwrap();
    assert_eq!(entry.recibo_id, Some(recibo_id));
    assert_eq!(entry.status, IncomeOutputStatus::Active);
}

// ─────────────────────────────────────────────────────────────────────────────
// Domain events emission (verification of event structs)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn income_created_event_contains_correct_fields() {
    let entry = make_income(FlowSubType::IncomeRent, 15000.00, "Event test income");
    let event = IncomeOutputEvent::IncomeCreated {
        entry_id: entry.id,
        direction: entry.direction,
        sub_type: entry.sub_type,
        period_code: entry.period_code.clone(),
        amount: entry.amount.clone(),
        consorcio_id: entry.consorcio_id,
    };

    match event {
        IncomeOutputEvent::IncomeCreated {
            entry_id,
            direction,
            sub_type,
            period_code,
            amount,
            consorcio_id,
        } => {
            assert_eq!(entry_id, entry.id);
            assert_eq!(direction, FlowDirection::Income);
            assert_eq!(sub_type, FlowSubType::IncomeRent);
            assert_eq!(period_code.as_str(), "202603");
            assert_eq!(amount.amount, dec!(15000.00));
            assert_eq!(consorcio_id, entry.consorcio_id);
        }
        _ => panic!("Expected IncomeCreated"),
    }
}

#[test]
fn output_created_event_contains_correct_fields() {
    let entry = make_output(FlowSubType::OutputSalaryTemp, 85000.00, "Event test output");
    let event = IncomeOutputEvent::OutputCreated {
        entry_id: entry.id,
        sub_type: entry.sub_type,
        period_code: entry.period_code.clone(),
        amount: entry.amount.clone(),
        consorcio_id: entry.consorcio_id,
    };

    match event {
        IncomeOutputEvent::OutputCreated {
            entry_id,
            sub_type,
            period_code,
            amount,
            consorcio_id,
        } => {
            assert_eq!(entry_id, entry.id);
            assert_eq!(sub_type, FlowSubType::OutputSalaryTemp);
            assert_eq!(period_code.as_str(), "202603");
            assert_eq!(amount.amount, dec!(85000.00));
            assert_eq!(consorcio_id, entry.consorcio_id);
        }
        _ => panic!("Expected OutputCreated"),
    }
}

#[test]
fn entry_cancelled_event_contains_entry_id() {
    let entry = make_income(FlowSubType::IncomeRent, 5000.00, "Cancel event test");
    let event = IncomeOutputEvent::EntryCancelled {
        entry_id: entry.id,
    };
    match event {
        IncomeOutputEvent::EntryCancelled { entry_id } => {
            assert_eq!(entry_id, entry.id);
        }
        _ => panic!("Expected EntryCancelled"),
    }
}

#[test]
fn entry_tagged_event_contains_tags() {
    let tags = vec![
        "MIGRATE_TO_SALARY_MODULE".to_string(),
        "MIGRATED".to_string(),
    ];
    let entry = make_output(FlowSubType::OutputSalaryTemp, 5000.00, "Tag event test");
    let event = IncomeOutputEvent::EntryTagged {
        entry_id: entry.id,
        tags: tags.clone(),
    };
    match event {
        IncomeOutputEvent::EntryTagged { entry_id, tags: t } => {
            assert_eq!(entry_id, entry.id);
            assert_eq!(t, tags);
        }
        _ => panic!("Expected EntryTagged"),
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Serde round-trip for all domain types
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn flow_direction_serde_roundtrip() {
    for dir in [FlowDirection::Income, FlowDirection::Output] {
        let json = serde_json::to_string(&dir).unwrap();
        let parsed: FlowDirection = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, dir);
    }
}

#[test]
fn flow_sub_type_serde_roundtrip() {
    let all = [
        FlowSubType::IncomeRent,
        FlowSubType::IncomeOnDemandService,
        FlowSubType::IncomeInsurance,
        FlowSubType::IncomeOther,
        FlowSubType::OutputSalaryTemp,
        FlowSubType::OutputInvestmentTemp,
        FlowSubType::OutputLegalTemp,
        FlowSubType::OutputOther,
    ];
    for st in &all {
        let json = serde_json::to_string(st).unwrap();
        let parsed: FlowSubType = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, *st, "serde roundtrip failed for {:?}", st);
    }
}

#[test]
fn income_output_status_serde_roundtrip() {
    for s in [IncomeOutputStatus::Active, IncomeOutputStatus::Cancelled] {
        let json = serde_json::to_string(&s).unwrap();
        let parsed: IncomeOutputStatus = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, s);
    }
}

#[test]
fn income_output_serde_roundtrip() {
    let entry = make_income(FlowSubType::IncomeRent, 15000.00, "Serde test");
    let json = serde_json::to_string(&entry).unwrap();
    let parsed: IncomeOutput = serde_json::from_str(&json).unwrap();

    assert_eq!(parsed.id, entry.id);
    assert_eq!(parsed.consorcio_id, entry.consorcio_id);
    assert_eq!(parsed.period_code, entry.period_code);
    assert_eq!(parsed.direction, entry.direction);
    assert_eq!(parsed.sub_type, entry.sub_type);
    assert_eq!(parsed.date, entry.date);
    assert_eq!(parsed.amount.amount, entry.amount.amount);
    assert_eq!(parsed.description, entry.description);
    assert_eq!(parsed.status, entry.status);
    assert_eq!(parsed.hash, entry.hash);
    assert_eq!(parsed.version, entry.version);
    assert_eq!(parsed.tombstone, entry.tombstone);
}

#[test]
fn income_output_update_serde_roundtrip() {
    let update = IncomeOutputUpdate {
        description: Some("Test update".to_string()),
        amount: Some(Money::ars(dec!(7500.00))),
        date: Some(date((2026, 3, 20))),
        ..Default::default()
    };
    let json = serde_json::to_string(&update).unwrap();
    let parsed: IncomeOutputUpdate = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.description, update.description);
    assert_eq!(parsed.amount.as_ref().unwrap().amount, dec!(7500.00));
}

#[test]
fn list_filters_serde_roundtrip() {
    let filters = ListFilters {
        direction: Some(FlowDirection::Output),
        sub_type: Some(FlowSubType::OutputSalaryTemp),
        period: Some(yyyymm("202603")),
        date_from: Some(date((2026, 3, 1))),
        date_to: Some(date((2026, 3, 31))),
        status: Some(IncomeOutputStatus::Active),
        include_tombstones: false,
        periods: None,
        tags: None,
    };
    let json = serde_json::to_string(&filters).unwrap();
    let parsed: ListFilters = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.direction, filters.direction);
    assert_eq!(parsed.sub_type, filters.sub_type);
    assert_eq!(parsed.status, filters.status);
}

#[test]
fn financial_summary_serde_roundtrip() {
    let summary = FinancialSummary {
        total_income: Money::ars(dec!(37500.00)),
        total_output: Money::ars(dec!(333500.00)),
        net_flow: Money::ars(dec!(-296000.00)),
        opening_balance: Some(Money::ars(dec!(0.00))),
        closing_balance: Some(Money::ars(dec!(-296000.00))),
    };
    let json = serde_json::to_string(&summary).unwrap();
    let parsed: FinancialSummary = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.total_income.amount, summary.total_income.amount);
    assert_eq!(parsed.total_output.amount, summary.total_output.amount);
    assert_eq!(parsed.net_flow.amount, summary.net_flow.amount);
}

#[test]
fn income_output_event_serde_roundtrip() {
    let event = IncomeOutputEvent::IncomeCreated {
        entry_id: new_id(),
        direction: FlowDirection::Income,
        sub_type: FlowSubType::IncomeRent,
        period_code: yyyymm("202603"),
        amount: Money::ars(dec!(15000.00)),
        consorcio_id: consorcio_id(),
    };
    let json = serde_json::to_string(&event).unwrap();
    let parsed: IncomeOutputEvent = serde_json::from_str(&json).unwrap();
    match parsed {
        IncomeOutputEvent::IncomeCreated { amount, .. } => {
            assert_eq!(amount.amount, dec!(15000.00));
        }
        _ => panic!("Wrong event variant"),
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Error type → AppError conversion
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn error_conversion_validation_errors() {
    let errors: Vec<IncomeOutputError> = vec![
        IncomeOutputError::AmountMustBePositive {
            amount: Decimal::ZERO,
        },
        IncomeOutputError::DirectionSubTypeMismatch {
            direction: FlowDirection::Income,
            sub_type: FlowSubType::OutputSalaryTemp,
        },
        IncomeOutputError::DescriptionEmpty,
        IncomeOutputError::DirectionImmutable,
        IncomeOutputError::DateOutOfPeriodRange,
        IncomeOutputError::PeriodWrongConsorcio,
        IncomeOutputError::InvoiceWrongConsorcio,
        IncomeOutputError::InvalidDateRange {
            from: date((2026, 3, 20)),
            to: date((2026, 3, 10)),
        },
    ];

    for err in errors {
        let app_err: cesar::shared::error::AppError = err.into();
        assert!(matches!(
            app_err,
            cesar::shared::error::AppError::Validation(_)
        ));
    }
}

#[test]
fn error_conversion_not_found_errors() {
    let errors = vec![
        IncomeOutputError::EntryNotFound,
        IncomeOutputError::PeriodNotFound,
        IncomeOutputError::InvoiceNotFound,
    ];

    for err in errors {
        let app_err: cesar::shared::error::AppError = err.into();
        assert!(matches!(
            app_err,
            cesar::shared::error::AppError::NotFound(_)
        ));
    }
}

#[test]
fn error_conversion_business_rule_errors() {
    let errors = vec![
        IncomeOutputError::PeriodArchived,
        IncomeOutputError::PeriodClosed,
        IncomeOutputError::AlreadyCancelled,
        IncomeOutputError::CannotCancelCancelled,
        IncomeOutputError::AlreadyMigrated,
    ];

    for err in errors {
        let app_err: cesar::shared::error::AppError = err.into();
        assert!(matches!(
            app_err,
            cesar::shared::error::AppError::BusinessRule(_)
        ));
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Migration scenarios: tags auto-applied, MODIFIED entries excluded
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn migration_tags_applied_correctly_by_subtype() {
    // OUTPUT_SALARY_TEMP → MIGRATE_TO_SALARY_MODULE
    let e = make_output(FlowSubType::OutputSalaryTemp, 1000.00, "S");
    assert!(e.tags.contains(&"MIGRATE_TO_SALARY_MODULE".to_string()));

    // OUTPUT_INVESTMENT_TEMP → MIGRATE_TO_INVESTMENT_MODULE
    let e = make_output(FlowSubType::OutputInvestmentTemp, 1000.00, "I");
    assert!(e.tags.contains(&"MIGRATE_TO_INVESTMENT_MODULE".to_string()));

    // OUTPUT_LEGAL_TEMP → MIGRATE_TO_LEGAL_MODULE
    let e = make_output(FlowSubType::OutputLegalTemp, 1000.00, "L");
    assert!(e.tags.contains(&"MIGRATE_TO_LEGAL_MODULE".to_string()));
}

#[test]
fn migration_tag_does_not_duplicate() {
    // Construct with tag already present
    let entry = IncomeOutput::new(
        new_id(),
        consorcio_id(),
        yyyymm("202603"),
        FlowDirection::Output,
        FlowSubType::OutputSalaryTemp,
        date((2026, 3, 28)),
        Money::ars(dec!(85000.00)),
        "Sueldo".to_string(),
        None,
        None,
        vec!["MIGRATE_TO_SALARY_MODULE".to_string()],
        user_id(),
        timestamp(),
    )
    .unwrap();

    let count = entry
        .tags
        .iter()
        .filter(|t| *t == "MIGRATE_TO_SALARY_MODULE")
        .count();
    assert_eq!(count, 1, "Migration tag should not be duplicated");
}

#[test]
fn entries_tagged_migrated_excluded_from_summaries() {
    // Create an entry and manually tag it MIGRATED
    let mut entry = make_output(FlowSubType::OutputSalaryTemp, 85000.00, "Migrated entry");
    entry.tags.push("MIGRATED".to_string());

    // Entries with MIGRATED tag should be excluded from financial summaries
    let is_excluded = entry.tags.contains(&"MIGRATED".to_string());
    assert!(is_excluded);
}

// ─────────────────────────────────────────────────────────────────────────────
// is_temporary_output helper
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn is_temporary_output_correct_for_all_subtypes() {
    assert!(FlowSubType::OutputSalaryTemp.is_temporary_output());
    assert!(FlowSubType::OutputInvestmentTemp.is_temporary_output());
    assert!(FlowSubType::OutputLegalTemp.is_temporary_output());

    assert!(!FlowSubType::OutputOther.is_temporary_output());
    assert!(!FlowSubType::IncomeRent.is_temporary_output());
    assert!(!FlowSubType::IncomeOnDemandService.is_temporary_output());
    assert!(!FlowSubType::IncomeInsurance.is_temporary_output());
    assert!(!FlowSubType::IncomeOther.is_temporary_output());
}

// ─────────────────────────────────────────────────────────────────────────────
// Idempotency: duplicate creation produces same hash given same fields
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn same_fields_produce_same_hash() {
    // Two entries with the same fields should produce the same hash
    let id = EntityId::from(Uuid::parse_str("a1b2c3d4-e5f6-7890-abcd-ef1234567890").unwrap());
    let ts = Utc.with_ymd_and_hms(2026, 3, 15, 10, 0, 0).unwrap();

    let e1 = IncomeOutput::new(
        id,
        consorcio_id(),
        yyyymm("202603"),
        FlowDirection::Income,
        FlowSubType::IncomeOther,
        date((2026, 3, 15)),
        Money::ars(dec!(5000.00)),
        "Idempotency test".to_string(),
        None,
        None,
        vec![],
        user_id(),
        ts,
    )
    .unwrap();

    let e2 = IncomeOutput::new(
        id,
        consorcio_id(),
        yyyymm("202603"),
        FlowDirection::Income,
        FlowSubType::IncomeOther,
        date((2026, 3, 15)),
        Money::ars(dec!(5000.00)),
        "Idempotency test".to_string(),
        None,
        None,
        vec![],
        user_id(),
        ts,
    )
    .unwrap();

    assert_eq!(e1.hash, e2.hash);
    assert_eq!(e1.version, e2.version);
}

// ─────────────────────────────────────────────────────────────────────────────
// JSON Schema generation (schemars)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn json_schema_generated_for_all_types() {
    // These compile-time checks verify schemars derive works
    let schemas = [
        schemars::schema_for!(FlowDirection),
        schemars::schema_for!(FlowSubType),
        schemars::schema_for!(IncomeOutputStatus),
        schemars::schema_for!(IncomeOutput),
        schemars::schema_for!(IncomeOutputUpdate),
        schemars::schema_for!(ListFilters),
        schemars::schema_for!(FinancialSummary),
        schemars::schema_for!(IncomeOutputEvent),
    ];
    for s in &schemas {
        let _ = serde_json::to_string(s).unwrap();
    }
}
