mod common;

use loader::{api::Session, remember};
use loader_api::{
    CatalogItemDto, CatalogResponse, ClientRoute, EndpointConfig,
    client::{ApiClient, ApiError},
};

#[test]
fn parses_catalog_without_payload() {
    let data = CatalogResponse {
        role: "cue".into(),
        items: vec![CatalogItemDto {
            id: "abc".into(),
            title: "Test".into(),
            available: true,
            has_scripts: false,
        }],
        portal_path: Some("/u/tester/0123456789abcdef01234567".into()),
    };
    let session = Session::default().apply_catalog(data).unwrap();
    assert!(session.items["abc"].available);
    assert_eq!(session.items["abc"].title, "Test");
    assert_eq!(
        session.portal_path.as_deref(),
        Some("/u/tester/0123456789abcdef01234567")
    );
}

#[test]
fn insecure_remote_endpoint_is_rejected_before_credentials_are_sent() {
    let api = ApiClient::new(
        EndpointConfig::from_origin("http://example.invalid"),
        "test".into(),
    );
    let response = api.call::<_, serde_json::Value>(
        ClientRoute::Login,
        "",
        &serde_json::json!({"nick":"reader","password":"dummy-password"}),
    );
    assert_eq!(response, Err(ApiError::InvalidEndpoint));
}

#[test]
fn remember_uses_credential_store_and_rejects_invalid_records() {
    let entry = common::mock_keyring_entry();
    assert!(remember::load_in(&entry).unwrap().is_none());
    let token = "a".repeat(64);
    remember::save_in(&entry, "reader", &token).unwrap();
    let loaded = remember::load_in(&entry).unwrap().unwrap();
    assert_eq!(loaded.nick, "reader");
    assert_eq!(loaded.token, token);
    assert!(remember::save_in(&entry, "reader", "short").is_err());
    entry
        .set_password(r#"{"nick":"reader","token":"short"}"#)
        .unwrap();
    assert!(remember::load_in(&entry).is_err());
    assert!(remember::load_in(&entry).unwrap().is_none());
    remember::save_in(&entry, "reader", &token).unwrap();
    remember::clear_in(&entry).unwrap();
    remember::clear_in(&entry).unwrap();
    assert!(remember::load_in(&entry).unwrap().is_none());
}

#[test]
fn remember_reports_keyring_errors_without_a_file_fallback() {
    let entry = common::mock_keyring_entry();
    entry
        .get_credential()
        .downcast_ref::<keyring::mock::MockCredential>()
        .unwrap()
        .set_error(keyring::Error::NoEntry);
    assert!(remember::save_in(&entry, "reader", &"a".repeat(64)).is_err());
    assert!(remember::load_in(&entry).unwrap().is_none());
}

#[test]
#[ignore = "requires an unlocked desktop credential store"]
fn system_credential_store_roundtrip() {
    let account = format!("test-{}", std::process::id());
    let entry = keyring::Entry::new("Loader security test", &account).unwrap();
    let token = "b".repeat(64);
    remember::save_in(&entry, "test-user", &token).unwrap();
    let result = remember::load_in(&entry);
    let cleanup = remember::clear_in(&entry);
    assert_eq!(result.unwrap().unwrap().token, token);
    cleanup.unwrap();
    assert!(remember::load_in(&entry).unwrap().is_none());
}
