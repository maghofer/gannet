//! `gannet-agent service` with the real systemd (Linux) and launchd (macOS):
//! install, stop, start, install again over a running agent, uninstall. It
//! installs gannet for the account that runs it, and needs `sudo` without a
//! password on a Mac, so it only runs with GANNET_SERVICE_TEST=1 (set in CI).
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use gannet_agent::settings::{FILE_NAME, Settings};

fn service(program: &Path, args: &[&str]) -> Output {
    Command::new(program)
        .arg("service")
        .args(args)
        .output()
        .unwrap()
}

/// What it prints; it must work.
fn ok(program: &Path, args: &[&str]) -> String {
    let out = service(program, args);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "service {args:?}: {text}");
    text
}

/// Uninstalls however the test ends.
struct Installed(PathBuf);

impl Drop for Installed {
    fn drop(&mut self) {
        let _ = service(&self.0, &["uninstall"]);
    }
}

#[test]
fn it_is_installed_updated_and_uninstalled() {
    if std::env::var("GANNET_SERVICE_TEST").as_deref() != Ok("1") {
        eprintln!("skipped: set GANNET_SERVICE_TEST=1 (installs gannet for this account)");
        return;
    }
    let agent = Path::new(env!("CARGO_BIN_EXE_gannet-agent"));
    let settings = gannet_agent::default_state_dir().join(FILE_NAME);
    assert!(
        ok(agent, &["status"]).contains("not installed") && !settings.exists(),
        "gannet is in use here"
    );
    let installed = Installed(agent.to_owned());
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("in");
    let args = [
        "install",
        "--listen",
        "127.0.0.1:0",
        "--receive-folder",
        folder.to_str().unwrap(),
    ];
    let text = ok(agent, &args);
    assert!(text.contains("starts with this machine"), "{text}");
    assert!(folder.is_dir());
    assert!(ok(agent, &["status"]).contains("is running, and starts with"));

    ok(agent, &["stop"]);
    assert!(ok(agent, &["status"]).contains("is stopped, and starts with"));
    ok(agent, &["start"]);
    assert!(ok(agent, &["status"]).contains("is running, and starts with"));

    // Again, as after a download of a newer version: the settings stay.
    let mut own = Settings::load(&settings).unwrap();
    own.name = Some("Rack 7".into());
    own.save(&settings).unwrap();
    let text = ok(agent, &["install"]);
    assert!(text.contains("Rack 7"), "{text}");
    assert_eq!(Settings::load(&settings).unwrap(), own);

    // Only the installed one updates itself; this is not where it was put.
    let refused = service(agent, &["update"]);
    let why = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success(), "{why}");
    assert!(why.contains("gannet-agent service install"), "{why}");

    ok(agent, &["uninstall"]);
    assert!(ok(agent, &["status"]).contains("not installed"));
    assert!(!service(agent, &["start"]).status.success());
    drop(installed);
    std::fs::remove_file(settings).unwrap();
}
