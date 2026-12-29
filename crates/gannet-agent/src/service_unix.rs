//! `gannet-agent service …` on Linux and macOS: the agent starts with the
//! machine, before anyone logs in, and runs as the account that installs it.
//!
//! `install` does all of it: it puts the programs where they stay, has
//! systemd (Linux) or launchd (macOS) start the agent, makes the machine
//! visible and starts it. Run again, also from a newer version, it replaces
//! the programs and leaves the settings alone. `update` downloads the newest
//! version and has it do just that. It is meant for machines
//! without a screen; with one, the switch in Settings starts it at login.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use gannet_agent::default_state_dir;
use gannet_agent::service::DEFAULT_LISTEN;
use gannet_agent::settings::{self, Settings};
use gannet_api::Endpoint;
use gannet_api::v1::{AgentInfo, GetAgentInfoRequest, QuitRequest};

// Also compiled for the tests on Linux, so that a mistake shows there.
#[cfg(any(target_os = "macos", test))]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod launchd;
#[cfg(not(target_os = "macos"))]
mod systemd;
mod update;

#[cfg(target_os = "macos")]
use launchd as system;
#[cfg(not(target_os = "macos"))]
use systemd as system;

/// How long a started agent may take to answer.
const ANSWER_WITHIN: Duration = Duration::from_secs(20);
/// How long an agent may take to stop: it winds its copies down first.
const STOP_WITHIN: Duration = Duration::from_secs(45);

#[derive(Debug, clap::Subcommand)]
pub enum ServiceCmd {
    /// Install or update gannet on this machine: it starts with it, before
    /// anyone logs in, runs as your account and is visible on the network.
    /// Settings that are there stay.
    Install(Options),
    /// Download the newest gannet, check that it is signed with gannet's key,
    /// and install it. Copies that run stop and go on by themselves.
    Update {
        /// Only say whether there is a newer version.
        #[arg(long)]
        check: bool,
    },
    /// Stop the agent and no longer start it. The programs, the settings and
    /// what was received stay.
    Uninstall,
    /// Start the agent.
    Start,
    /// Stop the agent until the next start of the machine; running copies
    /// continue then.
    Stop,
    /// Show whether the agent is installed and running.
    Status,
}

/// What `install` writes into the settings file.
#[derive(Debug, Clone, Default, clap::Args)]
pub struct Options {
    /// Listen for other PCs on this address (0.0.0.0:7700 unless the
    /// settings say something else).
    #[arg(long, value_name = "ADDRESS:PORT")]
    listen: Option<String>,
    /// Where accepted files go (`gannet` in your home folder unless the
    /// settings say something else).
    #[arg(long, value_name = "PATH")]
    receive_folder: Option<PathBuf>,
}

pub fn run(cmd: ServiceCmd) -> anyhow::Result<()> {
    let me = Account::current()?;
    if me.is_root() && std::env::var_os("SUDO_USER").is_some_and(|user| user != "root") {
        bail!(
            "run this without sudo: gannet runs as the account that installs it. It asks for \
             the password itself if it needs one"
        );
    }
    match cmd {
        ServiceCmd::Install(options) => install(&me, options),
        ServiceCmd::Update { check } => update::update(&me, check),
        ServiceCmd::Uninstall => {
            let programs = system::uninstall(&me)?;
            println!(
                "gannet no longer runs or starts by itself. Its settings, in {}, and the files \
                 it received stay.",
                default_state_dir().display()
            );
            println!("To delete the programs too: {programs}");
            Ok(())
        }
        ServiceCmd::Start => {
            system::start(&me)?;
            answer(&me)?;
            println!("gannet is running");
            Ok(())
        }
        ServiceCmd::Stop => {
            system::stop(&me)?;
            println!("gannet is stopped");
            Ok(())
        }
        ServiceCmd::Status => {
            println!("{}", system::status(&me)?);
            Ok(())
        }
    }
}

fn install(me: &Account, mut options: Options) -> anyhow::Result<()> {
    system::check()?;
    // What can be wrong with the settings, before anything is changed.
    let file = default_state_dir().join(settings::FILE_NAME);
    Settings::load(&file)?;
    if let Some(listen) = &options.listen {
        settings::check_listen(listen)?;
    }
    if let Some(folder) = &mut options.receive_folder {
        *folder = std::path::absolute(&*folder)?;
    }

    system::install(me, &|| write_settings(&file, &options, &me.home))?;

    let info = answer(me)?;
    let settings = Settings::load(&file)?;
    println!(
        "gannet {} is running as {} and starts with this machine.",
        info.version, me.name
    );
    if info.listen.is_empty() {
        println!("  Not visible to other PCs, as the settings say");
    } else {
        println!(
            "  Other PCs see it as  {} ({})",
            info.device_name, info.listen
        );
    }
    println!(
        "  Accepted files go to {}",
        settings.receive_folder().display()
    );
    println!("  Settings             {}", file.display());
    println!("  Log                  {}", system::log(me));
    system::after_install(me, &info);
    Ok(())
}

/// Fill in what a machine without a screen needs. The rest stays.
fn write_settings(file: &Path, options: &Options, home: &Path) -> anyhow::Result<()> {
    let old = Settings::load(file)?;
    let new = filled_in(&old, file.exists(), options, home);
    if let Some(folder) = &new.receive_folder {
        std::fs::create_dir_all(folder)
            .with_context(|| format!("create the folder {}", folder.display()))?;
    }
    if new != old {
        new.save(file)?;
    }
    Ok(())
}

/// `old`, visible unless that was switched off, and with a receive folder.
fn filled_in(old: &Settings, existed: bool, options: &Options, home: &Path) -> Settings {
    let mut new = old.clone();
    if let Some(listen) = &options.listen {
        new.listen = Some(listen.clone());
        new.visible = None;
    } else if new.listen.is_none() && new.visible != Some(false) {
        new.listen = Some(DEFAULT_LISTEN.to_owned());
    }
    if options.receive_folder.is_some() {
        new.receive_folder.clone_from(&options.receive_folder);
    } else if new.receive_folder.is_none() && (!existed || cfg!(target_os = "macos")) {
        // Not Downloads: on a Mac, that is closed to what runs without a
        // user. Elsewhere, one who used gannet before finds the files there.
        new.receive_folder = Some(home.join("gannet"));
    }
    new
}

/// Who runs this, and whom the agent runs as.
#[derive(Debug, Clone)]
struct Account {
    name: String,
    uid: u32,
    home: PathBuf,
}

impl Account {
    fn current() -> anyhow::Result<Self> {
        let id = |what: &str| -> anyhow::Result<String> {
            let out = output(Command::new("id").arg(what))?;
            Ok(out.trim().to_owned())
        };
        Ok(Self {
            name: id("-un")?,
            uid: id("-u")?.parse()?,
            home: std::env::home_dir()
                .filter(|h| h.is_absolute())
                .context("your home folder is unknown")?,
        })
    }

    fn is_root(&self) -> bool {
        self.uid == 0
    }

    /// Run a command as an administrator; `sudo` asks for the password in the
    /// terminal.
    fn sudo(&self, command: &[&str]) -> anyhow::Result<()> {
        let mut all = command.to_vec();
        if !self.is_root() {
            all.insert(0, "sudo");
        }
        let shown = all.join(" ");
        let status = Command::new(all[0])
            .args(&all[1..])
            .status()
            .with_context(|| format!("run `{shown}`"))?;
        if !status.success() {
            bail!("`{shown}` failed");
        }
        Ok(())
    }
}

/// What a command prints; its error is this one's.
fn output(command: &mut Command) -> anyhow::Result<String> {
    let shown = format!("{command:?}").replace('"', "");
    let out = command
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("run `{shown}`"))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        bail!("`{shown}` failed: {}", why.trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The programs beside this one: the agent, and `gannet` if it is there.
fn programs() -> anyhow::Result<Vec<PathBuf>> {
    let agent = std::env::current_exe()?.canonicalize()?;
    let gannet = agent.with_file_name("gannet");
    Ok([agent, gannet]
        .into_iter()
        .filter(|p| p.is_file())
        .collect())
}

/// Whether `a` and `b` have the same content.
fn same(a: &Path, b: &Path) -> bool {
    let size = |p: &Path| std::fs::metadata(p).map(|m| m.len()).ok();
    size(a).is_some()
        && size(a) == size(b)
        && std::fs::read(a).is_ok_and(|a| std::fs::read(b).is_ok_and(|b| a == b))
}

/// A path as text that fits on one line of a file.
fn text(path: &Path) -> anyhow::Result<&str> {
    path.to_str()
        .filter(|t| !t.contains(char::is_control))
        .with_context(|| format!("the path {} can't be used", path.display()))
}

/// `XDG_STATE_HOME`, if set: where the settings are, which systemd and
/// launchd don't know.
fn state_home() -> Option<PathBuf> {
    std::env::var_os("XDG_STATE_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
}

fn block_on<T>(work: impl Future<Output = T>) -> anyhow::Result<T> {
    Ok(tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(work))
}

/// Whether the agent answers now.
fn answers(me: &Account) -> bool {
    let endpoint = system::endpoint(me);
    block_on(async { gannet_api::connect(&endpoint).await.is_ok() }).unwrap_or(false)
}

/// Wait until the started agent answers.
fn answer(me: &Account) -> anyhow::Result<AgentInfo> {
    let endpoint = system::endpoint(me);
    let started = Instant::now();
    let info = block_on(async {
        loop {
            if let Ok(mut agent) = gannet_api::connect(&endpoint).await
                && let Ok(info) = agent.get_agent_info(GetAgentInfoRequest {}).await
            {
                return Some(info.into_inner());
            }
            if started.elapsed() > ANSWER_WITHIN {
                return None;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })?;
    info.with_context(|| {
        format!(
            "gannet was started, but doesn't run. The end of its log ({}):\n{}",
            system::log(me),
            system::end_of_log(me)
        )
    })
}

/// Stop the agent that answers this account, however it was started. Fine
/// when there is none.
fn quit_running(me: &Account) -> anyhow::Result<()> {
    for endpoint in [system::endpoint(me), Endpoint::default_for_user()] {
        block_on(async {
            let Ok(mut agent) = gannet_api::connect(&endpoint).await else {
                return Ok(());
            };
            agent
                .quit(QuitRequest {})
                .await
                .context("stop the agent that runs now")?;
            drop(agent);
            let asked = Instant::now();
            while gannet_api::connect(&endpoint).await.is_ok() {
                if asked.elapsed() > STOP_WITHIN {
                    bail!("the agent that runs now doesn't stop");
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            Ok(())
        })??;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_machine_is_visible_and_has_a_receive_folder() {
        let home = Path::new("/home/a");
        let new = filled_in(&Settings::default(), false, &Options::default(), home);
        assert_eq!(new.listen.as_deref(), Some(DEFAULT_LISTEN));
        assert_eq!(new.receive_folder.as_deref(), Some(&*home.join("gannet")));
    }

    #[test]
    fn settings_that_are_there_stay() {
        let home = Path::new("/home/a");
        let own = Settings {
            name: Some("Scanner".into()),
            listen: Some("10.0.0.1:7711".into()),
            receive_folder: Some("/data/in".into()),
            ..Default::default()
        };
        let none = Options::default();
        assert_eq!(filled_in(&own, true, &none, home), own);
        // Made invisible: it stays so, unless an address is asked for.
        let hidden = Settings {
            visible: Some(false),
            ..own.clone()
        };
        assert_eq!(filled_in(&hidden, true, &none, home), hidden);
        let asked = Options {
            listen: Some("0.0.0.0:7700".into()),
            receive_folder: Some("/data/other".into()),
        };
        let new = filled_in(&hidden, true, &asked, home);
        assert_eq!(new.listen, asked.listen);
        assert_eq!(new.visible, None);
        assert_eq!(new.receive_folder, asked.receive_folder);
        assert_eq!(new.name, own.name);
    }

    #[test]
    fn only_equal_files_are_the_same() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
        assert!(!same(&a, &b), "neither is there");
        std::fs::write(&a, "1").unwrap();
        assert!(!same(&a, &b));
        std::fs::write(&b, "2").unwrap();
        assert!(!same(&a, &b));
        std::fs::write(&b, "1").unwrap();
        assert!(same(&a, &b));
    }
}
