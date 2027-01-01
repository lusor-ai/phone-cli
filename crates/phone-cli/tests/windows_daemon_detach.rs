//! Windows regression: `phone daemon start` must return and close piped stdout/stderr
//! while the background daemon keeps running.

#![cfg(windows)]

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

fn phone_bin() -> &'static str {
    env!("CARGO_BIN_EXE_phone")
}

fn daemon_cmd(sock: &Path, home: &Path) -> Command {
    let mut cmd = Command::new(phone_bin());
    cmd.env("HOME", home)
        .env("USERPROFILE", home)
        .env("PHONE_CLI_DAEMON_SOCK", sock)
        .env("CI", "1")
        .env("NO_UPDATE_NOTIFIER", "1")
        .env("PHONE_CLI_NO_UPDATE_NOTIFIER", "1")
        .stdin(Stdio::null());
    cmd
}

fn stop_daemon(sock: &Path, home: &Path) {
    let _ = daemon_cmd(sock, home)
        .args(["daemon", "stop", "--daemon-sock"])
        .arg(sock)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

struct StopOnDrop {
    sock: PathBuf,
    home: PathBuf,
}

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        stop_daemon(&self.sock, &self.home);
    }
}

fn read_to_end_async(mut pipe: impl Read + Send + 'static) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = pipe.read_to_end(&mut buf);
        let _ = tx.send(buf);
    });
    rx
}

#[test]
fn daemon_start_closes_piped_stdio_without_waiting_for_idle_timeout() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).expect("create home");
    let sock = tmp.path().join("daemon.tcp.json");
    let _guard = StopOnDrop {
        sock: sock.clone(),
        home: home.clone(),
    };

    let mut child = daemon_cmd(&sock, &home)
        .args(["daemon", "start", "--idle-secs", "45", "--daemon-sock"])
        .arg(&sock)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn phone daemon start");

    let stdout = child.stdout.take().expect("stdout pipe");
    let stderr = child.stderr.take().expect("stderr pipe");
    let stdout_rx = read_to_end_async(stdout);
    let stderr_rx = read_to_end_async(stderr);

    let start_deadline = Instant::now() + Duration::from_secs(15);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < start_deadline => {
                thread::sleep(Duration::from_millis(25));
            }
            Ok(None) => {
                let _ = child.kill();
                panic!("phone daemon start did not exit within 15 seconds");
            }
            Err(err) => panic!("failed to wait for phone daemon start: {err}"),
        }
    };

    let stdout_bytes = stdout_rx
        .recv_timeout(Duration::from_secs(5))
        .unwrap_or_else(|_| panic!("stdout pipe did not reach EOF within 5 seconds"));
    let stderr_bytes = stderr_rx
        .recv_timeout(Duration::from_secs(5))
        .unwrap_or_else(|_| panic!("stderr pipe did not reach EOF within 5 seconds"));

    let stdout_text = String::from_utf8_lossy(&stdout_bytes);
    let stderr_text = String::from_utf8_lossy(&stderr_bytes);
    assert!(
        status.success(),
        "daemon start failed: status={status} stdout={stdout_text} stderr={stderr_text}"
    );
    assert!(
        stdout_text.contains("daemon started") || stdout_text.contains("already running"),
        "unexpected daemon start stdout: {stdout_text}"
    );

    let stop = daemon_cmd(&sock, &home)
        .args(["daemon", "stop", "--daemon-sock"])
        .arg(&sock)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("phone daemon stop");
    assert!(
        stop.status.success(),
        "daemon stop failed: stdout={} stderr={}",
        String::from_utf8_lossy(&stop.stdout),
        String::from_utf8_lossy(&stop.stderr)
    );
}
