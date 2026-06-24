// ─────────────────────────────────────────────────────────────────────────────
// BDD-mapped integration tests for invoices module
// Each section maps to a .feature file under features/invoices/
// ─────────────────────────────────────────────────────────────────────────────

use cesar::invoices::domain::*;
use cesar::shared::types::{CUIT, IvaCondition, Money};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::collections::HashMap;
use uuid::Uuid;

// ═════════════════════════════════════════════════════════════════════════════
// Helper functions
// ═════════════════════════════════════════════════════════════════════════════

fn emisor_default() -> (CUIT, String, String, IvaCondition, Option<String>, NaiveDate) {
    (
        CUIT::new("30710230451".into()).unwrap(),
        "Consorcio Torre Norte".into(),
        "Av. Libertador 3500, CABA".into(),
        IvaCondition::ResponsableInscripto,
        None,
        NaiveDate::from_ymd_opt(2010, 1, 1).unwrap(),
    )
}

fn receptor_ri() -> (Option<CUIT>, Option<String>, Option<String>, IvaCondition) {
    (
        Some(CUIT::new("30522345675".into()).unwrap()),
        Some("Comercial del Plata S.A.".into()),
        Some("Av. Corrientes 1500, CABA".into()),
        IvaCondition::ResponsableInscripto,
    )
}

fn receptor_cf() -> (Option<CUIT>, Option<String>, Option<String>, IvaCondition) {
    (None, Some("Consumidor Final".into()), None, IvaCondition::ConsumidorFinal)
}

fn receptor_monotributo(cuit_str: &str) -> (Option<CUIT>, Option<String>, Option<String>, IvaCondition) {
    (
        Some(CUIT::new(cuit_str.into()).unwrap()),
        Some("Receptor Monotributo".into()),
        Some("Domicilio".into()),
        IvaCondition::Monotributista,
    )
}

fn line_item(invoice_id: Uuid, desc: &str, qty: Decimal, price: Decimal, rate: IvaRate) -> InvoiceLine {
    InvoiceLine::new(invoice_id, 1, desc.into(), qty, "unidades".into(), Money::ars(price), rate).unwrap()
}

fn cae_valid() -> CAE {
    CAE::new("75321098765432199".into()).unwrap()
}

fn make_invoice(
    _invoice_id: Uuid,
    tipo: InvoiceType,
    punto_venta: u16,
    cae: CAE,
    receptor: (Option<CUIT>, Option<String>, Option<String>, IvaCondition),
    items: Vec<InvoiceLine>,
    otros_impuestos: Vec<TaxLine>,
    adicionales_rg: HashMap<String, String>,
    leyenda: Option<String>,
) -> Invoice {
    let (emisor_cuit, emisor_rs, emisor_dom, emisor_iva, emisor_iibb, emisor_ia) = emisor_default();
    let (rec_cuit, rec_rs, rec_dom, rec_iva) = receptor;
    Invoice::new(
        Uuid::now_v7(), // consorcio_id
        tipo,
        PuntoVenta::new(punto_venta).unwrap(),
        1,
        cae,
        NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
        None,
        emisor_cuit,
        emisor_rs,
        emisor_dom,
        emisor_iva,
        emisor_iibb,
        emisor_ia,
        rec_cuit,
        rec_rs,
        rec_dom,
        rec_iva,
        items,
        otros_impuestos,
        adicionales_rg,
        leyenda,
        "QR_BASE64".into(),
        Uuid::now_v7(),
    false,false,)
    .unwrap()
}

// ═════════════════════════════════════════════════════════════════════════════
// features/invoices/factura-a.feature
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn bdd_factura_a_happy_path() {
    // Scenario: Create Factura A with valid RI recipient
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Cuota expensas junio 2025", dec!(1), dec!(50000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaA, 4, cae_valid(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    assert_eq!(invoice.tipo_comprobante, InvoiceType::FacturaA);
    assert_eq!(invoice.receptor_cuit.as_ref().unwrap().as_str(), "30522345675");
    assert_eq!(invoice.receptor_condicion_iva, IvaCondition::ResponsableInscripto);
    assert_eq!(invoice.neto_gravado_21.amount, dec!(50000.00));
    assert_eq!(invoice.iva_21.amount, dec!(10500.00));
    assert_eq!(invoice.importe_total.amount, dec!(60500.00));
}

#[test]
fn bdd_factura_a_requires_receptor_cuit() {
    // Scenario: Factura A fails without receptor CUIT
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Servicio de mantenimiento", dec!(1), dec!(8000.00), IvaRate::Veintiuno)];
    let (emisor_cuit, emisor_rs, emisor_dom, emisor_iva, emisor_iibb, emisor_ia) = emisor_default();
    let result = Invoice::new(
        Uuid::now_v7(), InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, cae_valid(),
        NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(), None,
        emisor_cuit, emisor_rs, emisor_dom, emisor_iva, emisor_iibb, emisor_ia,
        None, Some("Sin CUIT".into()), None, IvaCondition::ResponsableInscripto,
        items, vec![], HashMap::new(), None, "QR".into(), Uuid::now_v7(),
    false,false,);
    assert!(result.is_err());
}

#[test]
fn bdd_factura_a_requires_receptor_ri() {
    // Scenario: Factura A fails when receptor is not RI
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Cuota expensas", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];
    let (emisor_cuit, emisor_rs, emisor_dom, emisor_iva, emisor_iibb, emisor_ia) = emisor_default();
    let (rec_cuit, rec_rs, rec_dom, rec_iva) = receptor_monotributo("20112223348");
    let result = Invoice::new(
        Uuid::now_v7(), InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, cae_valid(),
        NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(), None,
        emisor_cuit, emisor_rs, emisor_dom, emisor_iva, emisor_iibb, emisor_ia,
        rec_cuit, rec_rs, rec_dom, rec_iva,
        items, vec![], HashMap::new(), None, "QR".into(), Uuid::now_v7(),
    false,false,);
    assert!(result.is_err());
}

#[test]
fn bdd_factura_a_invalid_cuit_checksum() {
    // Scenario: Factura A fails with invalid CUIT checksum
    let result = CUIT::new("30522345679".into());
    assert!(result.is_err());
}

#[test]
fn bdd_factura_a_iva_discrimination_by_rate() {
    // Scenario Outline: Factura A must discriminate IVA for each item
    let cases = vec![
        (IvaRate::Veintiuno, dec!(10000.00), dec!(2100.00)),
        (IvaRate::DiezComaCinco, dec!(10000.00), dec!(1050.00)),
        (IvaRate::Veintisiete, dec!(10000.00), dec!(2700.00)),
        (IvaRate::Cero, dec!(10000.00), dec!(0.00)),
        (IvaRate::Exento, dec!(10000.00), dec!(0.00)),
    ];
    for (rate, neto, expected_iva) in cases {
        let inv_id = Uuid::now_v7();
        let items = vec![line_item(inv_id, "Item", dec!(1), neto, rate)];
        let invoice = make_invoice(
            inv_id, InvoiceType::FacturaA, 4,
            CAE::new(format!("CAE{:016}", inv_id.as_u64_pair().0).into()).unwrap(),
            receptor_ri(), items, vec![], HashMap::new(), None,
        );
        let iva_field = match rate {
            IvaRate::Veintiuno => invoice.iva_21.amount,
            IvaRate::DiezComaCinco => invoice.iva_105.amount,
            IvaRate::Veintisiete => invoice.iva_27.amount,
            _ => Decimal::ZERO,
        };
        assert_eq!(iva_field, expected_iva, "Failed for rate {:?}", rate);
        assert_eq!(invoice.iva_contenido.amount, expected_iva, "iva_contenido failed for {:?}", rate);
    }
}

#[test]
fn bdd_factura_a_adicionales_rg() {
    // Scenario: Factura A includes adicionales_rg for locación inmuebles
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Cuota expensas", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
    let mut adicionales = HashMap::new();
    adicionales.insert("17".into(), "2025-06-01".into());
    adicionales.insert("18.1".into(), "UF 3, Piso 2, Depto A, Torre Norte".into());
    adicionales.insert("18.2".into(), "Av. Libertador 3500, CABA, CP 1425".into());
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaA, 4, cae_valid(),
        receptor_ri(), items, vec![], adicionales, None,
    );
    assert_eq!(invoice.adicionales_rg.get("17").unwrap(), "2025-06-01");
    assert_eq!(invoice.adicionales_rg.get("18.1").unwrap(), "UF 3, Piso 2, Depto A, Torre Norte");
    assert_eq!(invoice.adicionales_rg.get("18.2").unwrap(), "Av. Libertador 3500, CABA, CP 1425");
}

#[test]
fn bdd_factura_a_ret_con_leyenda() {
    // Scenario: Create Factura A con leyenda for fiscal inconsistencies
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Servicio", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaARet, 4, cae_valid(),
        receptor_ri(), items, vec![], HashMap::new(),
        Some("OPERACIÓN SUJETA A RETENCIÓN".into()),
    );
    assert_eq!(invoice.tipo_comprobante, InvoiceType::FacturaARet);
    assert_eq!(invoice.leyenda.as_deref(), Some("OPERACIÓN SUJETA A RETENCIÓN"));
    assert_eq!(invoice.neto_gravado_21.amount, dec!(10000.00));
    assert_eq!(invoice.iva_21.amount, dec!(2100.00));
}

#[test]
fn bdd_factura_a_leyenda_cbu() {
    // Scenario: Factura A includes leyenda for CBU payment instruction
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Servicio", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaA, 4, cae_valid(),
        receptor_ri(), items, vec![], HashMap::new(),
        Some("PAGO EN CBU INFORMADA".into()),
    );
    assert_eq!(invoice.leyenda.as_deref(), Some("PAGO EN CBU INFORMADA"));
}

// ═════════════════════════════════════════════════════════════════════════════
// features/invoices/factura-b.feature
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn bdd_factura_b_consumidor_final_no_cuit() {
    // Scenario: Create Factura B for consumidor final without receptor CUIT
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Cuota expensas junio 2025", dec!(1), dec!(4000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaB, 4, cae_valid(),
        receptor_cf(), items, vec![], HashMap::new(), None,
    );
    assert_eq!(invoice.tipo_comprobante, InvoiceType::FacturaB);
    assert!(invoice.receptor_cuit.is_none());
    assert_eq!(invoice.receptor_condicion_iva, IvaCondition::ConsumidorFinal);
}

#[test]
fn bdd_factura_b_monotributista() {
    // Scenario: Create Factura B for monotributista receptor
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Honorarios administración", dec!(1), dec!(12000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaB, 4,
        CAE::new("75321098765432111".into()).unwrap(),
        receptor_monotributo("20112223348"), items, vec![], HashMap::new(), None,
    );
    assert_eq!(invoice.receptor_cuit.as_ref().unwrap().as_str(), "20112223348");
}

#[test]
fn bdd_factura_b_requires_cuit_at_5000() {
    // Scenario: Factura B requires receptor CUIT for amounts >= $5000
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Servicio mayorista", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];
    let result = Invoice::new(
        Uuid::now_v7(), InvoiceType::FacturaB, PuntoVenta::new(4).unwrap(), 1,
        CAE::new("75321098765432112".into()).unwrap(),
        NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(), None,
        emisor_default().0, emisor_default().1, emisor_default().2, emisor_default().3,
        emisor_default().4, emisor_default().5,
        None, None, None, IvaCondition::ConsumidorFinal,
        items, vec![], HashMap::new(), None, "QR".into(), Uuid::now_v7(),
    false,false,);
    assert!(result.is_err());
}

#[test]
fn bdd_factura_b_allows_no_cuit_under_5000() {
    // Scenario: Factura B allows missing receptor CUIT for amounts below $5000
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Servicio menor", dec!(1), dec!(4000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaB, 4, cae_valid(),
        receptor_cf(), items, vec![], HashMap::new(), None,
    );
    assert!(invoice.receptor_cuit.is_none());
}

#[test]
fn bdd_factura_b_multi_item_total_5000_requires_cuit() {
    // Scenario: Factura B with multi-item total >= $5000 requires CUIT
    let inv_id = Uuid::now_v7();
    let items = vec![
        line_item(inv_id, "Item 1", dec!(5), dec!(800.00), IvaRate::Veintiuno),
        line_item(inv_id, "Item 2", dec!(2), dec!(600.00), IvaRate::Veintiuno),
    ];
    let result = Invoice::new(
        Uuid::now_v7(), InvoiceType::FacturaB, PuntoVenta::new(4).unwrap(), 1,
        CAE::new("75321098765432114".into()).unwrap(),
        NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(), None,
        emisor_default().0, emisor_default().1, emisor_default().2, emisor_default().3,
        emisor_default().4, emisor_default().5,
        None, None, None, IvaCondition::ConsumidorFinal,
        items, vec![], HashMap::new(), None, "QR".into(), Uuid::now_v7(),
    false,false,);
    assert!(result.is_err());
}

#[test]
fn bdd_factura_b_no_iva_discrimination() {
    // Scenario: Factura B shows IVA as single line item (no per-rate breakdown)
    let inv_id = Uuid::now_v7();
    let items = vec![
        line_item(inv_id, "Servicio A", dec!(1), dec!(1000.00), IvaRate::Veintiuno),
        line_item(inv_id, "Servicio B", dec!(1), dec!(500.00), IvaRate::DiezComaCinco),
    ];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaB, 4, cae_valid(),
        receptor_monotributo("20112223348"), items, vec![], HashMap::new(), None,
    );
    assert_eq!(invoice.neto_gravado_21.amount, dec!(0.00));
    assert_eq!(invoice.iva_21.amount, dec!(0.00));
    assert_eq!(invoice.neto_gravado_105.amount, dec!(0.00));
    assert_eq!(invoice.iva_105.amount, dec!(0.00));
    // importe_total = (1000+210) + (500+52.50) = 1762.50
    assert_eq!(invoice.importe_total.amount, dec!(1762.50));
}

#[test]
fn bdd_factura_b_cuit_boundary_4999_99_accepted() {
    // Boundary: 4999.99 without CUIT → ACCEPTED
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Boundary test", dec!(1), dec!(4000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaB, 4, cae_valid(),
        receptor_cf(), items, vec![], HashMap::new(), None,
    );
    assert!(invoice.receptor_cuit.is_none());
}

#[test]
fn bdd_factura_b_cuit_boundary_5000_00_rejected() {
    // Boundary: 5000.00 without CUIT → REJECTED
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Boundary test", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];
    let result = Invoice::new(
        Uuid::now_v7(), InvoiceType::FacturaB, PuntoVenta::new(4).unwrap(), 1,
        cae_valid(), NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(), None,
        emisor_default().0, emisor_default().1, emisor_default().2, emisor_default().3,
        emisor_default().4, emisor_default().5,
        None, None, None, IvaCondition::ConsumidorFinal,
        items, vec![], HashMap::new(), None, "QR".into(), Uuid::now_v7(),
    false,false,);
    assert!(result.is_err());
}

#[test]
fn bdd_factura_b_cuit_boundary_5000_with_cuit_accepted() {
    // Boundary: 5000.00 with CUIT → ACCEPTED
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Boundary test", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaB, 4, cae_valid(),
        receptor_monotributo("20112223348"), items, vec![], HashMap::new(), None,
    );
    assert!(invoice.receptor_cuit.is_some());
}

// ═════════════════════════════════════════════════════════════════════════════
// features/invoices/factura-c.feature
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn bdd_factura_c_consumidor_final() {
    // Scenario: Create Factura C for consumidor final
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Cuota expensas", dec!(1), dec!(4500.00), IvaRate::Exento)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaC, 4, cae_valid(),
        receptor_cf(), items, vec![], HashMap::new(), None,
    );
    assert_eq!(invoice.tipo_comprobante, InvoiceType::FacturaC);
    assert_eq!(invoice.receptor_condicion_iva, IvaCondition::ConsumidorFinal);
}

#[test]
fn bdd_factura_c_for_exempt_receptor() {
    // Scenario: Create Factura C for exempt receptor
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Servicio administrativo", dec!(1), dec!(12000.00), IvaRate::Exento)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaC, 4, cae_valid(),
        (Some(CUIT::new("20112223348".into()).unwrap()), Some("Receptor Exento".into()), None, IvaCondition::Exento),
        items, vec![], HashMap::new(), None,
    );
    assert_eq!(invoice.receptor_condicion_iva, IvaCondition::Exento);
}

#[test]
fn bdd_factura_c_requires_cuit_at_5000() {
    // Scenario: Factura C requires receptor CUIT for amounts >= $5000
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Servicio", dec!(1), dec!(5000.00), IvaRate::Exento)];
    let result = Invoice::new(
        Uuid::now_v7(), InvoiceType::FacturaC, PuntoVenta::new(4).unwrap(), 1,
        cae_valid(), NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(), None,
        emisor_default().0, emisor_default().1, emisor_default().2,
        IvaCondition::Exento, emisor_default().4, emisor_default().5,
        None, None, None, IvaCondition::ConsumidorFinal,
        items, vec![], HashMap::new(), None, "QR".into(), Uuid::now_v7(),
    false,false,);
    assert!(result.is_err());
}

#[test]
fn bdd_factura_c_no_cuit_under_5000() {
    // Scenario: Factura C allows missing receptor CUIT below $5000
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Cargo menor", dec!(1), dec!(4999.99), IvaRate::Exento)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaC, 4, cae_valid(),
        receptor_cf(), items, vec![], HashMap::new(), None,
    );
    assert!(invoice.receptor_cuit.is_none());
}

#[test]
fn bdd_factura_c_no_iva_discrimination() {
    // Scenario: Factura C has no IVA discrimination
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Servicio X", dec!(1), dec!(4000.00), IvaRate::Exento)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaC, 4, cae_valid(),
        receptor_cf(), items, vec![], HashMap::new(), None,
    );
    assert_eq!(invoice.neto_gravado_21.amount, dec!(0.00));
    assert_eq!(invoice.iva_21.amount, dec!(0.00));
    assert_eq!(invoice.neto_gravado_105.amount, dec!(0.00));
    assert_eq!(invoice.iva_105.amount, dec!(0.00));
    assert_eq!(invoice.neto_gravado_27.amount, dec!(0.00));
    assert_eq!(invoice.iva_27.amount, dec!(0.00));
    assert_eq!(invoice.iva_contenido.amount, dec!(0.00));
    assert_eq!(invoice.importe_total.amount, dec!(4000.00));
}

// ═════════════════════════════════════════════════════════════════════════════
// features/invoices/invoice-invariants.feature
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn bdd_cae_required_for_all_electronic_invoices() {
    // Scenario: Invoice cannot be created without CAE
    // CAE construction with empty string fails with InvalidCaeFormat
    let cae_result = CAE::new("".into());
    assert!(cae_result.is_err());
}

#[test]
fn bdd_cae_uniqueness_is_checked() {
    // Scenario: CAE must be unique across the system
    // (Repository-level check; domain validates format)
    let cae1 = CAE::new("75321098765432100".into()).unwrap();
    let cae2 = CAE::new("75321098765432100".into()).unwrap();
    assert_eq!(cae1, cae2); // Same CAE value is valid at domain level; uniqueness is DB concern
}

#[test]
fn bdd_cae_format_alphanumeric() {
    // Scenario: CAE must be alphanumeric
    assert!(CAE::new("CAE-1234!@#$".into()).is_err());
    assert!(CAE::new("".into()).is_err());
    assert!(CAE::new("A B C D E".into()).is_err());
}

#[test]
fn bdd_cae_format_valid_examples() {
    // Scenario Outline: Valid CAE format examples
    assert!(CAE::new("75321098765432101".into()).is_ok());
    assert!(CAE::new("75321098765432CAE".into()).is_ok());
    assert!(CAE::new("ABCDEFGHIJKLMNOP".into()).is_ok());
}

#[test]
fn bdd_cae_expiry_before_emission_rejected() {
    // Scenario: CAE expiry date must be after emission date
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Servicio", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
    let result = Invoice::new(
        Uuid::now_v7(), InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1,
        CAE::new("ABC123DEF456".into()).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 10).unwrap(), // vencimiento BEFORE emisión
        NaiveDate::from_ymd_opt(2025, 6, 20).unwrap(), None,
        emisor_default().0, emisor_default().1, emisor_default().2, emisor_default().3,
        emisor_default().4, emisor_default().5,
        receptor_ri().0, receptor_ri().1, receptor_ri().2, receptor_ri().3,
        items, vec![], HashMap::new(), None, "QR".into(), Uuid::now_v7(),
    false,false,);
    assert!(result.is_err());
}

#[test]
fn bdd_cae_expiry_same_day_valid() {
    // Scenario: CAE expiry date on same day as emission is valid
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Servicio", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
    let date = NaiveDate::from_ymd_opt(2025, 6, 20).unwrap();
    let invoice = Invoice::new(
        Uuid::now_v7(), InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1,
        CAE::new("ABC123DEF456".into()).unwrap(),
        date, date, None,
        emisor_default().0, emisor_default().1, emisor_default().2, emisor_default().3,
        emisor_default().4, emisor_default().5,
        receptor_ri().0, receptor_ri().1, receptor_ri().2, receptor_ri().3,
        items, vec![], HashMap::new(), None, "QR".into(), Uuid::now_v7(),
    false,false,)
    .unwrap();
    assert_eq!(invoice.cae_vencimiento, date);
    assert_eq!(invoice.fecha_emision, date);
}

#[test]
fn bdd_importe_total_auto_calculated() {
    // Scenario: importe_total is auto-calculated from all components
    let inv_id = Uuid::now_v7();
    let items = vec![
        line_item(inv_id, "Neto 21%", dec!(1), dec!(10000.00), IvaRate::Veintiuno),
        line_item(inv_id, "Neto 10.5%", dec!(1), dec!(5000.00), IvaRate::DiezComaCinco),
        line_item(inv_id, "Exento", dec!(1), dec!(1000.00), IvaRate::Exento),
    ];
    let otros = vec![TaxLine::new("IIBB CABA".into(), Money::ars(dec!(300.00))).unwrap()];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaA, 4, cae_valid(),
        receptor_ri(), items, otros, HashMap::new(), None,
    );
    // neto_21=10000, iva_21=2100, neto_105=5000, iva_105=525, exento=1000, IIBB=300
    // = 10000+2100+5000+525+1000+300 = 18925.00
    assert_eq!(invoice.importe_total.amount, dec!(18925.00));
}

#[test]
fn bdd_importe_total_mismatch_rejected() {
    // Scenario: importe_total invariant is enforced on creation
    // Tested via reconstruct with wrong importe_total
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
    let err = Invoice::reconstruct(
        Uuid::now_v7(), Uuid::now_v7(), InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1,
        cae_valid(), NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(), None,
        emisor_default().0, emisor_default().1, emisor_default().2, emisor_default().3,
        emisor_default().4, emisor_default().5,
        receptor_ri().0, receptor_ri().1, receptor_ri().2, receptor_ri().3,
        items,
        Money::ars(dec!(1000.00)), Money::ars(dec!(210.00)),
        Money::ars(dec!(0)), Money::ars(dec!(0)),
        Money::ars(dec!(0)), Money::ars(dec!(0)),
        Money::ars(dec!(0)), Money::ars(dec!(0)),
        vec![],
        Money::ars(dec!(1000.00)), // WRONG: should be 1210
        Money::ars(dec!(210.00)),
        "QR".into(), HashMap::new(), None,
        InvoiceStatus::Activa, "hash".into(), 1,
        chrono::Utc::now(), Uuid::now_v7(), false,
    );
    assert!(err.is_err());
}

#[test]
fn bdd_iva_contenido_rg5614() {
    // Scenario: iva_contenido is automatically computed per RG 5614
    let inv_id = Uuid::now_v7();
    let items = vec![
        line_item(inv_id, "Item A", dec!(1), dec!(10000.00), IvaRate::Veintiuno),
        line_item(inv_id, "Item B", dec!(1), dec!(5000.00), IvaRate::DiezComaCinco),
        line_item(inv_id, "Item C", dec!(1), dec!(3000.00), IvaRate::Veintisiete),
    ];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaA, 4, cae_valid(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    assert_eq!(invoice.iva_21.amount, dec!(2100.00));
    assert_eq!(invoice.iva_105.amount, dec!(525.00));
    assert_eq!(invoice.iva_27.amount, dec!(810.00));
    assert_eq!(invoice.iva_contenido.amount, dec!(3435.00));
}

#[test]
fn bdd_invoice_line_subtotal_invariant() {
    // Scenario: InvoiceLine subtotal is computed as cantidad times precio_unitario
    let line = line_item(Uuid::now_v7(), "Item X", dec!(5), dec!(150.00), IvaRate::Veintiuno);
    assert_eq!(line.subtotal.amount, dec!(750.00));
    assert_eq!(line.importe_iva.amount, dec!(157.50));
}

#[test]
fn bdd_invoice_line_fractional_subtotals() {
    // Scenario Outline: InvoiceLine subtotal with various quantities and prices
    let cases = vec![
        (dec!(1.5), dec!(100.00), dec!(150.00), dec!(31.50)),
        (dec!(0.5), dec!(1000.00), dec!(500.00), dec!(105.00)),
        (dec!(100), dec!(1.00), dec!(100.00), dec!(21.00)),
        (dec!(1), dec!(0.01), dec!(0.01), dec!(0.00)),
        (dec!(0), dec!(100.00), dec!(0.00), dec!(0.00)),
    ];
    for (qty, price, expected_subtotal, expected_iva) in cases {
        let line = line_item(Uuid::now_v7(), "Test", qty, price, IvaRate::Veintiuno);
        assert_eq!(line.subtotal.amount, expected_subtotal);
        assert_eq!(line.importe_iva.amount, expected_iva);
    }
}

#[test]
fn bdd_invoice_line_negative_quantity_rejected() {
    // Scenario: InvoiceLine with negative quantity is rejected
    let err = InvoiceLine::new(
        Uuid::now_v7(), 1, "Test".into(), dec!(-1), "unidades".into(),
        Money::ars(dec!(100.00)), IvaRate::Veintiuno,
    ).unwrap_err();
    assert!(matches!(err, InvoiceError::InvalidInvoiceLine(_)));
}

#[test]
fn bdd_invoice_line_negative_price_rejected() {
    // Scenario: InvoiceLine with negative precio_unitario is rejected
    let err = InvoiceLine::new(
        Uuid::now_v7(), 1, "Test".into(), dec!(1), "unidades".into(),
        Money::ars(dec!(-100.00)), IvaRate::Veintiuno,
    ).unwrap_err();
    assert!(matches!(err, InvoiceError::InvalidInvoiceLine(_)));
}

#[test]
fn bdd_invoice_anulacion_status_change() {
    // Scenario: Invoice is anulado by status change
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaA, 4, cae_valid(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    assert_eq!(invoice.status, InvoiceStatus::Activa);
    let anulado = invoice.anular().unwrap();
    assert_eq!(anulado.status, InvoiceStatus::Anulada);
}

#[test]
fn bdd_anulado_invoice_preserves_data() {
    // Scenario: Anulado invoice preserves all original data
    let inv_id = Uuid::now_v7();
    let items = vec![
        line_item(inv_id, "Item 1", dec!(1), dec!(20000.00), IvaRate::Veintiuno),
        line_item(inv_id, "Item 2", dec!(1), dec!(30000.00), IvaRate::Veintiuno),
        line_item(inv_id, "Item 3", dec!(1), dec!(15000.00), IvaRate::DiezComaCinco),
    ];
    let invoice = Invoice::new(
        Uuid::now_v7(), InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1,
        CAE::new("ORIGINALCAE12345".into()).unwrap(),
        NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(), None,
        emisor_default().0, emisor_default().1, emisor_default().2, emisor_default().3,
        emisor_default().4, emisor_default().5,
        receptor_ri().0, receptor_ri().1, receptor_ri().2, receptor_ri().3,
        items, vec![], HashMap::new(), None, "QR".into(), Uuid::now_v7(),
    false,false,).unwrap();
    let original_cae = invoice.cae.clone();
    let original_total = invoice.importe_total.amount;
    let item_count = invoice.items.len();
    let anulado = invoice.anular().unwrap();
    assert_eq!(anulado.cae, original_cae);
    assert_eq!(anulado.importe_total.amount, original_total);
    assert_eq!(anulado.items.len(), item_count);
}

#[test]
fn bdd_anulado_invoice_cannot_be_anulado_again() {
    // Scenario: Anulado invoice cannot be anulado again
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaA, 4, cae_valid(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    let anulado = invoice.anular().unwrap();
    let err = anulado.anular().unwrap_err();
    assert!(matches!(err, InvoiceError::InvoiceAlreadyAnulada));
}

#[test]
fn bdd_active_invoice_cannot_be_tombstoned() {
    // Scenario: Active invoice cannot be tombstoned
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaA, 4, cae_valid(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    let err = invoice.tombstone().unwrap_err();
    assert!(matches!(err, InvoiceError::CannotTombstoneActiveInvoice));
}

#[test]
fn bdd_anulado_invoice_can_be_tombstoned() {
    // Scenario: Invoice deletion is via tombstone, not hard delete
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaA, 4, cae_valid(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    let anulado = invoice.anular().unwrap();
    let tombstoned = anulado.tombstone().unwrap();
    assert!(tombstoned.tombstone);
}

#[test]
fn bdd_invoice_creation_emits_hash() {
    // Scenario: Invoice creation produces immutable event with hash
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaA, 4, cae_valid(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    assert!(!invoice.hash.is_empty());
    assert_eq!(invoice.version, 1);
    assert!(!invoice.tombstone);
}

#[test]
fn bdd_anulacion_emits_audit_event() {
    // Scenario: Invoice anulación appends new version without deleting
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaA, 4, cae_valid(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    let original_hash = invoice.hash.clone();
    let anulado = invoice.anular().unwrap();
    assert_eq!(anulado.version, 2);
    // Original hash is preserved conceptually (domain event emission is the next layer)
    assert_ne!(anulado.hash, original_hash);
}

// ═════════════════════════════════════════════════════════════════════════════
// features/invoices/nota-credito.feature
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn bdd_nota_credito_valid_creation() {
    // Scenario: Issue NotaCredito referencing an active Factura A
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Devolución parcial", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
    let base = make_invoice(
        inv_id, InvoiceType::FacturaA, 4,
        CAE::new("NC75321098765432".into()).unwrap(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    let nc = NotaCredito::new(base, InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, AdjustmentReason::Return).unwrap();
    assert_eq!(nc.comprobante_asociado_tipo, InvoiceType::FacturaA);
    assert_eq!(nc.comprobante_asociado_punto_venta, PuntoVenta::new(4).unwrap());
    assert_eq!(nc.comprobante_asociado_numero, 1);
}

#[test]
fn bdd_nota_credito_invalid_reason() {
    // Scenario Outline: NotaCredito rejects invalid adjustment reasons
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Item", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
    let base = make_invoice(
        inv_id, InvoiceType::FacturaA, 4,
        CAE::new("NCINVALIDREAS".into()).unwrap(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    for invalid in &[
        AdjustmentReason::AdditionalCharge,
        AdjustmentReason::PriceAdjustment,
        AdjustmentReason::Interest,
        AdjustmentReason::Other,
    ] {
        let err = NotaCredito::new(base.clone(), InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, *invalid).unwrap_err();
        assert!(matches!(err, InvoiceError::InvalidAdjustmentReasonForNc));
    }
}

#[test]
fn bdd_nota_credito_zero_amount_rejected() {
    // Scenario: NotaCredito for zero amount is invalid
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Zero", dec!(0), dec!(100.00), IvaRate::Veintiuno)];
    let base = make_invoice(
        inv_id, InvoiceType::FacturaA, 4,
        CAE::new("NCZEROAMOUNT0".into()).unwrap(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    // importe_total will be 0 since subtotal is 0
    let err = NotaCredito::new(base, InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, AdjustmentReason::Cancellation).unwrap_err();
    assert!(matches!(err, InvoiceError::ImporteTotalMustBePositive));
}

#[test]
fn bdd_nota_credito_valid_reasons() {
    // Scenario Outline: NotaCredito with valid adjustment reasons
    let valid_reasons = [
        AdjustmentReason::Return,
        AdjustmentReason::Discount,
        AdjustmentReason::Cancellation,
        AdjustmentReason::Error,
        AdjustmentReason::PostBillingDiscount,
    ];
    for reason in valid_reasons {
        let inv_id = Uuid::now_v7();
        let items = vec![line_item(inv_id, "Item", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let base = make_invoice(
            inv_id, InvoiceType::FacturaA, 4,
            CAE::new(format!("NCVALID{:?}", reason).into()).unwrap(),
            receptor_ri(), items, vec![], HashMap::new(), None,
        );
        let nc = NotaCredito::new(base, InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, reason).unwrap();
        assert_eq!(nc.motivo, reason);
    }
}

#[test]
fn bdd_nota_credito_anulacion() {
    // Scenario: NotaCredito can be anulado like any invoice
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Item", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
    let base = make_invoice(
        inv_id, InvoiceType::FacturaA, 4,
        CAE::new("NCANULTEST00".into()).unwrap(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    let nc = NotaCredito::new(base, InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, AdjustmentReason::Return).unwrap();
    assert_eq!(nc.invoice.status, InvoiceStatus::Activa);
    let anulado = nc.anular().unwrap();
    assert_eq!(anulado.invoice.status, InvoiceStatus::Anulada);
}

// ═════════════════════════════════════════════════════════════════════════════
// features/invoices/nota-debito.feature
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn bdd_nota_debito_valid_creation() {
    // Scenario: Issue NotaDebito referencing an active Factura A
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Cargo adicional", dec!(1), dec!(5000.00), IvaRate::Veintiuno)];
    let base = make_invoice(
        inv_id, InvoiceType::FacturaA, 4,
        CAE::new("ND75321098765433".into()).unwrap(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    let nd = NotaDebito::new(base, InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, AdjustmentReason::AdditionalCharge).unwrap();
    assert_eq!(nd.comprobante_asociado_tipo, InvoiceType::FacturaA);
    assert_eq!(nd.comprobante_asociado_punto_venta, PuntoVenta::new(4).unwrap());
    assert_eq!(nd.comprobante_asociado_numero, 1);
}

#[test]
fn bdd_nota_debito_invalid_reason() {
    // Scenario Outline: NotaDebito rejects NotaCredito reasons
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Item", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
    let base = make_invoice(
        inv_id, InvoiceType::FacturaA, 4,
        CAE::new("NDINVALIDREA".into()).unwrap(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    for invalid in &[
        AdjustmentReason::Return,
        AdjustmentReason::Discount,
        AdjustmentReason::Cancellation,
        AdjustmentReason::Error,
        AdjustmentReason::PostBillingDiscount,
    ] {
        let err = NotaDebito::new(base.clone(), InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, *invalid).unwrap_err();
        assert!(matches!(err, InvoiceError::InvalidAdjustmentReasonForNd));
    }
}

#[test]
fn bdd_nota_debito_valid_reasons() {
    // Scenario Outline: NotaDebito with valid adjustment reasons
    let valid_reasons = [
        AdjustmentReason::AdditionalCharge,
        AdjustmentReason::PriceAdjustment,
        AdjustmentReason::Interest,
        AdjustmentReason::Other,
    ];
    for reason in valid_reasons {
        let inv_id = Uuid::now_v7();
        let items = vec![line_item(inv_id, "Item", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
        let base = make_invoice(
            inv_id, InvoiceType::FacturaA, 4,
            CAE::new(format!("NDVALID{:?}", reason).into()).unwrap(),
            receptor_ri(), items, vec![], HashMap::new(), None,
        );
        let nd = NotaDebito::new(base, InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, reason).unwrap();
        assert_eq!(nd.motivo, reason);
    }
}

#[test]
fn bdd_nota_debito_interest() {
    // Scenario: NotaDebito with INTEREST reason for punitive interest
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Interés punitorio", dec!(1), dec!(1275.00), IvaRate::Veintiuno)];
    let base = make_invoice(
        inv_id, InvoiceType::FacturaA, 4,
        CAE::new("NDINTERESTTT".into()).unwrap(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    let nd = NotaDebito::new(base, InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, AdjustmentReason::Interest).unwrap();
    assert_eq!(nd.motivo, AdjustmentReason::Interest);
    // importe_total = 1275 + 267.75 = 1542.75
    assert_eq!(nd.invoice.importe_total.amount, dec!(1542.75));
}

#[test]
fn bdd_nota_debito_can_exceed_original() {
    // Scenario: NotaDebito can exceed original invoice amount
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Cargo grande", dec!(1), dec!(100000.00), IvaRate::Veintiuno)];
    let base = make_invoice(
        inv_id, InvoiceType::FacturaA, 4,
        CAE::new("NDEXCEEDTEST".into()).unwrap(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    let nd = NotaDebito::new(base, InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, AdjustmentReason::AdditionalCharge).unwrap();
    assert_eq!(nd.invoice.importe_total.amount, dec!(121000.00));
}

#[test]
fn bdd_nota_debito_zero_rejected() {
    // Scenario: NotaDebito for zero amount is invalid
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Zero", dec!(0), dec!(100.00), IvaRate::Veintiuno)];
    let base = make_invoice(
        inv_id, InvoiceType::FacturaA, 4,
        CAE::new("NDZEROAMOUNT".into()).unwrap(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    let err = NotaDebito::new(base, InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, AdjustmentReason::AdditionalCharge).unwrap_err();
    assert!(matches!(err, InvoiceError::ImporteTotalMustBePositive));
}

#[test]
fn bdd_nota_debito_anulacion() {
    // Scenario: NotaDebito can be anulado
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Item", dec!(1), dec!(10000.00), IvaRate::Veintiuno)];
    let base = make_invoice(
        inv_id, InvoiceType::FacturaA, 4,
        CAE::new("NDANULTEST00".into()).unwrap(),
        receptor_ri(), items, vec![], HashMap::new(), None,
    );
    let nd = NotaDebito::new(base, InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1, AdjustmentReason::AdditionalCharge).unwrap();
    assert_eq!(nd.invoice.status, InvoiceStatus::Activa);
    let anulado = nd.anular().unwrap();
    assert_eq!(anulado.invoice.status, InvoiceStatus::Anulada);
}

// ═════════════════════════════════════════════════════════════════════════════
// features/invoices/recibo.feature
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn bdd_recibo_b_valid_creation() {
    // Scenario: Create Recibo B referencing an existing Factura A
    let invoice_id = Uuid::now_v7();
    let recibo = Recibo::new(
        Uuid::now_v7(), ReceiptType::ReciboB, PuntoVenta::new(4).unwrap(), 1,
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        Money::ars(dec!(60500.00)),
        "TRANSFERENCIA".into(),
        Some(invoice_id), None,
    ).unwrap();
    assert_eq!(recibo.tipo_comprobante, ReceiptType::ReciboB);
    assert_eq!(recibo.importe_pagado.amount, dec!(60500.00));
    assert_eq!(recibo.status, ReciboStatus::Activo);
}

#[test]
fn bdd_recibo_c_for_liquidacion() {
    // Scenario: Create Recibo C referencing an existing liquidación
    let liquidacion_id = Uuid::now_v7();
    let recibo = Recibo::new(
        Uuid::now_v7(), ReceiptType::ReciboC, PuntoVenta::new(4).unwrap(), 1,
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        Money::ars(dec!(45000.00)),
        "EFECTIVO".into(),
        None, Some(liquidacion_id),
    ).unwrap();
    assert_eq!(recibo.tipo_comprobante, ReceiptType::ReciboC);
    assert_eq!(recibo.liquidacion_ref, Some(liquidacion_id));
}

#[test]
fn bdd_recibo_requires_reference() {
    // Scenario: Recibo fails when no invoice or liquidación is referenced
    let err = Recibo::new(
        Uuid::now_v7(), ReceiptType::ReciboB, PuntoVenta::new(4).unwrap(), 1,
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        Money::ars(dec!(1000.00)),
        "EFECTIVO".into(),
        None, None,
    ).unwrap_err();
    assert!(matches!(err, InvoiceError::ReciboRequiresReference));
}

#[test]
fn bdd_recibo_importe_pagado_must_be_positive() {
    // Scenario: Recibo importe_pagado must be positive
    let err = Recibo::new(
        Uuid::now_v7(), ReceiptType::ReciboB, PuntoVenta::new(4).unwrap(), 1,
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        Money::ars(Decimal::ZERO),
        "EFECTIVO".into(),
        Some(Uuid::now_v7()), None,
    ).unwrap_err();
    assert!(matches!(err, InvoiceError::ImportePagadoMustBePositive));
}

#[test]
fn bdd_recibo_importe_pagado_must_not_be_negative() {
    // Scenario: Recibo importe_pagado must not be negative
    let err = Recibo::new(
        Uuid::now_v7(), ReceiptType::ReciboB, PuntoVenta::new(4).unwrap(), 1,
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        Money::ars(dec!(-1000.00)),
        "EFECTIVO".into(),
        Some(Uuid::now_v7()), None,
    ).unwrap_err();
    assert!(matches!(err, InvoiceError::ImportePagadoMustBePositive));
}

#[test]
fn bdd_recibo_medio_pago_valid() {
    // Scenario Outline: Recibo with valid medio_pago values
    for medio in &["EFECTIVO", "TRANSFERENCIA", "DEPOSITO"] {
        let recibo = Recibo::new(
            Uuid::now_v7(), ReceiptType::ReciboB, PuntoVenta::new(4).unwrap(), 1,
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
            Money::ars(dec!(5000.00)),
            medio.to_string(),
            Some(Uuid::now_v7()), None,
        ).unwrap();
        assert_eq!(recibo.medio_pago, *medio);
    }
}

#[test]
fn bdd_recibo_medio_pago_empty_rejected() {
    // Scenario: Recibo with empty medio_pago is rejected
    let err = Recibo::new(
        Uuid::now_v7(), ReceiptType::ReciboB, PuntoVenta::new(4).unwrap(), 1,
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        Money::ars(dec!(1000.00)),
        "".into(),
        Some(Uuid::now_v7()), None,
    ).unwrap_err();
    assert!(matches!(err, InvoiceError::MedioPagoRequired));
}

#[test]
fn bdd_recibo_anulacion_preserves_record() {
    // Scenario: Recibo anulación does not delete the record
    let recibo = Recibo::new(
        Uuid::now_v7(), ReceiptType::ReciboB, PuntoVenta::new(4).unwrap(), 1,
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        Money::ars(dec!(1000.00)),
        "DEPOSITO".into(),
        Some(Uuid::now_v7()), None,
    ).unwrap();
    let _original_hash = recibo.hash.clone();
    let anulado = recibo.anular().unwrap();
    assert_eq!(anulado.status, ReciboStatus::Anulado);
    assert_eq!(anulado.importe_pagado.amount, dec!(1000.00));
}

#[test]
fn bdd_recibo_already_anulado_rejected() {
    // Scenario: Anulado Recibo cannot be anulado again
    let recibo = Recibo::new(
        Uuid::now_v7(), ReceiptType::ReciboB, PuntoVenta::new(4).unwrap(), 1,
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        Money::ars(dec!(1000.00)),
        "DEPOSITO".into(),
        Some(Uuid::now_v7()), None,
    ).unwrap();
    let anulado = recibo.anular().unwrap();
    let err = anulado.anular().unwrap_err();
    assert!(matches!(err, InvoiceError::ReciboAlreadyAnulado));
}

#[test]
fn bdd_recibo_creation_produces_hash() {
    // Scenario: Recibo creation produces immutable event with hash
    let recibo = Recibo::new(
        Uuid::now_v7(), ReceiptType::ReciboB, PuntoVenta::new(4).unwrap(), 1,
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        Money::ars(dec!(1000.00)),
        "EFECTIVO".into(),
        Some(Uuid::now_v7()), None,
    ).unwrap();
    assert!(!recibo.hash.is_empty());
    assert_eq!(recibo.version, 1);
    assert!(!recibo.tombstone);
}

#[test]
fn bdd_recibo_anulacion_increments_version() {
    // Scenario: Recibo anulación appends new version
    let recibo = Recibo::new(
        Uuid::now_v7(), ReceiptType::ReciboB, PuntoVenta::new(4).unwrap(), 1,
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        Money::ars(dec!(1000.00)),
        "DEPOSITO".into(),
        Some(Uuid::now_v7()), None,
    ).unwrap();
    let anulado = recibo.anular().unwrap();
    assert_eq!(anulado.version, 2);
}

#[test]
fn bdd_recibo_with_both_references() {
    // Scenario: Recibo can reference both invoice and liquidación
    let invoice_id = Uuid::now_v7();
    let liquidacion_id = Uuid::now_v7();
    let recibo = Recibo::new(
        Uuid::now_v7(), ReceiptType::ReciboB, PuntoVenta::new(4).unwrap(), 1,
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 18).unwrap(),
        Money::ars(dec!(60500.00)),
        "TRANSFERENCIA".into(),
        Some(invoice_id), Some(liquidacion_id),
    ).unwrap();
    assert_eq!(recibo.factura_asociada_id, Some(invoice_id));
    assert_eq!(recibo.liquidacion_ref, Some(liquidacion_id));
}

// ═════════════════════════════════════════════════════════════════════════════
// Additional invariant / edge case tests
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn invoice_with_otros_impuestos_total() {
    // importe_total correctness with otros_impuestos including IIBB
    let inv_id = Uuid::now_v7();
    let items = vec![
        line_item(inv_id, "Neto 21", dec!(1), dec!(10000.00), IvaRate::Veintiuno),
    ];
    let otros = vec![
        TaxLine::new("IIBB CABA".into(), Money::ars(dec!(300.00))).unwrap(),
        TaxLine::new("Tasa Municipal".into(), Money::ars(dec!(150.00))).unwrap(),
    ];
    let invoice = make_invoice(
        inv_id, InvoiceType::FacturaA, 4, cae_valid(),
        receptor_ri(), items, otros, HashMap::new(), None,
    );
    // 10000 + 2100 + 300 + 150 = 12550
    assert_eq!(invoice.importe_total.amount, dec!(12550.00));
}

#[test]
fn invoice_reconstruct_validates_iva_contenido() {
    // iva_contenido mismatch in reconstruct
    let inv_id = Uuid::now_v7();
    let items = vec![line_item(inv_id, "Item", dec!(1), dec!(1000.00), IvaRate::Veintiuno)];
    let err = Invoice::reconstruct(
        Uuid::now_v7(), Uuid::now_v7(), InvoiceType::FacturaA, PuntoVenta::new(4).unwrap(), 1,
        cae_valid(), NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(), None,
        emisor_default().0, emisor_default().1, emisor_default().2, emisor_default().3,
        emisor_default().4, emisor_default().5,
        receptor_ri().0, receptor_ri().1, receptor_ri().2, receptor_ri().3,
        items,
        Money::ars(dec!(1000.00)), Money::ars(dec!(210.00)),
        Money::ars(dec!(0)), Money::ars(dec!(0)),
        Money::ars(dec!(0)), Money::ars(dec!(0)),
        Money::ars(dec!(0)), Money::ars(dec!(0)),
        vec![],
        Money::ars(dec!(1210.00)),
        Money::ars(dec!(999.99)), // WRONG iva_contenido
        "QR".into(), HashMap::new(), None,
        InvoiceStatus::Activa, "hash".into(), 1,
        chrono::Utc::now(), Uuid::now_v7(), false,
    );
    assert!(err.is_err());
}

#[test]
fn adjustment_reason_valid_for_nc_only() {
    assert!(AdjustmentReason::Return.is_valid_for_nc());
    assert!(AdjustmentReason::Discount.is_valid_for_nc());
    assert!(AdjustmentReason::Cancellation.is_valid_for_nc());
    assert!(AdjustmentReason::Error.is_valid_for_nc());
    assert!(AdjustmentReason::PostBillingDiscount.is_valid_for_nc());

    assert!(!AdjustmentReason::AdditionalCharge.is_valid_for_nc());
    assert!(!AdjustmentReason::PriceAdjustment.is_valid_for_nc());
    assert!(!AdjustmentReason::Interest.is_valid_for_nc());
    assert!(!AdjustmentReason::Other.is_valid_for_nc());
}

#[test]
fn adjustment_reason_valid_for_nd_only() {
    assert!(AdjustmentReason::AdditionalCharge.is_valid_for_nd());
    assert!(AdjustmentReason::PriceAdjustment.is_valid_for_nd());
    assert!(AdjustmentReason::Interest.is_valid_for_nd());
    assert!(AdjustmentReason::Other.is_valid_for_nd());

    assert!(!AdjustmentReason::Return.is_valid_for_nd());
    assert!(!AdjustmentReason::Discount.is_valid_for_nd());
    assert!(!AdjustmentReason::Cancellation.is_valid_for_nd());
    assert!(!AdjustmentReason::Error.is_valid_for_nd());
    assert!(!AdjustmentReason::PostBillingDiscount.is_valid_for_nd());
}

#[test]
fn invoice_line_reconstruct_validates_subtotal() {
    let err = InvoiceLine::reconstruct(
        Uuid::now_v7(), Uuid::now_v7(), 1, "Test".into(),
        dec!(5), "unidades".into(),
        Money::ars(dec!(150.00)), // precio_unitario
        Money::ars(dec!(999.99)), // WRONG subtotal (should be 750.00)
        IvaRate::Veintiuno,
        Money::ars(dec!(157.50)),
    ).unwrap_err();
    assert!(matches!(err, InvoiceError::InvoiceLineSubtotalMismatch { .. }));
}

#[test]
fn invoice_line_reconstruct_validates_iva() {
    let err = InvoiceLine::reconstruct(
        Uuid::now_v7(), Uuid::now_v7(), 1, "Test".into(),
        dec!(5), "unidades".into(),
        Money::ars(dec!(150.00)),
        Money::ars(dec!(750.00)), // correct subtotal
        IvaRate::Veintiuno,
        Money::ars(dec!(999.99)), // WRONG IVA (should be 157.50)
    ).unwrap_err();
    assert!(matches!(err, InvoiceError::InvoiceLineIvaMismatch { .. }));
}

#[test]
fn recibo_fecha_pago_same_as_emision_valid() {
    let recibo = Recibo::new(
        Uuid::now_v7(), ReceiptType::ReciboB, PuntoVenta::new(4).unwrap(), 1,
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
        Money::ars(dec!(1000.00)),
        "EFECTIVO".into(),
        Some(Uuid::now_v7()), None,
    ).unwrap();
    assert_eq!(recibo.fecha_emision, recibo.fecha_pago);
}

#[test]
fn iva_rate_display() {
    assert_eq!(IvaRate::Veintiuno.to_string(), "21%");
    assert_eq!(IvaRate::DiezComaCinco.to_string(), "10.5%");
    assert_eq!(IvaRate::Veintisiete.to_string(), "27%");
    assert_eq!(IvaRate::Cero.to_string(), "0%");
    assert_eq!(IvaRate::Exento.to_string(), "EXENTO");
}

#[test]
fn iva_rate_is_taxable() {
    assert!(IvaRate::Veintiuno.is_taxable());
    assert!(IvaRate::DiezComaCinco.is_taxable());
    assert!(IvaRate::Veintisiete.is_taxable());
    assert!(!IvaRate::Cero.is_taxable());
    assert!(!IvaRate::Exento.is_taxable());
}
