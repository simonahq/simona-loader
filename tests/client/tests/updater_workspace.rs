use loader::api::TempWorkspace;
use loader::updater::{is_same_binary, sha256_file, validate_update_url};

#[test]
fn rejects_invalid_update_urls() {
    assert!(validate_update_url("/update/linux/abcdef0123456789abcdef0123456789?k=0123"));
    assert!(!validate_update_url("https://evil.example/update/linux/abc"));
    assert!(!validate_update_url("/raw/linux/abc"));
    assert!(!validate_update_url("/update/../secret"));
    assert!(!validate_update_url("//evil.example/update/linux/abc"));
    assert!(!validate_update_url("/update/linux/abc\\def"));
    assert!(!validate_update_url("/update/linux/abc@evil"));
    assert!(!validate_update_url("/update/linux/abc def"));
}

#[test]
fn is_same_binary_detects_matching_sha256_and_prevents_update_loop() {
    let bin = std::env::temp_dir().join(format!("loader-sha-test-{}", std::process::id()));
    std::fs::write(&bin, b"simona-loader-binary-payload").unwrap();
    let sha = sha256_file(&bin).unwrap();
    assert!(is_same_binary(&bin, &sha));
    assert!(is_same_binary(&bin, &sha.to_uppercase()));
    assert!(!is_same_binary(&bin, &"0".repeat(64)));
    let _ = std::fs::remove_file(&bin);
}

#[test]
fn workspaces_are_private_unique_and_removed() {
    let a = TempWorkspace::create().unwrap();
    let b = TempWorkspace::create().unwrap();
    assert_ne!(a.dir, b.dir);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&a.dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
    let path = a.dir.clone();
    std::fs::write(path.join("example.txt"), "test").unwrap();
    drop(a);
    assert!(!path.exists());
}
