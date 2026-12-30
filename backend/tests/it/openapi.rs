use serde_json::Value;
use std::collections::BTreeSet;

const COMMITTED: &str = include_str!("../../../docs/openapi.json");
const ROUTER: &str = include_str!("../../src/http.rs");
const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

#[test]
fn openapi_file_matches_code() {
    assert!(
        app::openapi::schema_json().unwrap() == COMMITTED,
        "обновите файл: cargo run -- openapi > ../docs/openapi.json"
    );
}

#[test]
fn openapi_describes_every_route() {
    // Axum не отдаёт список маршрутов, поэтому он читается из кода роутера.
    let mut routes = BTreeSet::new();
    for chunk in ROUTER.split(".route(").skip(1) {
        let mut parts = chunk.splitn(3, '"');
        let path = parts.nth(1).unwrap();
        let handlers = parts.next().unwrap().replace("crate::", " ");
        for method in METHODS {
            if handlers.contains(&format!("{method}(")) {
                routes.insert(format!("{method} {path}"));
            }
        }
    }
    assert!(routes.remove("get /api/openapi.json"));

    let schema: Value = serde_json::from_str(COMMITTED).unwrap();
    let mut described = BTreeSet::new();
    for (path, item) in schema["paths"].as_object().unwrap() {
        for method in item.as_object().unwrap().keys() {
            described.insert(format!("{method} {path}"));
        }
    }
    assert_eq!(routes, described);
    assert_eq!(routes.len(), 19);
}
