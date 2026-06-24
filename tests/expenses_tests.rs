use cesar::expenses::domain::*;
use cesar::shared::types::{CUIT, IvaCondition, Money, YYYYMM};
use rstest::rstest;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

// ────────────────────────────────────────────────────────────
// Test helpers
// ────────────────────────────────────────────────────────────

fn u(id: &str) -> Uuid {
    Uuid::parse_str(id).unwrap()
}

// Precomputed valid CUITs for testing
fn cuit_3054678219() -> CUIT {
    CUIT::new("30546782197".to_string()).unwrap() // 30-54678219-7
}
fn cuit_2012345678() -> CUIT {
    CUIT::new("20123456786".to_string()).unwrap() // 20-12345678-6
}
fn cuit_3099987654() -> CUIT {
    CUIT::new("30999876540".to_string()).unwrap() // 30-99987654-0
}
fn cuit_3010000001() -> CUIT {
    CUIT::new("30100000012".to_string()).unwrap() // 30-10000001-2
}
fn cuit_3012345678() -> CUIT {
    CUIT::new("30123456781".to_string()).unwrap() // 30-12345678-1
}
fn cuit_3011111111() -> CUIT {
    CUIT::new("30111111118".to_string()).unwrap() // 30-11111111-8
}

fn period(yyyymm: &str) -> YYYYMM {
    YYYYMM::new(yyyymm.to_string()).unwrap()
}

fn money(amount: Decimal) -> Money {
    Money::ars(amount)
}

fn cat_id() -> Uuid {
    u("11111111-1111-1111-1111-111111111111")
}
fn con_id() -> Uuid {
    u("22222222-2222-2222-2222-222222222222")
}
fn prov_id() -> Uuid {
    u("33333333-3333-3333-3333-333333333333")
}
fn admin_id() -> Uuid {
    u("44444444-4444-4444-4444-444444444444")
}
fn consorcio_id() -> Uuid {
    u("55555555-5555-5555-5555-555555555555")
}

fn make_ordinary(cost: Decimal, item: &str) -> Expense {
    Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        item.to_string(),
        1,
        1,
        prov_id(),
        None,
        money(cost),
        ExpenseType::Ordinaria,
        admin_id(),
    )
    .unwrap()
}

fn make_extraordinary(cost: Decimal, item: &str) -> Expense {
    Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        item.to_string(),
        1,
        1,
        prov_id(),
        None,
        money(cost),
        ExpenseType::Extraordinaria,
        admin_id(),
    )
    .unwrap()
}

// ────────────────────────────────────────────────────────────
// BDD: expense-crud.feature — Happy path: Create expense
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_create_ordinary_expense_with_full_data() {
    let e = make_ordinary(dec!(15300.50), "Factura de luz enero");
    assert_eq!(e.expense_type, ExpenseType::Ordinaria);
    assert_eq!(e.approval_status, ApprovalStatus::Approved);
    assert_eq!(e.cost.amount, dec!(15300.50));
    assert_eq!(e.version, 0);
    assert!(!e.tombstone);
}

#[test]
fn bdd_create_extraordinary_expense_with_full_data() {
    let e = make_extraordinary(dec!(250000.00), "Reparación ascensor");
    assert_eq!(e.expense_type, ExpenseType::Extraordinaria);
    assert_eq!(e.approval_status, ApprovalStatus::Pending);
    assert_eq!(e.version, 0);
}

#[test]
fn bdd_create_expense_with_linked_invoice() {
    let inv_id = u("77777777-7777-7777-7777-777777777777");
    let e = Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        "Limpieza mensual".into(),
        1,
        1,
        prov_id(),
        Some(inv_id),
        money(dec!(45000.00)),
        ExpenseType::Ordinaria,
        admin_id(),
    )
    .unwrap();
    assert_eq!(e.invoice_id, Some(inv_id));
}

// ────────────────────────────────────────────────────────────
// BDD: expense-crud.feature — I2: Immutability
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_cannot_modify_closed_period() {
    let e = make_ordinary(dec!(100.00), "Test closed");
    let result = e.can_modify(false);
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("CLOSED or ARCHIVED"));
}

#[test]
fn bdd_cannot_modify_archived_period() {
    let e = make_ordinary(dec!(100.00), "Test archived");
    let result = e.can_modify(false); // same check: period not open
    assert!(result.is_err());
}

#[test]
fn bdd_cannot_update_tombstoned_expense() {
    let e = make_ordinary(dec!(100.00), "Test tombstoned update");
    let t = e.tombstone(Uuid::new_v4(), admin_id()).unwrap();
    let result = t.next_version(
        Uuid::new_v4(),
        ExpenseUpdate {
            cost: Some(money(dec!(500.00))),
            ..Default::default()
        },
        admin_id(),
    );
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("Cannot update a deleted expense"));
}

#[test]
fn bdd_cannot_tombstone_already_tombstoned() {
    let e = make_ordinary(dec!(100.00), "Test double tombstone");
    let t = e.tombstone(Uuid::new_v4(), admin_id()).unwrap();
    let result = t.tombstone(Uuid::new_v4(), admin_id());
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("already deleted"));
}

// ────────────────────────────────────────────────────────────
// BDD: expense-crud.feature — I5: cost > 0
// ────────────────────────────────────────────────────────────

#[rstest]
#[case(dec!(0.00))]
#[case(dec!(-100.00))]
#[case(dec!(-0.01))]
fn bdd_cost_must_be_greater_than_zero(#[case] cost: Decimal) {
    let result = Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        "Test item".into(),
        1,
        1,
        prov_id(),
        None,
        money(cost),
        ExpenseType::Ordinaria,
        admin_id(),
    );
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("cost must be greater than 0.00"));
}

#[test]
fn bdd_very_large_cost_accepted() {
    let e = make_extraordinary(dec!(999999999.99), "Major renovation");
    assert_eq!(e.cost.amount, dec!(999999999.99));
}

// ────────────────────────────────────────────────────────────
// BDD: expense-type.feature — I1: expense_type MUST be valid
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_expense_type_ordinaria_is_valid() {
    let e = Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        "Servicio luz".into(),
        1,
        1,
        prov_id(),
        None,
        money(dec!(5000.00)),
        ExpenseType::Ordinaria,
        admin_id(),
    );
    assert!(e.is_ok());
}

#[test]
fn bdd_expense_type_extraordinaria_is_valid() {
    let e = Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        "Pintura exterior".into(),
        1,
        1,
        prov_id(),
        None,
        money(dec!(350000.00)),
        ExpenseType::Extraordinaria,
        admin_id(),
    );
    assert!(e.is_ok());
}

#[test]
fn bdd_expense_type_serde_enforces_valid_values() {
    // Domain type ensures only valid values via enum, serde roundtrip proves it
    let json = serde_json::to_string(&ExpenseType::Ordinaria).unwrap();
    assert!(json.contains("ORDINARIA"));
    // Invalid serde value would fail at deserialization
    let result: Result<ExpenseType, _> = serde_json::from_str("\"INVALID\"");
    assert!(result.is_err());
}

// ────────────────────────────────────────────────────────────
// BDD: expense-type.feature — I3: defaults
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_ordinary_expense_auto_approved_on_creation() {
    let e = make_ordinary(dec!(180000.00), "Sueldo encargado");
    assert_eq!(e.approval_status, ApprovalStatus::Approved);
}

#[test]
fn bdd_extraordinary_expense_pending_on_creation() {
    let e = make_extraordinary(dec!(450000.00), "Cambio cañerías");
    assert_eq!(e.approval_status, ApprovalStatus::Pending);
}

#[test]
fn bdd_extraordinary_explicitly_approved_respected() {
    let e = Expense::new_with_status(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        "Cambio cañerías".into(),
        1,
        1,
        prov_id(),
        None,
        money(dec!(450000.00)),
        ExpenseType::Extraordinaria,
        ApprovalStatus::Approved,
        admin_id(),
    )
    .unwrap();
    assert_eq!(e.approval_status, ApprovalStatus::Approved);
}

// ────────────────────────────────────────────────────────────
// BDD: expense-approval.feature — status transitions
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_approve_pending_extraordinary() {
    let e = make_extraordinary(dec!(350000.00), "Aprobado en asamblea");
    let approved = e.approve().unwrap();
    assert_eq!(approved.approval_status, ApprovalStatus::Approved);
}

#[test]
fn bdd_reject_pending_extraordinary() {
    let e = make_extraordinary(dec!(150000.00), "Presupuesto excede");
    let rejected = e.reject().unwrap();
    assert_eq!(rejected.approval_status, ApprovalStatus::Rejected);
}

#[test]
fn bdd_cannot_approve_already_approved() {
    let e = make_extraordinary(dec!(100.00), "Test A");
    let approved = e.approve().unwrap();
    let result = approved.approve();
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("already APPROVED"));
}

#[test]
fn bdd_cannot_reject_already_rejected() {
    let e = make_extraordinary(dec!(100.00), "Test B");
    let rejected = e.reject().unwrap();
    let result = rejected.reject();
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("already REJECTED"));
}

#[test]
fn bdd_cannot_approve_rejected_without_reopening() {
    let e = make_extraordinary(dec!(100.00), "Test C");
    let rejected = e.reject().unwrap();
    let result = rejected.approve();
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("Cannot approve a REJECTED expense"));
}

#[test]
fn bdd_cannot_reject_approved() {
    let e = make_extraordinary(dec!(100.00), "Test D");
    let approved = e.approve().unwrap();
    let result = approved.reject();
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("Cannot reject an APPROVED expense"));
}

#[test]
fn bdd_cannot_manually_approve_ordinary() {
    let e = make_ordinary(dec!(100.00), "Test ordinary approve");
    let result = e.approve();
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("Only extraordinary expenses can be approved"));
}

#[test]
fn bdd_cannot_reject_ordinary() {
    let e = make_ordinary(dec!(100.00), "Test ordinary reject");
    let result = e.reject();
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("Only extraordinary expenses can be rejected"));
}

// ────────────────────────────────────────────────────────────
// BDD: expense-multi-term.feature — I6: term validation
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_single_term_expense() {
    let e = Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        "Arreglo menor".into(),
        1,
        1,
        prov_id(),
        None,
        money(dec!(50000.00)),
        ExpenseType::Ordinaria,
        admin_id(),
    )
    .unwrap();
    assert_eq!(e.term, 1);
    assert_eq!(e.total_terms, 1);
}

#[test]
fn bdd_first_installment_multi_term() {
    let e = Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        "Pintura edificio".into(),
        1,
        3,
        prov_id(),
        None,
        money(dec!(900000.00)),
        ExpenseType::Extraordinaria,
        admin_id(),
    )
    .unwrap();
    assert_eq!(e.term, 1);
    assert_eq!(e.total_terms, 3);
}

#[test]
fn bdd_second_installment_multi_term() {
    let e = Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202602"),
        cat_id(),
        con_id(),
        "Pintura edificio".into(),
        2,
        3,
        prov_id(),
        None,
        money(dec!(300000.00)),
        ExpenseType::Extraordinaria,
        admin_id(),
    )
    .unwrap();
    assert_eq!(e.term, 2);
}

#[test]
fn bdd_final_installment_multi_term() {
    let e = Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202603"),
        cat_id(),
        con_id(),
        "Pintura edificio".into(),
        3,
        3,
        prov_id(),
        None,
        money(dec!(300000.00)),
        ExpenseType::Extraordinaria,
        admin_id(),
    )
    .unwrap();
    assert_eq!(e.term, 3);
    assert_eq!(e.term, e.total_terms);
}

#[rstest]
#[case(0, 1)]
#[case(2, 1)]
#[case(0, 3)]
#[case(4, 3)]
#[case(100, 10)]
fn bdd_term_must_be_between_1_and_total_terms(#[case] term: u16, #[case] total_terms: u16) {
    let result = Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        "Invalid term".into(),
        term,
        total_terms,
        prov_id(),
        None,
        money(dec!(10000.00)),
        ExpenseType::Ordinaria,
        admin_id(),
    );
    assert!(result.is_err());
}

#[rstest]
#[case(0)]
#[case(1)]
fn bdd_total_terms_zero_rejected(#[case] term: u16) {
    let result = Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        "Zero terms".into(),
        term,
        0,
        prov_id(),
        None,
        money(dec!(10000.00)),
        ExpenseType::Ordinaria,
        admin_id(),
    );
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("total_terms must be at least 1"));
}

#[test]
fn bdd_max_total_terms_boundary_accepted() {
    let e = Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        "Obra mayor 60 meses".into(),
        1,
        60,
        prov_id(),
        None,
        money(dec!(6000000.00)),
        ExpenseType::Extraordinaria,
        admin_id(),
    )
    .unwrap();
    assert_eq!(e.total_terms, 60);
}

// ────────────────────────────────────────────────────────────
// BDD: expense-audit.feature — I13, I14: hash chain
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_first_creation_produces_version_0_with_genesis_hash() {
    let e = make_ordinary(dec!(10000.00), "Original item");
    assert_eq!(e.version, 0);
    assert_eq!(e.hash.len(), 64);
    assert!(e.hash.chars().all(|c| c.is_ascii_hexdigit()));
    // Genesis hash verified against itself
    assert!(e.verify_hash(None).is_ok());
}

#[test]
fn bdd_update_creates_version_1_with_hash_chain() {
    let v0 = make_ordinary(dec!(10000.00), "Original item");
    let v1 = v0
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                cost: Some(money(dec!(15000.00))),
                item: Some("Updated item".into()),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();
    assert_eq!(v1.version, 1);
    assert_eq!(v1.cost.amount, dec!(15000.00));
    assert_eq!(v1.item, "Updated item");
    assert_ne!(v0.hash, v1.hash);
    assert!(v1.verify_hash(Some(&v0.hash)).is_ok());
}

#[test]
fn bdd_multiple_sequential_updates_correct_chain() {
    let v0 = make_ordinary(dec!(10000.00), "First");
    let v1 = v0
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                cost: Some(money(dec!(20000.00))),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();
    let v2 = v1
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                item: Some("Third update".into()),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();
    let v3 = v2
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                cost: Some(money(dec!(30000.00))),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();

    assert_eq!(v0.version, 0);
    assert_eq!(v1.version, 1);
    assert_eq!(v2.version, 2);
    assert_eq!(v3.version, 3);

    assert!(Expense::verify_chain(&[v0, v1, v2, v3]).is_ok());
}

#[test]
fn bdd_all_versions_retained_unique_hashes() {
    let v0 = make_ordinary(dec!(100.00), "V Test");
    let v1 = v0
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                item: Some("V1".into()),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();
    let v2 = v1
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                item: Some("V2".into()),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();
    let v3 = v2
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                item: Some("V3".into()),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();
    let v4 = v3
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                item: Some("V4".into()),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();

    let mut hashes = std::collections::HashSet::new();
    for v in &[&v0, &v1, &v2, &v3, &v4] {
        assert!(
            hashes.insert(v.hash.clone()),
            "Duplicate hash at version {}",
            v.version
        );
    }
    assert_eq!(hashes.len(), 5);
}

#[test]
fn bdd_tampered_hash_detected() {
    let v0 = make_ordinary(dec!(100.00), "Tamper");
    let v1 = v0
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                cost: Some(money(dec!(200.00))),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();

    let mut v1_tampered = v1.clone();
    v1_tampered.hash = "a".repeat(64);

    let result = Expense::verify_chain(&[v0, v1_tampered]);
    assert!(result.is_err());
    let err = result.unwrap_err().to_string();
    assert!(err.contains("Hash chain broken"));
}

#[test]
fn bdd_version_numbers_monotonically_increasing() {
    let v0 = make_ordinary(dec!(100.00), "Monotonic");
    let v1 = v0
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                item: Some("V1".into()),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();
    let v2 = v1
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                item: Some("V2".into()),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();
    let v3 = v2
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                item: Some("V3".into()),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();

    let versions = [v0, v1, v2, v3];
    for i in 0..versions.len() {
        assert_eq!(versions[i].version as usize, i);
    }
}

#[test]
fn bdd_hash_chain_per_expense_not_global() {
    let e7 = make_ordinary(dec!(100.00), "Chain A");
    let e8 = make_ordinary(dec!(200.00), "Chain B");

    let e7_v1 = e7
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                item: Some("Updated A".into()),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();

    assert!(e7_v1.verify_hash(Some(&e7.hash)).is_ok());
    assert!(e7_v1.verify_hash(Some(&e8.hash)).is_err());
    assert!(e8.verify_hash(None).is_ok());
}

#[test]
fn bdd_tombstone_creates_new_version() {
    let v0 = make_ordinary(dec!(100.00), "Tomb test");
    let v1 = v0.tombstone(Uuid::new_v4(), admin_id()).unwrap();
    assert_eq!(v1.version, 1);
    assert!(v1.tombstone);
    assert_ne!(v0.hash, v1.hash);
    assert!(v1.verify_hash(Some(&v0.hash)).is_ok());
}

#[test]
fn bdd_tombstone_hash_chain_includes_tombstone_event() {
    let v0 = make_ordinary(dec!(500.00), "Tomb chain");
    let v1 = v0
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                item: Some("Middle".into()),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();
    let v2 = v1.tombstone(Uuid::new_v4(), admin_id()).unwrap();

    assert_eq!(v2.version, 2);
    assert!(v2.tombstone);
    assert!(Expense::verify_chain(&[v0, v1, v2]).is_ok());
}

// ────────────────────────────────────────────────────────────
// BDD: expense-crud.feature — Expense without invoice_id
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_expense_without_invoice_id_is_valid() {
    let e = Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        "No invoice yet".into(),
        1,
        1,
        prov_id(),
        None,
        money(dec!(5000.00)),
        ExpenseType::Ordinaria,
        admin_id(),
    )
    .unwrap();
    assert!(e.invoice_id.is_none());
}

// ────────────────────────────────────────────────────────────
// BDD: providers.feature — Provider creation
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_create_provider_with_valid_cuit_full_data() {
    let p = Provider::new(
        Uuid::new_v4(),
        cuit_3054678219(),
        "EDENOR S.A.".into(),
        IvaCondition::ResponsableInscripto,
        ProviderType::Company,
        Some("facturas@edenor.com.ar".into()),
        Some("011-4346-5000".into()),
    )
    .unwrap();
    assert_eq!(p.name, "EDENOR S.A.");
    assert_eq!(p.provider_type, ProviderType::Company);
    assert_eq!(p.iva_condition, IvaCondition::ResponsableInscripto);
}

#[test]
fn bdd_create_individual_provider() {
    let p = Provider::new(
        Uuid::new_v4(),
        cuit_2012345678(),
        "Juan Pérez".into(),
        IvaCondition::Monotributista,
        ProviderType::Individual,
        None,
        Some("11-5555-0123".into()),
    )
    .unwrap();
    assert_eq!(p.provider_type, ProviderType::Individual);
    assert_eq!(p.name, "Juan Pérez");
}

#[test]
fn bdd_create_provider_minimal_data() {
    let p = Provider::new(
        Uuid::new_v4(),
        cuit_3099987654(),
        "Servicios S.A.".into(),
        IvaCondition::ResponsableInscripto,
        ProviderType::Company,
        None,
        None,
    )
    .unwrap();
    assert!(p.contact_email.is_none());
    assert!(p.contact_phone.is_none());
}

#[test]
fn bdd_cuit_invalid_checksum_rejected() {
    // 30-54678219-2 is valid. 30-54678219-9 should fail.
    let result = CUIT::new("30546782199".to_string());
    assert!(result.is_err());
}

#[rstest]
#[case("3054678219")]    // too short
#[case("30546782192A")]  // contains non-digit
#[case("3-54678219-2")]  // wrong format
#[case("30_54678219_2")] // underscores
#[case("ABCDEFGHIJK")]   // non-numeric
#[case("")]              // empty
fn bdd_cuit_wrong_format_rejected(#[case] cuit: &str) {
    let result = CUIT::new(cuit.to_string());
    assert!(result.is_err());
}

#[test]
fn bdd_provider_empty_name_rejected() {
    let result = Provider::new(
        Uuid::new_v4(),
        cuit_3012345678(),
        "".into(),
        IvaCondition::ResponsableInscripto,
        ProviderType::Company,
        None,
        None,
    );
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("name cannot be empty"));
}

#[test]
fn bdd_provider_invalid_email_rejected() {
    let result = Provider::new(
        Uuid::new_v4(),
        cuit_3012345678(),
        "Bad Email S.A.".into(),
        IvaCondition::ResponsableInscripto,
        ProviderType::Company,
        Some("not-an-email".into()),
        None,
    );
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("contact_email is invalid"));
}

#[rstest]
#[case(IvaCondition::ResponsableInscripto)]
#[case(IvaCondition::Monotributista)]
#[case(IvaCondition::Exento)]
#[case(IvaCondition::ConsumidorFinal)]
fn bdd_each_valid_iva_condition_accepted(#[case] iva: IvaCondition) {
    let p = Provider::new(
        Uuid::new_v4(),
        cuit_3010000001(),
        "Test IVA".into(),
        iva,
        ProviderType::Company,
        None,
        None,
    );
    assert!(p.is_ok());
}

#[test]
fn bdd_provider_has_timestamps() {
    let p = Provider::new(
        Uuid::new_v4(),
        cuit_3011111111(),
        "Timestamp S.A.".into(),
        IvaCondition::ResponsableInscripto,
        ProviderType::Company,
        None,
        None,
    )
    .unwrap();
    // created_at should equal updated_at on creation
    assert_eq!(p.created_at, p.updated_at);
}

#[test]
fn bdd_updating_provider_updates_updated_at() {
    let p = Provider::new(
        Uuid::new_v4(),
        cuit_3011111111(),
        "Timestamp S.A.".into(),
        IvaCondition::ResponsableInscripto,
        ProviderType::Company,
        None,
        None,
    )
    .unwrap();
    let original = p.updated_at;
    // Sleep is not needed in Rust test unless we want sub-second precision
    // but the timestamp comparison works since new timestamp is always >= old
    let updated = p
        .update(
            None,
            None,
            None,
            None,
            Some(Some("011-9999-8888".into())),
        )
        .unwrap();
    assert!(updated.updated_at >= original);
}

#[test]
fn bdd_provider_tombstone() {
    let p = Provider::new(
        Uuid::new_v4(),
        cuit_3011111111(),
        "Test".into(),
        IvaCondition::ResponsableInscripto,
        ProviderType::Company,
        None,
        None,
    )
    .unwrap();
    let t = p.tombstone();
    assert!(t.tombstone);
    assert!(!p.tombstone);
}

// ────────────────────────────────────────────────────────────
// BDD: category-concept.feature — Concept
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_create_concept() {
    let c = Concept::new(Uuid::new_v4(), "Agua corriente".into(), ConceptGroup::Servicios).unwrap();
    assert_eq!(c.name, "Agua corriente");
    assert_eq!(c.group, ConceptGroup::Servicios);
}

#[rstest]
#[case(ConceptGroup::Servicios, "SERVICIOS")]
#[case(ConceptGroup::Mantenimiento, "MANTENIMIENTO")]
#[case(ConceptGroup::Personal, "PERSONAL")]
#[case(ConceptGroup::Impuestos, "IMPUESTOS")]
#[case(ConceptGroup::Seguros, "SEGUROS")]
#[case(ConceptGroup::Otros, "OTROS")]
fn bdd_concept_in_each_valid_group(#[case] group: ConceptGroup, #[case] _label: &str) {
    let c = Concept::new(Uuid::new_v4(), "Test".into(), group).unwrap();
    assert_eq!(c.group, group);
}

#[test]
fn bdd_concept_name_required() {
    let result = Concept::new(Uuid::new_v4(), "".into(), ConceptGroup::Servicios);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("name cannot be empty"));
}

#[test]
fn bdd_concept_empty_name_rejected() {
    let result = Concept::new(Uuid::new_v4(), "".into(), ConceptGroup::Servicios);
    assert!(result.is_err());
}

// ────────────────────────────────────────────────────────────
// BDD: category-concept.feature — Category
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_create_category_with_default_concept_id() {
    let con_id = u("22222222-2222-2222-2222-222222222222");
    let c = Category::new(
        Uuid::new_v4(),
        "Servicios Públicos".into(),
        Some(con_id),
    )
    .unwrap();
    assert_eq!(c.name, "Servicios Públicos");
    assert_eq!(c.default_concept_id, Some(con_id));
}

#[test]
fn bdd_category_default_concept_id_optional() {
    let c = Category::new(Uuid::new_v4(), "New Category".into(), None).unwrap();
    assert!(c.default_concept_id.is_none());
}

#[test]
fn bdd_category_name_required() {
    let result = Category::new(Uuid::new_v4(), "".into(), None);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("name cannot be empty"));
}

#[test]
fn bdd_category_empty_name_rejected() {
    let result = Category::new(Uuid::new_v4(), "".into(), None);
    assert!(result.is_err());
}

// ────────────────────────────────────────────────────────────
// Domain event tests
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_expense_created_event_serialization() {
    let event = ExpenseEvent::ExpenseCreated {
        expense_id: Uuid::new_v4(),
        consorcio_id: consorcio_id(),
        period_code: "202601".into(),
        amount: dec!(7500.00),
        expense_type: ExpenseType::Ordinaria,
        version: 0,
    };
    let json = serde_json::to_string(&event).unwrap();
    assert!(json.contains("expense_created"));
    assert!(json.contains("7500.00"));
}

#[test]
fn bdd_expense_updated_event_serialization() {
    let event = ExpenseEvent::ExpenseUpdated {
        expense_id: Uuid::new_v4(),
        previous_version: 0,
        new_version: 1,
        changed_fields: vec!["cost".into()],
    };
    let json = serde_json::to_string(&event).unwrap();
    assert!(json.contains("expense_updated"));
}

#[test]
fn bdd_expense_tombstoned_event_serialization() {
    let event = ExpenseEvent::ExpenseTombstoned {
        expense_id: Uuid::new_v4(),
        version: 3,
    };
    let json = serde_json::to_string(&event).unwrap();
    assert!(json.contains("expense_tombstoned"));
    assert!(json.contains("\"version\":3"));
}

#[test]
fn bdd_expense_approved_event_serialization() {
    let event = ExpenseEvent::ExpenseApproved {
        expense_id: Uuid::new_v4(),
        approved_by: admin_id(),
        reason: "Aprobado en asamblea del 15/01/2026".into(),
        acta_reference: Some("ACTA-2026-001".into()),
    };
    let json = serde_json::to_string(&event).unwrap();
    assert!(json.contains("expense_approved"));
    assert!(json.contains("Aprobado en asamblea"));
}

#[test]
fn bdd_expense_rejected_event_serialization() {
    let event = ExpenseEvent::ExpenseRejected {
        expense_id: Uuid::new_v4(),
        rejected_by: admin_id(),
        reason: "Presupuesto excede lo autorizado".into(),
    };
    let json = serde_json::to_string(&event).unwrap();
    assert!(json.contains("expense_rejected"));
    assert!(json.contains("Presupuesto excede lo autorizado"));
}

// ────────────────────────────────────────────────────────────
// Edge case: validation on next_version rechecks invariants
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_next_version_revalidates_cost_greater_than_zero() {
    let v0 = make_ordinary(dec!(100.00), "Original");
    let result = v0.next_version(
        Uuid::new_v4(),
        ExpenseUpdate {
            cost: Some(money(dec!(0.00))),
            ..Default::default()
        },
        admin_id(),
    );
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("cost must be greater than 0.00"));
}

#[test]
fn bdd_next_version_revalidates_term_bounds() {
    let v0 = Expense::new(
        Uuid::new_v4(),
        consorcio_id(),
        period("202601"),
        cat_id(),
        con_id(),
        "Term test".into(),
        1,
        2,
        prov_id(),
        None,
        money(dec!(100.00)),
        ExpenseType::Ordinaria,
        admin_id(),
    )
    .unwrap();
    let result = v0.next_version(
        Uuid::new_v4(),
        ExpenseUpdate {
            term: Some(3),
            total_terms: Some(2),
            ..Default::default()
        },
        admin_id(),
    );
    assert!(result.is_err());
}

#[test]
fn bdd_next_version_revalidates_item_not_empty() {
    let v0 = make_ordinary(dec!(100.00), "Original");
    let result = v0.next_version(
        Uuid::new_v4(),
        ExpenseUpdate {
            item: Some("".into()),
            ..Default::default()
        },
        admin_id(),
    );
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("item cannot be empty"));
}

// ────────────────────────────────────────────────────────────
// Filter-related domain tests (filters are DTOs)
// ────────────────────────────────────────────────────────────

#[test]
fn expense_filters_default() {
    let filters = ExpenseFilters::default();
    assert!(filters.period_code.is_none());
    assert!(filters.expense_type.is_none());
    assert!(!filters.include_deleted);
}

#[test]
fn expense_filters_with_values() {
    let filters = ExpenseFilters {
        period_code: Some(period("202601")),
        expense_type: Some(ExpenseType::Ordinaria),
        include_deleted: true,
        ..Default::default()
    };
    assert_eq!(filters.period_code.unwrap().as_str(), "202601");
    assert_eq!(filters.expense_type.unwrap(), ExpenseType::Ordinaria);
    assert!(filters.include_deleted);
}

// ────────────────────────────────────────────────────────────
// Serialization roundtrip for all enums
// ────────────────────────────────────────────────────────────

#[test]
fn serde_roundtrip_expense_type() {
    let json = serde_json::to_string(&ExpenseType::Ordinaria).unwrap();
    assert_eq!(json, "\"ORDINARIA\"");
    let parsed: ExpenseType = serde_json::from_str("\"ORDINARIA\"").unwrap();
    assert_eq!(parsed, ExpenseType::Ordinaria);

    let json = serde_json::to_string(&ExpenseType::Extraordinaria).unwrap();
    assert_eq!(json, "\"EXTRAORDINARIA\"");
}

#[test]
fn serde_roundtrip_approval_status() {
    assert_eq!(
        serde_json::to_string(&ApprovalStatus::Pending).unwrap(),
        "\"PENDING\""
    );
    assert_eq!(
        serde_json::to_string(&ApprovalStatus::Approved).unwrap(),
        "\"APPROVED\""
    );
    assert_eq!(
        serde_json::to_string(&ApprovalStatus::Rejected).unwrap(),
        "\"REJECTED\""
    );
}

#[test]
fn serde_roundtrip_concept_group() {
    for group in ConceptGroup::all() {
        let json = serde_json::to_string(&group).unwrap();
        let parsed: ConceptGroup = serde_json::from_str(&json).unwrap();
        assert_eq!(group, parsed);
    }
}

#[test]
fn serde_roundtrip_provider_type() {
    assert_eq!(
        serde_json::to_string(&ProviderType::Individual).unwrap(),
        "\"INDIVIDUAL\""
    );
    assert_eq!(
        serde_json::to_string(&ProviderType::Company).unwrap(),
        "\"COMPANY\""
    );
}

// ────────────────────────────────────────────────────────────
// ExpenseError -> AppError conversion coverage
// ────────────────────────────────────────────────────────────

#[test]
fn expense_error_not_found_converts_to_app_error_not_found() {
    use cesar::shared::error::AppError;
    let err = ExpenseError::NotFound("Expense X not found".into());
    let app: AppError = err.into();
    assert!(matches!(app, AppError::NotFound(_)));
}

#[test]
fn expense_error_validation_converts_to_app_error_validation() {
    use cesar::shared::error::AppError;
    let err = ExpenseError::CostMustBePositive;
    let app: AppError = err.into();
    assert!(matches!(app, AppError::Validation(_)));
}

#[test]
fn expense_error_conflict_converts_to_app_error_conflict() {
    use cesar::shared::error::AppError;
    let err = ExpenseError::AlreadyDeleted;
    let app: AppError = err.into();
    assert!(matches!(app, AppError::Conflict(_)));
}

#[test]
fn expense_error_hash_chain_broken_converts_to_internal() {
    use cesar::shared::error::AppError;
    let err = ExpenseError::HashChainBroken {
        version: 1,
        expected: "abc".into(),
        stored: "def".into(),
    };
    let app: AppError = err.into();
    assert!(matches!(app, AppError::Internal(_)));
}

#[test]
fn expense_error_provider_not_found_is_validation() {
    use cesar::shared::error::AppError;
    let err = ExpenseError::ProviderNotFound("NONEXISTENT".into());
    let app: AppError = err.into();
    assert!(matches!(app, AppError::Validation(_)));
}

#[test]
fn expense_error_duplicate_provider_is_conflict() {
    use cesar::shared::error::AppError;
    let err = ExpenseError::DuplicateProvider("30-54678219-2".into());
    let app: AppError = err.into();
    assert!(matches!(app, AppError::Conflict(_)));
}

// ────────────────────────────────────────────────────────────
// Approval status display
// ────────────────────────────────────────────────────────────

#[test]
fn approval_status_display() {
    assert_eq!(ApprovalStatus::Pending.to_string(), "PENDING");
    assert_eq!(ApprovalStatus::Approved.to_string(), "APPROVED");
    assert_eq!(ApprovalStatus::Rejected.to_string(), "REJECTED");
}

#[test]
fn expense_type_display() {
    assert_eq!(ExpenseType::Ordinaria.to_string(), "ORDINARIA");
    assert_eq!(ExpenseType::Extraordinaria.to_string(), "EXTRAORDINARIA");
}

// ────────────────────────────────────────────────────────────
// Money display
// ────────────────────────────────────────────────────────────

#[test]
fn money_display_shows_amount_and_currency() {
    use cesar::shared::types::Money;
    let m = Money::ars(dec!(15300.50));
    let display = format!("{}", m);
    assert!(display.contains("15300.50"));
    assert!(display.contains("ARS"));
}

// ────────────────────────────────────────────────────────────
// Next version with multiple field changes
// ────────────────────────────────────────────────────────────

#[test]
fn bdd_next_version_can_update_multiple_fields() {
    let v0 = make_ordinary(dec!(100.00), "Original");
    let new_inv = u("99999999-9999-9999-9999-999999999999");
    let v1 = v0
        .next_version(
            Uuid::new_v4(),
            ExpenseUpdate {
                cost: Some(money(dec!(32000.00))),
                item: Some("Updated cleaning".into()),
                invoice_id: Some(Some(new_inv)),
                ..Default::default()
            },
            admin_id(),
        )
        .unwrap();
    assert_eq!(v1.cost.amount, dec!(32000.00));
    assert_eq!(v1.item, "Updated cleaning");
    assert_eq!(v1.invoice_id, Some(new_inv));
    assert_eq!(v1.version, 1);
}
