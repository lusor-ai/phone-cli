//! `phone daemon start` must work when the caller is `PowerShell` 7, whose
//! `PSModulePath` is inherited by the Windows `PowerShell` 5.1 owner check.
#![cfg(windows)]

use std::process::{Command, Stdio};

#[test]
fn daemon_starts_with_a_foreign_psmodulepath() {
    let tmp = tempfile::tempdir().expect("tempdir");

    // A newer module of the same name that 5.1 cannot load, as PowerShell 7 ships.
    let module = tmp
        .path()
        .join("modules/Microsoft.PowerShell.Security/99.0.0.0");
    std::fs::create_dir_all(&module).expect("module dir");
    std::fs::write(
        module.join("Microsoft.PowerShell.Security.psd1"),
        "@{ ModuleVersion = '99.0.0.0'; PowerShellVersion = '7.0'; CmdletsToExport = 'Get-Acl' }",
    )
    .expect("module manifest");

    let sock = tmp.path().join("daemon.tcp.json");
    let daemon = |action: &str| {
        // Null stdio: piped handles would be inherited by the detached daemon.
        Command::new(env!("CARGO_BIN_EXE_phone"))
            .args(["daemon", action, "--daemon-sock"])
            .arg(&sock)
            .env("PSModulePath", tmp.path().join("modules"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("spawn phone binary")
    };

    let started = daemon("start");
    let _ = daemon("stop");
    assert!(started.success(), "daemon start failed: {started}");
}
