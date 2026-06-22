use cesar::shared::auth::{create_token, validate_token, UserRole};

#[test]
fn admin_role_to_string() {
    assert_eq!(UserRole::Admin.to_string(), "ADMIN");
}

#[test]
fn accountant_role_to_string() {
    assert_eq!(UserRole::Accountant.to_string(), "ACCOUNTANT");
}

#[test]
fn all_roles_roundtrip_via_string() {
    for role in &[UserRole::Admin, UserRole::Accountant] {
        let s = role.to_string();
        let parsed: UserRole = s.parse().unwrap();
        assert_eq!(*role, parsed);
    }
}

#[test]
fn token_contains_all_claims() {
    let user_id = uuid::Uuid::now_v7();
    let consorcio_id = Some(uuid::Uuid::now_v7());
    let secret = "test-secret-jwt";

    let token = create_token(user_id, "admin1", &UserRole::Admin, consorcio_id, secret)
        .expect("create token");

    let claims = validate_token(&token, secret).expect("validate token");

    assert_eq!(claims.sub, user_id);
    assert_eq!(claims.username, "admin1");
    assert_eq!(claims.role, "ADMIN");
    assert_eq!(claims.consorcio_id, consorcio_id);
    assert!(claims.exp > claims.iat);
    assert!(!claims.jti.is_empty());
}

#[test]
fn token_without_consorcio_stores_none() {
    let user_id = uuid::Uuid::now_v7();
    let secret = "secret";

    let token = create_token(user_id, "a", &UserRole::Accountant, None, secret).unwrap();
    let claims = validate_token(&token, secret).unwrap();

    assert_eq!(claims.consorcio_id, None);
}
