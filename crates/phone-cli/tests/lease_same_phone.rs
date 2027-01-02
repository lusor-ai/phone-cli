//! A device lease covers the phone, not only the `adb` address it was claimed through.

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;

const USB: &str = "HW1";
const WIFI: &str = "192.0.2.10:40115";
const WIFI_NEW_PORT: &str = "192.0.2.10:38211";
const MDNS: &str = "adb-HW1-AbC12d._adb-tls-connect._tcp";
const OTHER_PHONE: &str = "192.0.2.20:40115";

/// Fake `adb` with one phone behind four IDs, and a second phone.
const FAKE_ADB: &str = r#"#!/bin/sh
case "$*" in
  *"getprop ro.serialno") case "$2" in 192.0.2.20:*) echo HW2 ;; *) echo HW1 ;; esac ;;
  devices*)
    echo "List of devices attached"
    for id in HW1 192.0.2.10:40115 192.0.2.10:38211 adb-HW1-AbC12d._adb-tls-connect._tcp 192.0.2.20:40115; do
      echo "$id device"
    done ;;
esac
"#;

fn phone(home: &Path, args: &[&str]) -> Value {
    let path = format!(
        "{}:{}",
        home.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = Command::new(env!("CARGO_BIN_EXE_phone"))
        .args(args)
        .arg("--json")
        .stdin(Stdio::null())
        .env("HOME", home)
        .env("PATH", path)
        .env("PHONE_CLI_LEASES_FILE", home.join("leases.json"))
        .env("PHONE_CLI_DAEMON", "0")
        .env_remove("PHONE_CLI_DIRECT_ADB")
        .output()
        .expect("spawn phone binary");
    serde_json::from_slice(&out.stdout).expect("parse JSON output")
}

fn fake_adb_home() -> tempfile::TempDir {
    let home = tempfile::tempdir().expect("tempdir");
    let adb = home.path().join("adb");
    std::fs::write(&adb, FAKE_ADB).expect("write fake adb");
    std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    home
}

#[test]
fn lease_covers_every_address_of_the_same_phone() {
    for (claimed, used) in [
        (WIFI, WIFI_NEW_PORT),
        (WIFI, MDNS),
        (MDNS, WIFI),
        (WIFI, USB),
        (USB, WIFI),
        (USB, MDNS),
    ] {
        let tmp = fake_adb_home();
        let home = tmp.path();
        let claim = phone(home, &["claim", claimed, "--holder", "agent-a"]);
        let token = claim["token"].as_str().expect("token");

        for blocked in [
            phone(home, &["-d", used, "snapshot"]),
            phone(home, &["claim", used, "--holder", "agent-b"]),
        ] {
            assert_eq!(
                blocked["code"], "device_leased",
                "{claimed} -> {used}: {blocked}"
            );
        }
        let status = phone(home, &["lease", "status", used]);
        assert_eq!(status["lease"]["holder"], "agent-a");

        let owner = phone(home, &["-d", used, "--lease", token, "snapshot"]);
        assert_ne!(owner["code"], "lease_not_found", "{claimed} -> {used}");
        let renewed = phone(home, &["lease", "renew", used, "--token", token]);
        assert_eq!(renewed["ok"], true, "{claimed} -> {used}: {renewed}");
        let released = phone(home, &["release", used, "--token", token]);
        assert_eq!(released["ok"], true, "{claimed} -> {used}: {released}");
    }
}

#[test]
fn forced_claim_through_another_address_replaces_the_lease() {
    let tmp = fake_adb_home();
    let home = tmp.path();
    phone(home, &["claim", WIFI, "--holder", "agent-a"]);
    let forced = phone(
        home,
        &["claim", WIFI_NEW_PORT, "--force", "--holder", "agent-b"],
    );
    assert_eq!(forced["fencingToken"], 2);
    let status = phone(home, &["lease", "status"]);
    assert_eq!(status["count"], 1);
    assert_eq!(status["leases"][0]["holder"], "agent-b");
}

#[test]
fn lease_does_not_cover_another_phone() {
    let tmp = fake_adb_home();
    let home = tmp.path();
    phone(home, &["claim", WIFI, "--holder", "agent-a"]);
    let other = phone(home, &["-d", OTHER_PHONE, "snapshot"]);
    assert_ne!(other["code"], "device_leased");
    let claim = phone(home, &["claim", OTHER_PHONE, "--holder", "agent-b"]);
    assert_eq!(claim["ok"], true);
}

#[test]
fn non_forced_claim_on_leased_wireless_key_skips_adb_probe() {
    let tmp = fake_adb_home();
    let home = tmp.path();
    let first = phone(home, &["claim", WIFI, "--holder", "agent-a"]);
    assert_eq!(first["ok"], true);

    let probe_marker = home.join("adb_probed");
    let strict_adb = format!(
        "#!/bin/sh\ncase \"$*\" in\n  *\"getprop ro.serialno\") echo probed > \"{}\"; echo HW1 ;;\n  devices*) echo \"List of devices attached\"; echo \"{WIFI} device\" ;;\nesac\n",
        probe_marker.display()
    );
    let adb = home.join("adb");
    std::fs::write(&adb, strict_adb).expect("write strict fake adb");
    std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    let second = phone(home, &["claim", WIFI, "--holder", "agent-b"]);
    assert_eq!(second["code"], "device_leased");
    assert!(
        !probe_marker.exists(),
        "non-forced claim on already-leased direct wireless key should reject without probing adb"
    );
}
