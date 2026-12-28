#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::process::Command;
use tempfile::TempDir;

fn cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_appdock-cli")
}

#[test]
fn cli_catalog_lifecycle_offline_and_gpl_gate() {
    let dir = TempDir::new().unwrap();
    let cats_dir = dir.path().join("catalogs");

    // 1. Offline catalog list succeeds with embedded Apache-2.0 baseline.
    let list = Command::new(cli_bin())
        .args([
            "--catalogs-dir",
            cats_dir.to_str().unwrap(),
            "catalog",
            "list",
        ])
        .output()
        .unwrap();
    assert!(list.status.success());
    let stdout = String::from_utf8_lossy(&list.stdout);
    assert!(stdout.contains("Apache-2.0"));

    // 2. Import local UAD-NG JSON WITHOUT `--ack-gpl` MUST fail.
    let uad1 = dir.path().join("uad_v1.json");
    std::fs::write(
        &uad1,
        r#"{"com.test.bloat":{"list":"Oem","description":"Test v1","removal":"Recommended"}}"#,
    )
    .unwrap();
    let fail = Command::new(cli_bin())
        .args([
            "--catalogs-dir",
            cats_dir.to_str().unwrap(),
            "catalog",
            "import-uad",
            uad1.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!fail.status.success());

    // 3. Import with `--ack-gpl` succeeds, then v2 + rollback restores v1.
    let ok1 = Command::new(cli_bin())
        .args([
            "--catalogs-dir",
            cats_dir.to_str().unwrap(),
            "catalog",
            "import-uad",
            uad1.to_str().unwrap(),
            "--ack-gpl",
        ])
        .output()
        .unwrap();
    assert!(ok1.status.success());

    let uad2 = dir.path().join("uad_v2.json");
    std::fs::write(
        &uad2,
        r#"{"com.test.bloat2":{"list":"Oem","description":"Test v2","removal":"Advanced"}}"#,
    )
    .unwrap();
    let ok2 = Command::new(cli_bin())
        .args([
            "--catalogs-dir",
            cats_dir.to_str().unwrap(),
            "catalog",
            "import-uad",
            uad2.to_str().unwrap(),
            "--ack-gpl",
        ])
        .output()
        .unwrap();
    assert!(ok2.status.success());

    let rb = Command::new(cli_bin())
        .args([
            "--catalogs-dir",
            cats_dir.to_str().unwrap(),
            "catalog",
            "rollback-external",
        ])
        .output()
        .unwrap();
    assert!(rb.status.success());
    assert!(String::from_utf8_lossy(&rb.stdout).contains("local-uad_v1.json"));
}

#[test]
fn cli_apply_refuses_mutation_without_explicit_confirm_flag() {
    let dir = TempDir::new().unwrap();
    let out = Command::new(cli_bin())
        .args([
            "--catalogs-dir",
            dir.path().to_str().unwrap(),
            "apply",
            "--action",
            "disable",
            "com.example.pkg",
        ])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--confirm"));
}
