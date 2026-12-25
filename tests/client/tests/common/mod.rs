#![allow(dead_code)]

use loader::api::{Wake, client};
use loader_api::AdminRoute;
use serde_json::Value;
use std::sync::Arc;

pub fn noop_wake() -> Wake {
    Arc::new(|| {})
}

pub fn admin_post(route: AdminRoute, token: &str, input: Value) -> Value {
    client()
        .call_op(route.as_str(), token, &input)
        .expect("admin call")
}

pub fn mock_keyring_entry() -> keyring::Entry {
    keyring::Entry::new_with_credential(Box::new(keyring::mock::MockCredential::default()))
}
