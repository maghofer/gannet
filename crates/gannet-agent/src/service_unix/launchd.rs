//! macOS: a launchd daemon, which launchd starts with the Mac. It runs as the
//! user who installs it, but only an administrator can add it, so `sudo` asks
//! for the password.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use gannet_api::Endpoint;
use gannet_api::v1::AgentInfo;

use super::{Account, answers, output, programs, quit_running, same, state_home, text};

/// What launchd knows the agent as; also the file's name.
const LABEL: &str = "io.github.maghofer.gannet.daemon";
/// The agent that the switch in Settings starts at login (`launch_agent.rs`).
const AT_LOGIN: &str = "Library/LaunchAgents/io.github.maghofer.gannet.agent.plist";
const BIN: &str = "/usr/local/bin";

pub fn check() -> anyhow::Result<()> {
    Ok(())
}

/// Install or update, and start. `settings` writes the settings, while no
/// agent runs.
pub fn install(me: &Account, settings: &dyn Fn() -> anyhow::Result<()>) -> anyhow::Result<()> {
    let plist = plist(me, state_home().as_deref())?;
    if !me.is_root() {
        println!("Starting gannet with the Mac needs an administrator's password.");
        me.sudo(&["true"])?;
    }
    quit_running(me)?;
    unload(me)?;

    let new: Vec<PathBuf> = programs()?
        .into_iter()
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| !same(p, &Path::new(BIN).join(n)))
        })
        .collect();
    if !new.is_empty() {
        me.sudo(&["mkdir", "-p", BIN])?;
        let mut command = vec!["install", "-m", "755"];
        for program in &new {
            command.push(text(program)?);
        }
        command.push(BIN);
        me.sudo(&command)?;
    }

    // Only one agent can run per account.
    let at_login = me.home.join(AT_LOGIN);
    if at_login.exists() {
        std::fs::remove_file(&at_login)
            .with_context(|| format!("delete {}", at_login.display()))?;
        println!("\"Start when I log in\" is off now: gannet starts with the Mac instead.");
    }

    // launchd starts nothing if it can't write the log.
    let logs = me.home.join("Library/Logs");
    std::fs::create_dir_all(&logs).with_context(|| format!("create {}", logs.display()))?;
    settings()?;

    let draft = std::env::temp_dir().join(format!("{LABEL}.{}.plist", std::process::id()));
    std::fs::write(&draft, plist).with_context(|| format!("write {}", draft.display()))?;
    let file = file();
    let put = text(&draft).and_then(|draft| {
        me.sudo(&[
            "install", "-m", "644", "-o", "root", "-g", "wheel", draft, &file,
        ])
    });
    let _ = std::fs::remove_file(&draft);
    put?;
    load(me)
}

/// Where `install` puts the agent, if it did.
pub fn installed_agent(_: &Account) -> Option<PathBuf> {
    installed().ok()?;
    Some(Path::new(BIN).join("gannet-agent"))
}

/// Returns the command that deletes the programs.
pub fn uninstall(me: &Account) -> anyhow::Result<String> {
    installed()?;
    quit_running(me)?;
    unload(me)?;
    me.sudo(&["rm", &file()])?;
    Ok(format!("sudo rm {BIN}/gannet {BIN}/gannet-agent"))
}

pub fn start(me: &Account) -> anyhow::Result<()> {
    installed()?;
    if loaded().is_none() {
        return load(me);
    }
    me.sudo(&["launchctl", "kickstart", &target()])
}

/// The agent ends well when it is asked to, so launchd leaves it stopped.
pub fn stop(me: &Account) -> anyhow::Result<()> {
    quit_running(me)
}

pub fn status(me: &Account) -> anyhow::Result<String> {
    if installed().is_err() {
        return Ok("gannet is not installed as a service".into());
    }
    Ok(match loaded() {
        Some(_) if answers(me) => "gannet is running, and starts with this Mac".into(),
        Some(job) if job.contains("state = running") => format!(
            "gannet was started, but doesn't answer (the log is {})",
            log(me)
        ),
        Some(_) => "gannet is stopped, and starts with this Mac".into(),
        None => "gannet is stopped, and launchd has not loaded it".into(),
    })
}

pub fn log(me: &Account) -> String {
    log_file(me).display().to_string()
}

pub fn end_of_log(me: &Account) -> String {
    let lines = output(Command::new("tail").args(["-n", "8"]).arg(log_file(me)));
    lines.map_or_else(|e| e.to_string(), |l| l.trim_end().to_owned())
}

pub fn endpoint(_: &Account) -> Endpoint {
    Endpoint::default_for_user()
}

/// What is left to do for the user.
pub fn after_install(_: &Account, _: &AgentInfo) {
    println!(
        "\nmacOS may keep gannet from disks, some folders and the network without saying so. If \
         something doesn't work, see \"Notes for macOS\" in the guide:\n\
         https://github.com/maghofer/gannet/blob/main/docs/guide/headless.md#notes-for-macos"
    );
}

fn log_file(me: &Account) -> PathBuf {
    me.home.join("Library/Logs/gannet-agent.log")
}

fn file() -> String {
    format!("/Library/LaunchDaemons/{LABEL}.plist")
}

fn target() -> String {
    format!("system/{LABEL}")
}

fn installed() -> anyhow::Result<()> {
    if !Path::new(&file()).exists() {
        bail!("gannet is not installed: run `gannet-agent service install`");
    }
    Ok(())
}

/// What launchd says about the daemon, if it knows it.
fn loaded() -> Option<String> {
    output(Command::new("launchctl").args(["print", &target()])).ok()
}

fn load(me: &Account) -> anyhow::Result<()> {
    me.sudo(&["launchctl", "enable", &target()])?;
    me.sudo(&["launchctl", "bootstrap", "system", &file()])
}

/// Have launchd stop it and forget the file it has read.
fn unload(me: &Account) -> anyhow::Result<()> {
    if loaded().is_none() {
        return Ok(());
    }
    me.sudo(&["launchctl", "bootout", &target()])?;
    // It is not gone at once, and can't be loaded again before.
    let asked = Instant::now();
    while loaded().is_some() {
        if asked.elapsed() > super::STOP_WITHIN {
            bail!("launchd doesn't let go of gannet");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The file's text.
fn plist(me: &Account, state_home: Option<&Path>) -> anyhow::Result<String> {
    let user = escape(&me.name);
    let log = escape(text(&log_file(me))?);
    let state = match state_home {
        Some(dir) => format!(
            "    <key>EnvironmentVariables</key>\n    <dict>\n        \
             <key>XDG_STATE_HOME</key>\n        <string>{}</string>\n    </dict>\n",
            escape(text(dir)?)
        ),
        None => String::new(),
    };
    // Started again after a crash, but not after it was asked to stop.
    // Interactive: copies are not slowed down as background work. The agent
    // may take 30 s to wind its copies down.
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<!-- Made by "gannet-agent service install", which also replaces it. -->
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{BIN}/gannet-agent</string>
    </array>
    <key>UserName</key>
    <string>{user}</string>
{state}    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <dict>
        <key>SuccessfulExit</key>
        <false/>
    </dict>
    <key>ProcessType</key>
    <string>Interactive</string>
    <key>ExitTimeOut</key>
    <integer>40</integer>
    <key>StandardOutPath</key>
    <string>{log}</string>
    <key>StandardErrorPath</key>
    <string>{log}</string>
</dict>
</plist>
"#
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_valid() {
        let me = Account {
            name: "a&b".into(),
            uid: 501,
            home: "/Users/a <b>".into(),
        };
        let text = plist(&me, Some(Path::new("/s & t"))).unwrap();
        assert!(text.contains("<string>a&amp;b</string>"));
        assert!(text.contains("<string>/Users/a &lt;b&gt;/Library/Logs/gannet-agent.log</string>"));
        assert!(text.contains("<string>/s &amp; t</string>"));
        #[cfg(target_os = "macos")]
        for text in [text, plist(&me, None).unwrap()] {
            let tmp = tempfile::tempdir().unwrap();
            let file = tmp.path().join("a.plist");
            std::fs::write(&file, text).unwrap();
            output(Command::new("plutil").arg("-lint").arg(&file)).unwrap();
        }
    }
}
