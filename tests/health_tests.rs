use cesar::shared::health;

#[test]
fn health_response_serializes_to_json() {
    let resp = health::HealthResponse {
        status: "ok".into(),
        dependencies: health::HealthDependencies {
            postgres: "ok".into(),
            redis: "ok".into(),
            nats: "ok".into(),
        },
    };

    let json = serde_json::to_value(&resp).expect("serialize");
    assert_eq!(json["status"], "ok");
    assert_eq!(json["dependencies"]["postgres"], "ok");
    assert_eq!(json["dependencies"]["redis"], "ok");
    assert_eq!(json["dependencies"]["nats"], "ok");
}

#[test]
fn health_response_degraded() {
    let resp = health::HealthResponse {
        status: "degraded".into(),
        dependencies: health::HealthDependencies {
            postgres: "unhealthy".into(),
            redis: "ok".into(),
            nats: "ok".into(),
        },
    };

    let json = serde_json::to_string(&resp).expect("serialize");
    assert!(json.contains("degraded"));
    assert!(json.contains("unhealthy"));
}
