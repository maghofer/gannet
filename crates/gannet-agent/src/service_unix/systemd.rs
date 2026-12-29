//! Linux: a systemd unit of the user's own, `gannet-agent.service`, which the
//! switch in Settings uses too, and "lingering", which has systemd start the
//! user's units with the machine instead of at the login. That needs no
//! password on most systems.

use std::io;
use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use gannet_api::Endpoint;
use gannet_api::v1::AgentInfo;

use super::{Account, answers, output, programs, quit_running, same, state_home, text};

const UNIT: &str = "gannet-agent.service";
/// In every unit made here.
const MADE_HERE: &str = "# Made by \"gannet-agent service install\", which also replaces it.";
/// In those that the switch in Settings makes (`login_unit.rs`).
const MADE_BY_SETTINGS: &str = "# Made by gannet: Settings,";

pub fn check() -> anyhow::Result<()> {
    if !Path::new("/run/systemd/system").is_dir() {
        bail!(
            "this needs systemd, which doesn't run this machine. Have its own way of starting \
             programs run `gannet-agent`"
        );
    }
    let whole = Path::new("/etc/systemd/system").join(UNIT);
    if whole.exists() {
        bail!(
            "gannet is already installed for the whole system, with an account of its own ({}). \
             Remove that first if you want it to run as you",
            whole.display()
        );
    }
    Ok(())
}

/// Install or update, and start. `settings` writes the settings, while no
/// agent runs.
pub fn install(me: &Account, settings: &dyn Fn() -> anyhow::Result<()>) -> anyhow::Result<()> {
    start_with_the_machine(me)?;
    let agent = put_programs(me)?;
    write_unit(
        &unit_file(me),
        &unit(text(&agent)?, state_home().as_deref())?,
    )?;
    systemctl(me, &["daemon-reload"])?;
    systemctl(me, &["enable", UNIT])?;
    stop(me)?;
    settings()?;
    start(me)
}

/// Where `install` puts the agent, if it did.
pub fn installed_agent(me: &Account) -> Option<PathBuf> {
    let unit = std::fs::read_to_string(unit_file(me)).ok()?;
    unit.contains(MADE_HERE)
        .then(|| bin(me).join("gannet-agent"))
}

/// Returns the command that deletes the programs.
pub fn uninstall(me: &Account) -> anyhow::Result<String> {
    let file = unit_file(me);
    let shown = file.display();
    let unit = match std::fs::read_to_string(&file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => bail!("gannet is not installed"),
        unit => unit.with_context(|| format!("read {shown}"))?,
    };
    if unit.contains(MADE_BY_SETTINGS) {
        bail!("gannet starts at your login: turn that off in the window, under Settings");
    }
    if !unit.contains(MADE_HERE) {
        bail!(
            "{shown} was not made by this command. To remove it, run `systemctl --user disable \
             --now gannet-agent` and delete it"
        );
    }
    systemctl(me, &["disable", "--now", UNIT])?;
    std::fs::remove_file(&file).with_context(|| format!("delete {shown}"))?;
    systemctl(me, &["daemon-reload"])?;
    if lingers(me) {
        println!(
            "Your account's other services still start with this machine. If there are none, \
             `loginctl disable-linger` turns that off."
        );
    }
    let bin = bin(me);
    let rm = if me.is_root() || bin.starts_with(&me.home) {
        "rm"
    } else {
        "sudo rm"
    };
    Ok(format!("{rm} {0}/gannet {0}/gannet-agent", bin.display()))
}

pub fn start(me: &Account) -> anyhow::Result<()> {
    installed(me)?;
    systemctl(me, &["start", UNIT]).map(drop)
}

/// Stop the service, or an agent that was started some other way.
pub fn stop(me: &Account) -> anyhow::Result<()> {
    if installed(me).is_ok() {
        systemctl(me, &["stop", UNIT])?;
    }
    quit_running(me)
}

pub fn status(me: &Account) -> anyhow::Result<String> {
    if installed(me).is_err() {
        return Ok("gannet is not installed as a service".into());
    }
    // These two say it with their exit code too.
    let ask = |what: &str| -> anyhow::Result<String> {
        let out = user_systemctl(me).args([what, UNIT]).output()?;
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    let now = match ask("is-active")?.as_str() {
        "active" if answers(me) => "is running".to_owned(),
        "inactive" => "is stopped".to_owned(),
        // Such as between two tries to start it.
        "active" => format!("was started, but doesn't answer (the log is {})", log(me)),
        "" => "can't be asked for, as systemd doesn't answer".to_owned(),
        other => format!("doesn't run ({other}; the log is {})", log(me)),
    };
    let starts = match (ask("is-enabled")? == "enabled", lingers(me)) {
        (true, true) => "starts with this machine",
        (true, false) => "starts when you log in",
        (false, _) => "doesn't start by itself",
    };
    Ok(format!("gannet {now}, and {starts}"))
}

pub fn log(_: &Account) -> String {
    "journalctl --user -u gannet-agent".into()
}

pub fn end_of_log(me: &Account) -> String {
    let lines = Command::new("journalctl")
        .env("XDG_RUNTIME_DIR", runtime_dir(me))
        .args(["--user", "-u", UNIT, "-n", "8", "-o", "cat", "--no-pager"])
        .output();
    lines.map_or_else(
        |e| e.to_string(),
        |out| String::from_utf8_lossy(&out.stdout).trim_end().to_owned(),
    )
}

/// Where the agent answers. systemd tells it this folder, a shell may not
/// know it.
pub fn endpoint(me: &Account) -> Endpoint {
    Endpoint(runtime_dir(me).join("gannet-agent.sock"))
}

/// What is left to do for the user.
pub fn after_install(me: &Account, info: &AgentInfo) {
    let ours = bin(me).join("gannet");
    let path = std::env::var_os("PATH").unwrap_or_default();
    let found = std::env::split_paths(&path)
        .map(|dir| dir.join("gannet"))
        .find(|p| p.is_file());
    match found {
        _ if !ours.is_file() => {}
        None => println!(
            "\nThe shell doesn't find the command `gannet` yet. Log in again, or add {} to PATH.",
            bin(me).display()
        ),
        Some(other) if !same(&other, &ours) => println!(
            "\nThe shell finds another `gannet` first, {}. Delete that one: the new one is {}.",
            other.display(),
            ours.display()
        ),
        Some(_) => {}
    }
    if Endpoint::default_for_user() != endpoint(me) {
        println!(
            "\nTo use `gannet` in this shell, run this first: export XDG_RUNTIME_DIR={}",
            runtime_dir(me).display()
        );
    }
    if let Ok(listen) = info.listen.parse::<SocketAddr>()
        && let Some(closed) = gannet_sys::firewall::check(listen)
    {
        let (firewall, ports) = (closed.firewall, closed.ports());
        let what = if closed.sure {
            format!("The firewall ({firewall}) blocks gannet. This opens {ports}:")
        } else {
            format!("The firewall ({firewall}) is on. This opens {ports}, if they aren't open yet:")
        };
        println!("\n{what}\n{}", closed.for_terminal().trim_end());
    }
}

fn runtime_dir(me: &Account) -> PathBuf {
    PathBuf::from(format!("/run/user/{}", me.uid))
}

fn unit_file(me: &Account) -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|c| c.is_absolute())
        .unwrap_or_else(|| me.home.join(".config"))
        .join("systemd/user")
        .join(UNIT)
}

fn installed(me: &Account) -> anyhow::Result<()> {
    if !unit_file(me).exists() {
        bail!("gannet is not installed: run `gannet-agent service install`");
    }
    Ok(())
}

fn user_systemctl(me: &Account) -> Command {
    let mut command = Command::new("systemctl");
    // Not set after `su`, for one.
    command
        .env("XDG_RUNTIME_DIR", runtime_dir(me))
        .arg("--user");
    command
}

fn systemctl(me: &Account, args: &[&str]) -> anyhow::Result<String> {
    output(user_systemctl(me).args(args))
}

/// Where this user's programs go: no password is needed there.
fn bin(me: &Account) -> PathBuf {
    if me.is_root() {
        "/usr/local/bin".into()
    } else {
        me.home.join(".local/bin")
    }
}

/// Put the programs where they stay. Returns the agent there. One that the
/// system or its administrator installed is used where it is.
fn put_programs(me: &Account) -> anyhow::Result<PathBuf> {
    let programs = programs()?;
    let agent = programs.first().context("this program has no file")?;
    if agent.starts_with("/usr") || agent.starts_with("/opt") {
        return Ok(agent.clone());
    }
    let bin = bin(me);
    std::fs::create_dir_all(&bin).with_context(|| format!("create {}", bin.display()))?;
    for from in &programs {
        let Some(name) = from.file_name() else {
            continue;
        };
        put(from, &bin.join(name))?;
    }
    Ok(bin.join("gannet-agent"))
}

/// Copy a program, whole or not at all. One that runs goes on.
fn put(from: &Path, to: &Path) -> anyhow::Result<()> {
    if same(from, to) {
        return Ok(());
    }
    let new = to.with_extension("new");
    std::fs::copy(from, &new)
        .and_then(|_| std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)))
        .and_then(|()| std::fs::rename(&new, to))
        .with_context(|| format!("copy {} to {}", from.display(), to.display()))
}

/// The unit's text.
fn unit(agent: &str, state_home: Option<&Path>) -> anyhow::Result<String> {
    // systemd takes no program with such a character in its path.
    if agent.contains(['"', '\'', '\\']) {
        bail!("systemd can't start a program with a quote or backslash in its path: {agent}");
    }
    let state = match state_home {
        Some(dir) => {
            let dir = text(dir)?.replace('\\', r"\\").replace('"', "\\\"");
            format!(
                "Environment=\"XDG_STATE_HOME={}\"\n",
                dir.replace('%', "%%")
            )
        }
        None => String::new(),
    };
    // The agent may take 30 s to wind its copies down. It is started again
    // after a crash, but not after it was asked to stop.
    Ok(format!(
        "{MADE_HERE}\n\
         [Unit]\n\
         Description=gannet agent (copies files in the background)\n\
         \n\
         [Service]\n\
         ExecStart=\"{}\"\n\
         {state}\
         Restart=on-failure\n\
         RestartSec=10\n\
         TimeoutStopSec=40\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n",
        agent.replace('%', "%%").replace('$', "$$"),
    ))
}

/// Write the unit. One that someone wrote is kept beside it.
fn write_unit(file: &Path, unit: &str) -> anyhow::Result<()> {
    let write = || -> io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        match std::fs::read_to_string(file) {
            Ok(old) if !old.contains(MADE_HERE) && !old.contains(MADE_BY_SETTINGS) => {
                let kept = file.with_extension("service.old");
                std::fs::rename(file, &kept)?;
                println!("Your own {UNIT} is now {}", kept.display());
            }
            _ => {}
        }
        let new = file.with_extension("new");
        std::fs::write(&new, unit)?;
        std::fs::rename(&new, file)
    };
    write().with_context(|| format!("write {}", file.display()))
}

/// Whether systemd starts this user's units with the machine.
fn lingers(me: &Account) -> bool {
    Path::new("/var/lib/systemd/linger").join(&me.name).exists()
}

/// Have systemd start this user's units with the machine, and now if it
/// doesn't run them yet.
fn start_with_the_machine(me: &Account) -> anyhow::Result<()> {
    if !lingers(me) {
        // Everybody may do so for their own account, where polkit can say so.
        let _ = Command::new("loginctl")
            .args(["--no-ask-password", "enable-linger"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    if !lingers(me) {
        if !me.is_root() {
            println!("Starting gannet with this machine needs an administrator's password here.");
        }
        me.sudo(&["loginctl", "enable-linger", &me.name])
            .with_context(|| {
                format!(
                    "gannet can't start with this machine. Have an administrator run \
                     `loginctl enable-linger {}`, then run this again",
                    me.name
                )
            })?;
    }
    let socket = runtime_dir(me).join("systemd/private");
    let asked = Instant::now();
    while !socket.exists() {
        if asked.elapsed() > Duration::from_secs(15) {
            bail!("systemd doesn't run anything for {}", me.name);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_quoted() {
        let text = unit("/a $b 5%/x", Some(Path::new("/s 1%"))).unwrap();
        assert!(text.contains("\nExecStart=\"/a $$b 5%%/x\"\n"), "{text}");
        assert!(text.contains("\nEnvironment=\"XDG_STATE_HOME=/s 1%%\"\n"));
        assert!(unit("/a \"b\"/x", None).is_err());
        assert!(unit("/x", Some(Path::new("/a\nb"))).is_err());
    }

    /// The switch in Settings must take the unit for one that isn't its own,
    /// which it then only enables and disables.
    #[test]
    fn a_unit_someone_wrote_is_kept() {
        assert!(!MADE_HERE.contains(MADE_BY_SETTINGS));
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("user").join(UNIT);
        let old = tmp.path().join("user/gannet-agent.service.old");
        let new = unit("/x", None).unwrap();
        for text in [&new, &format!("{MADE_BY_SETTINGS} \"…\".\n")] {
            write_unit(&file, text).unwrap();
            write_unit(&file, &new).unwrap();
            assert!(!old.exists());
        }
        std::fs::write(&file, "[Service]\nExecStart=/y\n").unwrap();
        write_unit(&file, &new).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), new);
        assert!(std::fs::read_to_string(&old).unwrap().contains("/y"));
        assert_eq!(
            std::fs::read_dir(tmp.path().join("user")).unwrap().count(),
            2
        );
    }

    #[test]
    fn a_program_is_replaced() {
        let tmp = tempfile::tempdir().unwrap();
        let (from, to) = (tmp.path().join("from"), tmp.path().join("to"));
        std::fs::write(&to, "old").unwrap();
        std::fs::write(&from, "new").unwrap();
        put(&from, &to).unwrap();
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "new");
        let mode = std::fs::metadata(&to).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 2);
    }
}
