//! CLI tests for `phone snapshot --diff` against a fake `adb`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn phone_bin() -> &'static str {
    env!("CARGO_BIN_EXE_phone")
}

fn write_fake_adb(dir: &Path, state_path: &Path, log_path: &Path) -> PathBuf {
    let adb = dir.join("adb");
    let script = format!(
        r#"#!/usr/bin/env sh
set -eu
printf '%s\n' "$*" >> '{log}'
state='{state}'
xml_before='<hierarchy rotation="0"><node package="com.example.app" class="android.widget.FrameLayout" bounds="[0,0][1080,2400]"><node package="com.example.app" class="android.widget.TextView" text="Hotel A" clickable="true" enabled="true" bounds="[40,700][400,780]" /><node package="com.example.app" class="android.widget.Button" text="Search" clickable="true" enabled="true" bounds="[40,200][240,280]" /></node></hierarchy>'
xml_after='<hierarchy rotation="0"><node package="com.example.app" class="android.widget.FrameLayout" bounds="[0,0][1080,2400]"><node package="com.example.app" class="android.widget.TextView" text="Hotel A" clickable="true" enabled="true" bounds="[40,700][400,780]" /><node package="com.example.app" class="android.widget.Button" text="Search" clickable="true" enabled="true" bounds="[40,200][240,280]" /><node package="com.example.app" class="android.widget.Button" text="Filter" clickable="true" enabled="true" bounds="[40,300][240,380]" /></node></hierarchy>'
cmd="$*"
case "$cmd" in
  "devices -l")
    printf 'List of devices attached\nemulator-5554\tdevice product:sdk model:Pixel transport_id:1\n'
    ;;
  *"wm size"*)
    printf 'Physical size: 1080x2400\n'
    ;;
  *"uiautomator dump"*)
    if [ -f "$state" ]; then
      printf '%s' "$xml_after"
    else
      printf '%s' "$xml_before"
    fi
    ;;
  *"input tap"*|*"input swipe"*|*"input keyevent"*)
    printf 'changed\n' > "$state"
    ;;
  *)
    ;;
esac
exit 0
"#,
        log = log_path.display(),
        state = state_path.display(),
    );
    fs::write(&adb, script).expect("write fake adb");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&adb, fs::Permissions::from_mode(0o700)).expect("chmod fake adb");
    }
    adb
}

fn run_phone(
    args: &[&str],
    home: &Path,
    path_env: &str,
    sessions: &Path,
    daemon_sock: Option<&Path>,
) -> Output {
    let mut cmd = Command::new(phone_bin());
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("HOME", home)
        .env("PATH", path_env)
        .env("PHONE_CLI_SESSIONS_DIR", sessions)
        .env(
            "PHONE_CLI_DAEMON",
            if daemon_sock.is_some() { "1" } else { "0" },
        )
        .env("PHONE_CLI_LEASES_FILE", home.join("leases.json"))
        .env_remove("ANDROID_HOME")
        .env_remove("ANDROID_SDK_ROOT");
    if let Some(sock) = daemon_sock {
        cmd.env("PHONE_CLI_DAEMON_SOCK", sock);
    }
    cmd.output().expect("spawn phone")
}

fn assert_ok(output: &Output, label: &str) {
    assert!(
        output.status.success(),
        "{label} failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[cfg(unix)]
#[test]
fn snapshot_diff_reports_no_baseline_then_change_with_fake_adb() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().join("home");
    let bin_dir = tmp.path().join("bin");
    let sessions = tmp.path().join("sessions");
    fs::create_dir_all(&home).expect("home");
    fs::create_dir_all(&bin_dir).expect("bin");
    fs::create_dir_all(&sessions).expect("sessions");
    let state = tmp.path().join("screen.state");
    let log = tmp.path().join("adb.log");
    write_fake_adb(&bin_dir, &state, &log);
    let path_env = format!(
        "{}:{}",
        bin_dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );

    let first = run_phone(
        &[
            "--platform",
            "android",
            "-d",
            "emulator-5554",
            "snapshot",
            "--diff",
        ],
        &home,
        &path_env,
        &sessions,
        None,
    );
    assert_ok(&first, "first snapshot --diff");
    let first_text = String::from_utf8_lossy(&first.stdout);
    assert!(
        first_text.contains("diff none"),
        "first snapshot should report no baseline: {first_text}"
    );

    let tap = run_phone(
        &[
            "--platform",
            "android",
            "-d",
            "emulator-5554",
            "tap",
            "100",
            "220",
        ],
        &home,
        &path_env,
        &sessions,
        None,
    );
    assert_ok(&tap, "tap");

    let session_files: Vec<_> = fs::read_dir(&sessions)
        .expect("read sessions")
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    assert_eq!(session_files.len(), 1, "expected one session file");
    let session_raw = fs::read_to_string(session_files[0].path()).expect("read session");
    assert!(
        session_raw.contains("lastObserved"),
        "action must keep lastObserved: {session_raw}"
    );
    assert!(
        session_raw.contains("\"tap\""),
        "action must be recorded: {session_raw}"
    );

    let second = run_phone(
        &[
            "--platform",
            "android",
            "-d",
            "emulator-5554",
            "snapshot",
            "--diff",
            "--json",
        ],
        &home,
        &path_env,
        &sessions,
        None,
    );
    assert_ok(&second, "second snapshot --diff");
    let json: serde_json::Value = serde_json::from_slice(&second.stdout).expect("json");
    assert_eq!(json["diff"]["baseline"], true);
    assert_eq!(json["diff"]["changed"], true);
    assert!(
        json["diff"]["added"]
            .as_array()
            .is_some_and(|items| !items.is_empty()),
        "expected added Filter button: {json}"
    );

    let dump_count = fs::read_to_string(&log)
        .expect("adb log")
        .lines()
        .filter(|line| line.contains("uiautomator dump"))
        .count();
    assert!(
        dump_count >= 2,
        "diff must reuse the snapshot read, not skip it: {dump_count}"
    );
}

#[cfg(unix)]
#[test]
fn snapshot_diff_matches_between_local_and_daemon_paths() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().join("home");
    let bin_dir = tmp.path().join("bin");
    fs::create_dir_all(&home).expect("home");
    fs::create_dir_all(&bin_dir).expect("bin");
    let path_env = format!(
        "{}:{}",
        bin_dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );

    let run_flow = |label: &str, sessions: &Path, daemon_sock: Option<&Path>, use_daemon: bool| {
        let state = tmp.path().join(format!("{label}.state"));
        let log = tmp.path().join(format!("{label}.adb.log"));
        write_fake_adb(&bin_dir, &state, &log);
        let mut prefix: Vec<&str> = vec!["--platform", "android", "-d", "emulator-5554"];
        let sock_str;
        if use_daemon {
            sock_str = daemon_sock.expect("sock").to_string_lossy().into_owned();
            prefix.push("--daemon-sock");
            prefix.push(&sock_str);
        }
        let mut snap1 = prefix.clone();
        snap1.extend(["snapshot", "--diff", "--json"]);
        let first = run_phone(&snap1, &home, &path_env, sessions, daemon_sock);
        assert_ok(&first, &format!("{label} first"));
        let mut tap = prefix.clone();
        tap.extend(["tap", "100", "220"]);
        let tapped = run_phone(&tap, &home, &path_env, sessions, daemon_sock);
        assert_ok(&tapped, &format!("{label} tap"));
        let mut snap2 = prefix;
        snap2.extend(["snapshot", "--diff", "--json"]);
        let second = run_phone(&snap2, &home, &path_env, sessions, daemon_sock);
        assert_ok(&second, &format!("{label} second"));
        serde_json::from_slice::<serde_json::Value>(&second.stdout).expect("json")
    };

    let local_sessions = tmp.path().join("local-sessions");
    fs::create_dir_all(&local_sessions).expect("local sessions");
    let local = run_flow("local", &local_sessions, None, false);

    let daemon_sessions = tmp.path().join("daemon-sessions");
    fs::create_dir_all(&daemon_sessions).expect("daemon sessions");
    let sock_dir = tmp.path().join("run");
    fs::create_dir_all(&sock_dir).expect("sock dir");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&sock_dir, fs::Permissions::from_mode(0o700)).expect("chmod sock dir");
    }
    let sock = sock_dir.join("daemon.sock");
    let start = run_phone(
        &[
            "daemon",
            "start",
            "--idle-secs",
            "30",
            "--daemon-sock",
            sock.to_str().expect("sock utf8"),
        ],
        &home,
        &path_env,
        &daemon_sessions,
        Some(&sock),
    );
    assert_ok(&start, "daemon start");
    let daemon = run_flow("daemon", &daemon_sessions, Some(&sock), true);
    let stop = run_phone(
        &[
            "daemon",
            "stop",
            "--daemon-sock",
            sock.to_str().expect("sock utf8"),
        ],
        &home,
        &path_env,
        &daemon_sessions,
        Some(&sock),
    );
    assert_ok(&stop, "daemon stop");

    assert_eq!(local["diff"]["baseline"], daemon["diff"]["baseline"]);
    assert_eq!(local["diff"]["changed"], daemon["diff"]["changed"]);
    assert_eq!(
        local["diff"]["added"].as_array().map(Vec::len),
        daemon["diff"]["added"].as_array().map(Vec::len)
    );
}
