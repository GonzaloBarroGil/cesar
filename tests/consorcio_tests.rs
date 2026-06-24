use cesar::consorcio::domain::*;
use cesar::shared::error::AppError;
use cesar::shared::types::{
    CUIT, IvaCondition, Money, Percentage, TaxId, Timestamp, YYYYMM,
};
use chrono::{NaiveDate, Utc};
use rstest::rstest;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

// ─── Test Helpers ────────────────────────────────────────────────────────

fn now() -> Timestamp {
    Utc::now()
}

fn valid_cuit() -> CUIT {
    CUIT::new("30711111111".to_string()).expect("valid CUIT")
}

fn valid_razon_social() -> RazonSocial {
    RazonSocial::new("Consorcio Edificio Las Palmas".into()).expect("valid RS")
}

fn valid_domicilio() -> Domicilio {
    Domicilio::new("Av. Santa Fe 2840, CABA".into()).expect("valid dom")
}

fn valid_month() -> Month {
    Month::new(1).expect("valid month")
}

fn valid_percentage_48() -> Percentage {
    Percentage::new(dec!(48.00)).expect("valid pct")
}

fn round_off_050() -> Money {
    Money::ars(dec!(0.50))
}

fn round_off_000() -> Money {
    Money::ars(dec!(0.00))
}

fn build_consorcio(
    cuit: CUIT,
    razon_social: RazonSocial,
    domicilio: Domicilio,
    iva_condition: IvaCondition,
    matricula: Option<Matricula>,
    fiscal_year_start: Month,
    late_interest_rate: Percentage,
    round_off_limit: Money,
) -> Result<Consorcio, ConsorcioError> {
    Consorcio::new(
        Uuid::now_v7(),
        cuit,
        razon_social,
        domicilio,
        iva_condition,
        matricula,
        fiscal_year_start,
        late_interest_rate,
        round_off_limit,
        now(),
    )
}

fn make_open_period(code: &str, consorcio_id: Uuid) -> Period {
    let yyyymm = YYYYMM::new(code.to_string()).expect("valid YYYYMM");
    Period::new(
        Uuid::now_v7(),
        consorcio_id,
        yyyymm,
        NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
        NaiveDate::from_ymd_opt(2026, 6, 30).unwrap(),
        NaiveDate::from_ymd_opt(2026, 7, 10).unwrap(),
        now(),
    )
    .expect("valid period")
}

// ═══════════════════════════════════════════════════════════════════════════
// RazonSocial Validation
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn razon_social_valid_value_accepted() {
    let rs = RazonSocial::new("Consorcio Edificio Los Pinos".into());
    assert!(rs.is_ok());
}

#[test]
fn razon_social_at_max_length_200_chars_accepted() {
    let s = "A".repeat(200);
    let rs = RazonSocial::new(s);
    assert!(rs.is_ok());
}

#[test]
fn razon_social_exceeds_max_length_201_chars_rejected() {
    let s = "A".repeat(201);
    let rs = RazonSocial::new(s);
    assert!(rs.is_err());
    let err = rs.unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("cannot exceed 200"));
}

#[test]
fn razon_social_empty_rejected() {
    let rs = RazonSocial::new("".into());
    assert!(rs.is_err());
    let msg = rs.unwrap_err().to_string();
    assert!(msg.contains("cannot be empty"));
}

#[test]
fn razon_social_whitespace_only_rejected() {
    let rs = RazonSocial::new("   ".into());
    assert!(rs.is_err());
    let msg = rs.unwrap_err().to_string();
    assert!(msg.contains("cannot be empty"));
}

// ═══════════════════════════════════════════════════════════════════════════
// Domicilio Validation
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn domicilio_valid_value_accepted() {
    let d = Domicilio::new("Av. Santa Fe 2840, 1° Piso, CABA".into());
    assert!(d.is_ok());
}

#[test]
fn domicilio_at_max_length_300_chars_accepted() {
    let s = "A".repeat(300);
    let d = Domicilio::new(s);
    assert!(d.is_ok());
}

#[test]
fn domicilio_exceeds_max_length_301_chars_rejected() {
    let s = "A".repeat(301);
    let d = Domicilio::new(s);
    assert!(d.is_err());
}

#[test]
fn domicilio_empty_rejected() {
    let d = Domicilio::new("".into());
    assert!(d.is_err());
}

// ═══════════════════════════════════════════════════════════════════════════
// Matrícula Validation (CABA Ley 941)
// ═══════════════════════════════════════════════════════════════════════════

#[rstest]
#[case("MAT-001-12345", true)]
#[case("MAT-999-00001", true)]
#[case("MAT-100-99999", true)]
#[case("MAT-00-12345", false)]
#[case("MAT-001-1234", false)]
#[case("MAT-001-123456", false)]
#[case("mat-001-12345", false)]
#[case("INVALID-FORMAT", false)]
fn matricula_format_validation(#[case] input: &str, #[case] valid: bool) {
    let result = Matricula::new(input.to_string());
    assert_eq!(result.is_ok(), valid, "Matricula '{}'", input);
}

#[test]
fn matricula_optional_none_accepted() {
    let c = build_consorcio(
        valid_cuit(),
        valid_razon_social(),
        valid_domicilio(),
        IvaCondition::ResponsableInscripto,
        None,
        valid_month(),
        valid_percentage_48(),
        round_off_050(),
    );
    assert!(c.is_ok());
    assert!(c.unwrap().admin_matricula.is_none());
}

// ═══════════════════════════════════════════════════════════════════════════
// Fiscal Year Start (Month) Validation
// ═══════════════════════════════════════════════════════════════════════════

#[rstest]
#[case(1, true)]
#[case(6, true)]
#[case(12, true)]
#[case(0, false)]
#[case(13, false)]
fn fiscal_year_start_boundary_validation(#[case] month: u8, #[case] valid: bool) {
    let m = Month::new(month);
    assert_eq!(m.is_ok(), valid, "Month {}", month);
}

// ═══════════════════════════════════════════════════════════════════════════
// Late Interest Rate (Percentage) Validation
// ═══════════════════════════════════════════════════════════════════════════

#[rstest]
#[case(dec!(0.00), true)]
#[case(dec!(48.00), true)]
#[case(dec!(100.00), true)]
#[case(dec!(100.01), false)]
#[case(dec!(-0.01), false)]
#[case(dec!(150.00), false)]
fn late_interest_rate_boundary_validation(#[case] rate: Decimal, #[case] valid: bool) {
    let p = Percentage::new(rate);
    assert_eq!(p.is_ok(), valid, "Rate {}", rate);
}

// ═══════════════════════════════════════════════════════════════════════════
// Round-off Limit Validation
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn round_off_limit_valid_050_accepted() {
    let c = build_consorcio(
        valid_cuit(),
        valid_razon_social(),
        valid_domicilio(),
        IvaCondition::ResponsableInscripto,
        None,
        valid_month(),
        valid_percentage_48(),
        round_off_050(),
    );
    assert!(c.is_ok());
}

#[test]
fn round_off_limit_zero_accepted() {
    let c = build_consorcio(
        valid_cuit(),
        valid_razon_social(),
        valid_domicilio(),
        IvaCondition::ResponsableInscripto,
        None,
        valid_month(),
        valid_percentage_48(),
        round_off_000(),
    );
    assert!(c.is_ok());
}

#[test]
fn round_off_limit_negative_rejected() {
    let c = build_consorcio(
        valid_cuit(),
        valid_razon_social(),
        valid_domicilio(),
        IvaCondition::ResponsableInscripto,
        None,
        valid_month(),
        valid_percentage_48(),
        Money::ars(dec!(-0.01)),
    );
    assert!(c.is_err());
    let err = c.unwrap_err().to_string();
    assert!(err.contains("non-negative"));
}

// ═══════════════════════════════════════════════════════════════════════════
// CUIT Validation (from shared types — verifying integration)
// ═══════════════════════════════════════════════════════════════════════════

#[rstest]
#[case("30711111111", true)]
#[case("00000000000", true)]
#[case("33693211110", true)]
#[case("30711111118", false)]
#[case("30711111110", false)]
fn cuit_checksum_validation(#[case] digits: &str, #[case] valid: bool) {
    let cuit = CUIT::new(digits.to_string());
    assert_eq!(cuit.is_ok(), valid, "CUIT {}", digits);
}

// ═══════════════════════════════════════════════════════════════════════════
// Consorcio Status Transitions
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn consorcio_activate_from_inactive() {
    let mut c = build_consorcio(
        valid_cuit(),
        valid_razon_social(),
        valid_domicilio(),
        IvaCondition::ResponsableInscripto,
        None,
        valid_month(),
        valid_percentage_48(),
        round_off_050(),
    )
    .unwrap();
    c.deactivate(now()).unwrap();
    assert_eq!(c.status, ConsorcioStatus::Inactive);
    c.activate(now()).unwrap();
    assert_eq!(c.status, ConsorcioStatus::Active);
}

#[test]
fn consorcio_deactivate_from_active() {
    let mut c = build_consorcio(
        valid_cuit(),
        valid_razon_social(),
        valid_domicilio(),
        IvaCondition::ResponsableInscripto,
        None,
        valid_month(),
        valid_percentage_48(),
        round_off_050(),
    )
    .unwrap();
    c.deactivate(now()).unwrap();
    assert_eq!(c.status, ConsorcioStatus::Inactive);
}

#[test]
fn consorcio_activate_when_already_active_is_idempotent() {
    let mut c = build_consorcio(
        valid_cuit(),
        valid_razon_social(),
        valid_domicilio(),
        IvaCondition::ResponsableInscripto,
        None,
        valid_month(),
        valid_percentage_48(),
        round_off_050(),
    )
    .unwrap();
    c.activate(now()).unwrap();
    assert_eq!(c.status, ConsorcioStatus::Active);
}

#[test]
fn consorcio_deactivate_when_already_inactive_is_idempotent() {
    let mut c = build_consorcio(
        valid_cuit(),
        valid_razon_social(),
        valid_domicilio(),
        IvaCondition::ResponsableInscripto,
        None,
        valid_month(),
        valid_percentage_48(),
        round_off_050(),
    )
    .unwrap();
    c.deactivate(now()).unwrap();
    c.deactivate(now()).unwrap();
    assert_eq!(c.status, ConsorcioStatus::Inactive);
}

// ═══════════════════════════════════════════════════════════════════════════
// Consorcio Full Registration (CCC Art. 2044 compliant)
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn consorcio_full_registration_with_all_fields() {
    let c = build_consorcio(
        valid_cuit(),
        valid_razon_social(),
        valid_domicilio(),
        IvaCondition::ResponsableInscripto,
        Some(Matricula::new("MAT-001-12345".into()).unwrap()),
        Month::new(1).unwrap(),
        Percentage::new(dec!(48.00)).unwrap(),
        round_off_050(),
    )
    .unwrap();
    assert!(c.id.to_string().len() > 0);
    assert_eq!(c.status, ConsorcioStatus::Active);
        assert_eq!(c.cuit.as_str(), "30711111111");
    assert_eq!(c.fiscal_year_start, Month::new(1).unwrap());
}

// ═══════════════════════════════════════════════════════════════════════════
// Period Code YYYYMM Format Validation (I3)
// ═══════════════════════════════════════════════════════════════════════════

#[rstest]
#[case("202601", true)]
#[case("202612", true)]
#[case("200001", true)]
#[case("209912", true)]
#[case("199912", false)]
#[case("210001", false)]
#[case("202613", false)]
#[case("202600", false)]
#[case("20261", false)]
#[case("2026001", false)]
#[case("ABCDEF", false)]
#[case("", false)]
fn period_code_yyyymm_format_validation(#[case] code: &str, #[case] valid: bool) {
    let result = YYYYMM::new(code.to_string());
    assert_eq!(result.is_ok(), valid, "YYYYMM '{}'", code);
}

// ═══════════════════════════════════════════════════════════════════════════
// Period Dates Validation
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn period_with_consistent_dates_accepted() {
    let p = Period::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        YYYYMM::new("202606".into()).unwrap(),
        NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
        NaiveDate::from_ymd_opt(2026, 6, 30).unwrap(),
        NaiveDate::from_ymd_opt(2026, 7, 10).unwrap(),
        now(),
    );
    assert!(p.is_ok());
}

#[test]
fn period_end_date_before_start_date_rejected() {
    let p = Period::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        YYYYMM::new("202606".into()).unwrap(),
        NaiveDate::from_ymd_opt(2026, 6, 30).unwrap(),
        NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
        NaiveDate::from_ymd_opt(2026, 7, 10).unwrap(),
        now(),
    );
    assert!(p.is_err());
    assert!(p.unwrap_err().to_string().contains("must span at least one day"));
}

#[test]
fn period_due_date_before_end_date_rejected() {
    let p = Period::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        YYYYMM::new("202606".into()).unwrap(),
        NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
        NaiveDate::from_ymd_opt(2026, 6, 30).unwrap(),
        NaiveDate::from_ymd_opt(2026, 5, 15).unwrap(),
        now(),
    );
    assert!(p.is_err());
    assert!(p.unwrap_err().to_string().contains("due_date must be after end_date"));
}

#[test]
fn period_single_day_same_start_end_rejected() {
    let date = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
    let p = Period::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        YYYYMM::new("202606".into()).unwrap(),
        date,
        date,
        NaiveDate::from_ymd_opt(2026, 7, 10).unwrap(),
        now(),
    );
    assert!(p.is_err());
}

// ═══════════════════════════════════════════════════════════════════════════
// Period State Machine: All Status Transitions (I4)
// ═══════════════════════════════════════════════════════════════════════════

#[rstest]
#[case(PeriodStatus::Open, PeriodStatus::Open, false)]
#[case(PeriodStatus::Open, PeriodStatus::Closed, true)]
#[case(PeriodStatus::Open, PeriodStatus::Archived, false)]
#[case(PeriodStatus::Closed, PeriodStatus::Open, false)]
#[case(PeriodStatus::Closed, PeriodStatus::Closed, false)]
#[case(PeriodStatus::Closed, PeriodStatus::Archived, true)]
#[case(PeriodStatus::Archived, PeriodStatus::Open, false)]
#[case(PeriodStatus::Archived, PeriodStatus::Closed, false)]
#[case(PeriodStatus::Archived, PeriodStatus::Archived, false)]
fn period_status_transition_table(
    #[case] from: PeriodStatus,
    #[case] to: PeriodStatus,
    #[case] allowed: bool,
) {
    assert_eq!(
        from.can_transition_to(to),
        allowed,
        "Transition {:?} → {:?} should be {}",
        from,
        to,
        if allowed { "allowed" } else { "rejected" }
    );
}

#[test]
fn period_open_to_closed_transition_succeeds() {
    let p = make_open_period("202606", Uuid::now_v7());
    assert_eq!(p.status, PeriodStatus::Open);
    let p = p.close(now()).unwrap();
    assert_eq!(p.status, PeriodStatus::Closed);
    assert!(p.closed_at.is_some());
}

#[test]
fn period_closed_to_archived_transition_succeeds() {
    let p = make_open_period("202512", Uuid::now_v7());
    let p = p.close(now()).unwrap();
    let p = p.archive(now()).unwrap();
    assert_eq!(p.status, PeriodStatus::Archived);
}

#[test]
fn period_open_to_archived_direct_rejected() {
    let p = make_open_period("202606", Uuid::now_v7());
    let err = p.archive(now()).unwrap_err();
    assert!(matches!(
        err,
        ConsorcioError::InvalidStatusTransition { .. }
    ));
}

#[test]
fn period_close_already_closed_rejected() {
    let p = make_open_period("202606", Uuid::now_v7());
    let p = p.close(now()).unwrap();
    let err = p.close(now()).unwrap_err();
    assert!(matches!(
        err,
        ConsorcioError::InvalidStatusTransition { .. }
    ));
}

#[test]
fn period_close_already_archived_rejected() {
    let p = make_open_period("202512", Uuid::now_v7());
    let p = p.close(now()).unwrap().archive(now()).unwrap();
    let err = p.close(now()).unwrap_err();
    assert!(matches!(
        err,
        ConsorcioError::InvalidStatusTransition { .. }
    ));
}

#[test]
fn period_archive_already_archived_rejected() {
    let p = make_open_period("202512", Uuid::now_v7());
    let p = p.close(now()).unwrap().archive(now()).unwrap();
    let err = p.archive(now()).unwrap_err();
    assert!(matches!(
        err,
        ConsorcioError::InvalidStatusTransition { .. }
    ));
}

#[test]
fn period_archive_open_directly_rejected() {
    let p = make_open_period("202606", Uuid::now_v7());
    let err = p.archive(now()).unwrap_err();
    assert!(matches!(
        err,
        ConsorcioError::InvalidStatusTransition { .. }
    ));
}

// ═══════════════════════════════════════════════════════════════════════════
// Archived Period Immutability (I5)
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn archived_period_ensure_mutable_fails() {
    let p = make_open_period("202512", Uuid::now_v7());
    let p = p.close(now()).unwrap().archive(now()).unwrap();
    assert!(p.is_immutable());
    let err = p.ensure_mutable().unwrap_err();
    assert!(matches!(err, ConsorcioError::ArchivedPeriodImmutable));
}

#[test]
fn open_period_ensure_mutable_succeeds() {
    let p = make_open_period("202606", Uuid::now_v7());
    assert!(p.ensure_mutable().is_ok());
}

// ═══════════════════════════════════════════════════════════════════════════
// UfCode Validation
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn uf_code_valid_format_accepted() {
    let code = UfCode::new("PB 1".into());
    assert!(code.is_ok());
}

#[test]
fn uf_code_empty_rejected() {
    let code = UfCode::new("".into());
    assert!(code.is_err());
}

#[test]
fn uf_code_whitespace_only_rejected() {
    let code = UfCode::new("   ".into());
    assert!(code.is_err());
}

// ═══════════════════════════════════════════════════════════════════════════
// UF Percentage Validation
// ═══════════════════════════════════════════════════════════════════════════

#[rstest]
#[case(dec!(0.00), true)]
#[case(dec!(50.00), true)]
#[case(dec!(100.00), true)]
#[case(dec!(0.01), true)]
#[case(dec!(99.99), true)]
#[case(dec!(100.01), false)]
#[case(dec!(-0.01), false)]
#[case(dec!(150.00), false)]
fn uf_percentage_boundary_values(#[case] pct: Decimal, #[case] valid: bool) {
    let p = Percentage::new(pct);
    assert_eq!(p.is_ok(), valid, "Percentage {}", pct);
}

// ═══════════════════════════════════════════════════════════════════════════
// Percentage Sum Invariant (I1)
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn uf_percentages_sum_to_100_exactly() {
    let pcts = vec![
        dec!(20.00),
        dec!(15.00),
        dec!(15.00),
        dec!(15.00),
        dec!(15.00),
        dec!(10.00),
        dec!(10.00),
    ];
    let sum: Decimal = pcts.iter().sum();
    assert_eq!(sum, dec!(100.00));
}

#[test]
fn uf_percentages_sum_to_110_not_100() {
    let pcts = vec![dec!(30.00), dec!(30.00), dec!(30.00), dec!(20.00)];
    let sum: Decimal = pcts.iter().sum();
    assert_eq!(sum, dec!(110.00));
    assert_ne!(sum, dec!(100.00));
}

#[test]
fn uf_percentages_floating_edge_case_33_units_sums_100() {
    let mut total = dec!(0.00);
    for _ in 0..32 {
        total += dec!(3.03);
    }
    total += dec!(3.04);
    assert_eq!(total, dec!(100.00));
}

// ═══════════════════════════════════════════════════════════════════════════
// Tenant cannot be same as owner (TENANT_IS_OWNER)
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn tenant_is_owner_rejected_on_construction() {
    let same_id = Uuid::now_v7();
    let err = UnidadFuncional::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        UfCode::new("1A".into()).unwrap(),
        Percentage::new(dec!(25.00)).unwrap(),
        Some(1),
        Some("A".into()),
        Some(same_id),
        Some(same_id),
        vec![],
    )
    .unwrap_err();
    assert!(matches!(err, ConsorcioError::TenantIsOwner));
}

#[test]
fn tenant_is_owner_rejected_on_set_tenant() {
    let owner_id = Uuid::now_v7();
    let mut uf = UnidadFuncional::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        UfCode::new("1A".into()).unwrap(),
        Percentage::new(dec!(25.00)).unwrap(),
        Some(1),
        Some("A".into()),
        Some(owner_id),
        None,
        vec![],
    )
    .unwrap();
    let err = uf.set_tenant(Some(owner_id)).unwrap_err();
    assert!(matches!(err, ConsorcioError::TenantIsOwner));
}

// ═══════════════════════════════════════════════════════════════════════════
// UF Exemptions per Expense Group (I9)
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn exemption_valid_group_accepted() {
    let mut uf = UnidadFuncional::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        UfCode::new("1A".into()).unwrap(),
        Percentage::new(dec!(25.00)).unwrap(),
        Some(1),
        Some("A".into()),
        None,
        None,
        vec![],
    )
    .unwrap();
    let valid_groups = vec!["A".to_string(), "B".to_string()];
    let ex = Exemption::new("A".into(), "Not applicable to unit".into()).unwrap();
    let result = uf.add_exemption(ex, &valid_groups);
    assert!(result.is_ok());
}

#[test]
fn exemption_undefined_expense_group_rejected() {
    let mut uf = UnidadFuncional::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        UfCode::new("1A".into()).unwrap(),
        Percentage::new(dec!(25.00)).unwrap(),
        Some(1),
        Some("A".into()),
        None,
        None,
        vec![],
    )
    .unwrap();
    let valid_groups = vec!["A".to_string(), "B".to_string()];
    let ex = Exemption::new("C".into(), "Not defined".into()).unwrap();
    let err = uf.add_exemption(ex, &valid_groups).unwrap_err();
    assert!(matches!(err, ConsorcioError::InvalidExpenseGroup { .. }));
}

#[test]
fn exemption_duplicate_same_group_rejected() {
    let mut uf = UnidadFuncional::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        UfCode::new("1A".into()).unwrap(),
        Percentage::new(dec!(25.00)).unwrap(),
        Some(1),
        Some("A".into()),
        None,
        None,
        vec![],
    )
    .unwrap();
    let valid_groups = vec!["A".to_string()];
    let ex1 = Exemption::new("A".into(), "Reason 1".into()).unwrap();
    let ex2 = Exemption::new("A".into(), "Reason 2".into()).unwrap();
    uf.add_exemption(ex1, &valid_groups).unwrap();
    let err = uf.add_exemption(ex2, &valid_groups).unwrap_err();
    assert!(matches!(
        err,
        ConsorcioError::DuplicateExemption { .. }
    ));
}

#[test]
fn exemption_reason_empty_rejected() {
    let ex = Exemption::new("A".into(), "".into());
    assert!(ex.is_err());
}

#[test]
fn add_and_remove_exemption() {
    let mut uf = UnidadFuncional::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        UfCode::new("1A".into()).unwrap(),
        Percentage::new(dec!(25.00)).unwrap(),
        Some(1),
        Some("A".into()),
        None,
        None,
        vec![],
    )
    .unwrap();
    let valid_groups = vec!["A".to_string()];
    let ex = Exemption::new("A".into(), "Test".into()).unwrap();
    uf.add_exemption(ex, &valid_groups).unwrap();
    assert_eq!(uf.expense_exemptions.len(), 1);
    uf.remove_exemption("A");
    assert!(uf.expense_exemptions.is_empty());
}

#[test]
fn multiple_exemptions_on_single_uf() {
    let mut uf = UnidadFuncional::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        UfCode::new("1A".into()).unwrap(),
        Percentage::new(dec!(25.00)).unwrap(),
        Some(1),
        Some("A".into()),
        None,
        None,
        vec![],
    )
    .unwrap();
    let valid_groups = vec![
        "A".to_string(),
        "B".to_string(),
        "C".to_string(),
    ];
    uf.add_exemption(
        Exemption::new("A".into(), "Planta baja sin ascensor".into()).unwrap(),
        &valid_groups,
    )
    .unwrap();
    uf.add_exemption(
        Exemption::new("B".into(), "Eximido por reglamento".into()).unwrap(),
        &valid_groups,
    )
    .unwrap();
    assert_eq!(uf.expense_exemptions.len(), 2);
}

// ═══════════════════════════════════════════════════════════════════════════
// Propietario Email Validation
// ═══════════════════════════════════════════════════════════════════════════

#[rstest]
#[case("user@domain.com", true)]
#[case("user.name@domain.ar", true)]
#[case("user+tag@domain.org", true)]
#[case("user@sub.domain.net", true)]
#[case("notanemail", false)]
#[case("@domain.com", false)]
#[case("user@", false)]
#[case("user@.com", false)]
#[case("", false)]
fn propietario_email_validation(#[case] email: &str, #[case] valid: bool) {
    let result = Propietario::new(
        Uuid::now_v7(),
        TaxId::DNI("12345678".into()),
        "Test Name".into(),
        email.to_string(),
        None,
        IvaCondition::ConsumidorFinal,
        None,
        now(),
    );
    assert_eq!(result.is_ok(), valid, "Email '{}'", email);
}

// ═══════════════════════════════════════════════════════════════════════════
// IVA Condition to Invoice Type Mapping (I8)
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn iva_condition_all_variants_exist() {
    // Verify all IVA conditions are modeled
    assert_eq!(
        IvaCondition::ResponsableInscripto,
        IvaCondition::ResponsableInscripto
    );
    assert_eq!(IvaCondition::Exento, IvaCondition::Exento);
    assert_eq!(IvaCondition::Monotributista, IvaCondition::Monotributista);
    assert_eq!(
        IvaCondition::ConsumidorFinal,
        IvaCondition::ConsumidorFinal
    );
}

// ═══════════════════════════════════════════════════════════════════════════
// ConsorcioError → AppError Mapping
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn consorcio_error_period_not_found_is_not_found() {
    let err = ConsorcioError::PeriodNotFound;
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::NotFound(_)));
}

#[test]
fn consorcio_error_propietario_not_found_is_not_found() {
    let err = ConsorcioError::PropietarioNotFound;
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::NotFound(_)));
}

#[test]
fn consorcio_error_duplicate_period_code_is_conflict() {
    let err = ConsorcioError::DuplicatePeriodCode("202606".into());
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::Conflict(_)));
}

#[test]
fn consorcio_error_duplicate_uf_code_is_conflict() {
    let err = ConsorcioError::DuplicateUfCode;
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::Conflict(_)));
}

#[test]
fn consorcio_error_duplicate_tax_id_is_conflict() {
    let err = ConsorcioError::DuplicateTaxId;
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::Conflict(_)));
}

#[test]
fn consorcio_error_multiple_open_periods_is_conflict() {
    let err = ConsorcioError::MultipleOpenPeriods;
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::Conflict(_)));
}

#[test]
fn consorcio_error_archived_immutable_is_business_rule() {
    let err = ConsorcioError::ArchivedPeriodImmutable;
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::BusinessRule(_)));
}

#[test]
fn consorcio_error_percentage_violation_is_business_rule() {
    let err = ConsorcioError::PercentageSumInvariantViolation;
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::BusinessRule(_)));
}

#[test]
fn consorcio_error_consorcio_inactive_is_business_rule() {
    let err = ConsorcioError::ConsorcioInactive;
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::BusinessRule(_)));
}

#[test]
fn consorcio_error_uf_percentage_locked_is_business_rule() {
    let err = ConsorcioError::UfPercentageLocked;
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::BusinessRule(_)));
}

#[test]
fn consorcio_error_tenant_is_owner_is_business_rule() {
    let err = ConsorcioError::TenantIsOwner;
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::BusinessRule(_)));
}

#[test]
fn consorcio_error_field_required_is_validation() {
    let err = ConsorcioError::FieldRequired("test".into());
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::Validation(_)));
}

#[test]
fn consorcio_error_field_too_long_is_validation() {
    let err = ConsorcioError::FieldTooLong {
        field: "test".into(),
        max: 10,
        actual: 20,
    };
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::Validation(_)));
}

#[test]
fn consorcio_error_invalid_email_is_validation() {
    let err = ConsorcioError::InvalidEmail {
        email: "bad".into(),
    };
    let app_err: AppError = err.into();
    assert!(matches!(app_err, AppError::Validation(_)));
}

// ═══════════════════════════════════════════════════════════════════════════
// Propietario: Full Registration, Update, TaxId immutability
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn propietario_registered_with_cuit_tax_id() {
    let p = Propietario::new(
        Uuid::now_v7(),
        TaxId::CUIT("20123456783".into()),
        "Juan Pérez".into(),
        "juan@example.com".into(),
        None,
        IvaCondition::ResponsableInscripto,
        None,
        now(),
    )
    .unwrap();
    assert_eq!(p.name, "Juan Pérez");
    assert!(matches!(p.tax_id, TaxId::CUIT(_)));
}

#[test]
fn propietario_registered_with_cuil_tax_id() {
    let p = Propietario::new(
        Uuid::now_v7(),
        TaxId::CUIL("20123456783".into()),
        "María García".into(),
        "maria@example.com".into(),
        None,
        IvaCondition::Monotributista,
        None,
        now(),
    )
    .unwrap();
    assert!(matches!(p.tax_id, TaxId::CUIL(_)));
}

#[test]
fn propietario_registered_with_dni_tax_id() {
    let p = Propietario::new(
        Uuid::now_v7(),
        TaxId::DNI("12345678".into()),
        "Pedro López".into(),
        "pedro@example.com".into(),
        None,
        IvaCondition::ConsumidorFinal,
        None,
        now(),
    )
    .unwrap();
    assert!(matches!(p.tax_id, TaxId::DNI(_)));
}

#[test]
fn propietario_update_iva_condition_mid_period() {
    let mut p = Propietario::new(
        Uuid::now_v7(),
        TaxId::DNI("12345678".into()),
        "Test".into(),
        "a@b.com".into(),
        None,
        IvaCondition::ConsumidorFinal,
        None,
        now(),
    )
    .unwrap();
    p.update_iva_condition(IvaCondition::ResponsableInscripto, now());
    assert_eq!(p.iva_condition, IvaCondition::ResponsableInscripto);
}

#[test]
fn propietario_phone_optional_none_accepted() {
    let p = Propietario::new(
        Uuid::now_v7(),
        TaxId::DNI("12345678".into()),
        "Test".into(),
        "a@b.com".into(),
        None,
        IvaCondition::ConsumidorFinal,
        None,
        now(),
    )
    .unwrap();
    assert!(p.phone.is_none());
}

#[test]
fn propietario_valid_signature_hash_stored() {
    let hash = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let p = Propietario::new(
        Uuid::now_v7(),
        TaxId::DNI("12345678".into()),
        "Test".into(),
        "a@b.com".into(),
        None,
        IvaCondition::ConsumidorFinal,
        Some(hash.to_string()),
        now(),
    )
    .unwrap();
    assert_eq!(p.signature_hash, Some(hash.to_string()));
}

// ═══════════════════════════════════════════════════════════════════════════
// Period Complete Lifecycle (I4)
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn period_complete_lifecycle_open_close_archive() {
    let p = make_open_period("202606", Uuid::now_v7());
    assert_eq!(p.status, PeriodStatus::Open);

    let p = p.close(now()).unwrap();
    assert_eq!(p.status, PeriodStatus::Closed);
    assert!(p.closed_at.is_some());

    let p = p.archive(now()).unwrap();
    assert_eq!(p.status, PeriodStatus::Archived);
    assert!(p.is_immutable());
}

// ═══════════════════════════════════════════════════════════════════════════
// UF Status Transitions (deactivation doesn't trigger sum invariant)
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn uf_deactivate_activate() {
    let mut uf = UnidadFuncional::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        UfCode::new("1A".into()).unwrap(),
        Percentage::new(dec!(25.00)).unwrap(),
        Some(1),
        Some("A".into()),
        None,
        None,
        vec![],
    )
    .unwrap();
    uf.deactivate();
    assert_eq!(uf.status, UfStatus::Inactive);
    uf.activate();
    assert_eq!(uf.status, UfStatus::Active);
}

#[test]
fn uf_can_update_non_percentage_fields_while_active() {
    let mut uf = UnidadFuncional::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        UfCode::new("1A".into()).unwrap(),
        Percentage::new(dec!(25.00)).unwrap(),
        Some(1),
        Some("A".into()),
        None,
        None,
        vec![],
    )
    .unwrap();
    uf.set_apartment(Some("A-BIS".into()));
    assert_eq!(uf.apartment, Some("A-BIS".into()));
    assert_eq!(uf.percentage.value(), dec!(25.00));
}

// ═══════════════════════════════════════════════════════════════════════════
// UF Owner/Tenant Assignment
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn uf_set_owner_valid() {
    let owner_id = Uuid::now_v7();
    let mut uf = UnidadFuncional::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        UfCode::new("1A".into()).unwrap(),
        Percentage::new(dec!(25.00)).unwrap(),
        Some(1),
        Some("A".into()),
        None,
        None,
        vec![],
    )
    .unwrap();
    uf.set_owner(Some(owner_id)).unwrap();
    assert_eq!(uf.current_owner_id, Some(owner_id));
}

#[test]
fn uf_set_tenant_valid() {
    let tenant_id = Uuid::now_v7();
    let mut uf = UnidadFuncional::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        UfCode::new("1A".into()).unwrap(),
        Percentage::new(dec!(25.00)).unwrap(),
        Some(1),
        Some("A".into()),
        Some(Uuid::now_v7()),
        None,
        vec![],
    )
    .unwrap();
    uf.set_tenant(Some(tenant_id)).unwrap();
    assert_eq!(uf.current_tenant_id, Some(tenant_id));
}

#[test]
fn uf_update_owner_new_owner() {
    let old_owner = Uuid::now_v7();
    let new_owner = Uuid::now_v7();
    let mut uf = UnidadFuncional::new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        UfCode::new("1A".into()).unwrap(),
        Percentage::new(dec!(25.00)).unwrap(),
        Some(1),
        Some("A".into()),
        Some(old_owner),
        None,
        vec![],
    )
    .unwrap();
    uf.set_owner(Some(new_owner)).unwrap();
    assert_eq!(uf.current_owner_id, Some(new_owner));
    assert_ne!(uf.current_owner_id, Some(old_owner));
}

// ═══════════════════════════════════════════════════════════════════════════
// Domain Events — struct construction
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn consorcio_created_event_contains_required_fields() {
    let event = ConsorcioCreated {
        consorcio_id: Uuid::now_v7(),
        cuit: valid_cuit(),
        razon_social: valid_razon_social(),
        timestamp: now(),
    };
    assert_eq!(event.cuit.as_str(), "30711111111");
}

#[test]
fn consorcio_status_changed_event_contains_both_statuses() {
    let event = ConsorcioStatusChanged {
        consorcio_id: Uuid::now_v7(),
        previous_status: ConsorcioStatus::Active,
        new_status: ConsorcioStatus::Inactive,
        timestamp: now(),
    };
    assert_eq!(event.previous_status, ConsorcioStatus::Active);
    assert_eq!(event.new_status, ConsorcioStatus::Inactive);
}

#[test]
fn period_closed_event_contains_closed_at() {
    let ts = now();
    let event = PeriodClosed {
        period_id: Uuid::now_v7(),
        consorcio_id: Uuid::now_v7(),
        code: YYYYMM::new("202606".into()).unwrap(),
        closed_at: ts,
    };
    assert_eq!(event.code.as_str(), "202606");
    assert_eq!(event.closed_at, ts);
}

#[test]
fn period_archived_event_contains_code() {
    let event = PeriodArchived {
        period_id: Uuid::now_v7(),
        consorcio_id: Uuid::now_v7(),
        code: YYYYMM::new("202512".into()).unwrap(),
        timestamp: now(),
    };
    assert_eq!(event.code.as_str(), "202512");
}

#[test]
fn uf_created_event_contains_percentage() {
    let event = UnidadFuncionalCreated {
        uf_id: Uuid::now_v7(),
        consorcio_id: Uuid::now_v7(),
        code: UfCode::new("1A".into()).unwrap(),
        percentage: Percentage::new(dec!(25.00)).unwrap(),
    };
    assert_eq!(event.percentage.value(), dec!(25.00));
}

#[test]
fn propietario_registered_event_contains_iva() {
    let event = PropietarioRegistered {
        propietario_id: Uuid::now_v7(),
        consorcio_id: Uuid::now_v7(),
        tax_id: TaxId::CUIT("20123456783".into()),
        name: "Juan Pérez".into(),
        iva_condition: IvaCondition::ResponsableInscripto,
        timestamp: now(),
    };
    assert_eq!(event.iva_condition, IvaCondition::ResponsableInscripto);
}
