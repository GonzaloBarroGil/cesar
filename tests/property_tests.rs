use cesar::shared::types::{CUIT, Percentage, YYYYMM, Money};
use proptest::prelude::*;
use rust_decimal::Decimal;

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
