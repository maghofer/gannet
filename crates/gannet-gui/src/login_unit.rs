//! Starting the agent at login on Linux: a systemd unit of this user's own,
//! `gannet-agent.service`, linked from `default.target.wants` as `systemctl
//! --user enable` does. It needs no root, and works without a desktop too.
//! Where systemd doesn't run, an entry in the desktop's autostart folder takes
//! its place.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// In every file made here. One without it was made by the user.
const MADE_HERE: &str = "# Made by gannet: Settings, \"Start when I log in\".";

/// The files, for the user whose settings are in `config` (`~/.config`).
#[derive(Debug, Clone)]
pub struct LoginUnit {
    unit: PathBuf,
    /// What makes systemd start the unit.
    link: PathBuf,
    desktop: PathBuf,
}

impl LoginUnit {
    /// The files of the user whose settings are in `config`.
    pub fn in_config(config: &Path) -> Self {
        let units = config.join("systemd/user");
        Self {
            unit: units.join("gannet-agent.service"),
            link: units.join("default.target.wants/gannet-agent.service"),
            desktop: config.join("autostart/gannet-agent.desktop"),
        }
    }

    /// This user's.
    pub fn of_this_user() -> io::Result<Self> {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|c| c.is_absolute())
            .or_else(|| Some(std::env::home_dir()?.join(".config")))
            .ok_or_else(|| io::Error::other("your home folder is unknown"))?;
        Ok(Self::in_config(&config))
    }

    /// Whether an agent starts at login: the files are there, and so is the
    /// program they name.
    pub fn is_on(&self) -> bool {
        let starts = |file: &Path| {
            fs::read_to_string(file).is_ok_and(|text| {
                let program = text.lines().find_map(|l| l.strip_prefix(PROGRAM));
                !text.contains(MADE_HERE) || program.is_some_and(|p| Path::new(p).is_file())
            })
        };
        // A link whose unit is gone can't be read.
        starts(&self.link) || starts(&self.desktop)
    }

    /// Start `agent` at each login from now on, with systemd if that runs
    /// this PC. `state_home` is `XDG_STATE_HOME`, if set: where the agent
    /// keeps who this PC is, which systemd may not know.
    pub fn turn_on(
        &self,
        agent: &Path,
        state_home: Option<&Path>,
        systemd: bool,
    ) -> io::Result<()> {
        if !systemd {
            return write(&self.desktop, &desktop_entry(text(agent)?));
        }
        // One that the user wrote is used as it is.
        if made_here(&self.unit) || !self.unit.exists() {
            let state_home = state_home.map(text).transpose()?;
            write(&self.unit, &unit(text(agent)?, state_home))?;
        }
        if let Some(folder) = self.link.parent() {
            fs::create_dir_all(folder)?;
        }
        remove(&self.link)?;
        std::os::unix::fs::symlink(&self.unit, &self.link)?;
        // Not started twice.
        self.remove_desktop_entry()
    }

    /// No longer start it at login. One that runs goes on.
    pub fn turn_off(&self) -> io::Result<()> {
        remove(&self.link)?;
        if made_here(&self.unit) {
            remove(&self.unit)?;
        }
        self.remove_desktop_entry()
    }

    fn remove_desktop_entry(&self) -> io::Result<()> {
        if made_here(&self.desktop) {
            remove(&self.desktop)?;
        }
        Ok(())
    }
}

/// Whether systemd runs this PC (as `sd_booted` tells it).
pub fn systemd_runs() -> bool {
    Path::new("/run/systemd/system").is_dir()
}

/// Have the user's systemd read the changed files. Without it, it does so at
/// the next login. Doesn't wait for that.
pub fn tell_systemd() {
    use std::process::{Command, Stdio};
    std::thread::spawn(|| {
        let _ = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}

/// Before the program's plain path, in a comment: in the lines that start it,
/// it is quoted.
const PROGRAM: &str = "# Program: ";

fn unit(agent: &str, state_home: Option<&str>) -> String {
    let quoted = |t: &str| {
        t.replace('\\', r"\\")
            .replace('"', "\\\"")
            .replace('%', "%%")
    };
    let state = state_home.map_or_else(String::new, |dir| {
        format!("Environment=\"XDG_STATE_HOME={}\"\n", quoted(dir))
    });
    // systemd takes no program with such a character in its path.
    let env = if agent.contains(['"', '\'', '\\']) {
        "/usr/bin/env "
    } else {
        ""
    };
    // The colon: a $ in the path is only a $. The agent may take 30 s to wind
    // its copies down. It is not started again when it ends, so that
    // quitting gannet works.
    format!(
        "{MADE_HERE}\n\
         # Turning that off deletes this file.\n\
         {PROGRAM}{agent}\n\
         [Unit]\n\
         Description=gannet agent (copies files in the background)\n\
         ConditionFileIsExecutable={}\n\
         \n\
         [Service]\n\
         ExecStart=:{env}\"{}\"\n\
         {state}\
         TimeoutStopSec=40\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n",
        agent.replace('%', "%%"),
        quoted(agent),
    )
}

fn desktop_entry(agent: &str) -> String {
    // Quoted for the command line first, then as a value of the file.
    let mut quoted = String::new();
    for c in agent.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    let value = quoted.replace('\\', r"\\").replace('%', "%%");
    format!(
        "{MADE_HERE}\n\
         # Turning that off deletes this file.\n\
         {PROGRAM}{agent}\n\
         [Desktop Entry]\n\
         Type=Application\n\
         Name=gannet agent\n\
         Comment=Copies files in the background\n\
         Exec=\"{value}\"\n\
         TryExec={}\n\
         Terminal=false\n\
         NoDisplay=true\n",
        agent.replace('\\', r"\\"),
    )
}

/// A path as text that fits on one line.
fn text(path: &Path) -> io::Result<&str> {
    path.to_str()
        .filter(|t| !t.contains(char::is_control))
        .ok_or_else(|| io::Error::other(format!("the path {} can't be used", path.display())))
}

fn made_here(file: &Path) -> bool {
    fs::read_to_string(file).is_ok_and(|text| text.contains(MADE_HERE))
}

/// Write a file, whole or not at all.
fn write(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = file.with_extension("new");
    fs::write(&new, text)?;
    fs::rename(&new, file)
}

fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A user's settings folder for a test, and an agent with an awkward path.
    fn user(name: &str) -> (PathBuf, LoginUnit, PathBuf) {
        let dir = std::env::temp_dir().join(format!("gannet-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let agent = dir.join("a $HOME 100% \"b\" \\ c/gannet-agent");
        fs::create_dir_all(agent.parent().unwrap()).unwrap();
        fs::write(&agent, "").unwrap();
        (
            dir.clone(),
            LoginUnit::in_config(&dir.join("config")),
            agent,
        )
    }

    /// Every file and link below `dir`.
    fn files(dir: &Path) -> usize {
        let Ok(entries) = fs::read_dir(dir) else {
            return 0;
        };
        entries
            .map(|e| e.unwrap())
            .map(|e| {
                if e.file_type().unwrap().is_dir() {
                    files(&e.path())
                } else {
                    1
                }
            })
            .sum()
    }

    #[test]
    fn it_is_turned_on_and_off_again() {
        for systemd in [true, false] {
            let (dir, login, agent) = user(&format!("login-{systemd}"));
            assert!(!login.is_on());
            login.turn_off().unwrap();

            login.turn_on(&agent, None, systemd).unwrap();
            login.turn_on(&agent, None, systemd).unwrap();
            assert!(login.is_on());
            fs::rename(&agent, dir.join("moved")).unwrap();
            assert!(!login.is_on(), "the agent is gone");
            fs::rename(dir.join("moved"), &agent).unwrap();

            login.turn_off().unwrap();
            assert!(!login.is_on());
            assert_eq!(files(&dir.join("config")), 0);
            fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn only_one_of_the_two_starts_it() {
        let (dir, login, agent) = user("login-both");
        login.turn_on(&agent, None, false).unwrap();
        login.turn_on(&agent, None, true).unwrap();
        assert!(login.is_on() && !login.desktop.exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A unit of that name that the user wrote is switched, not changed.
    #[test]
    fn the_users_own_unit_stays() {
        let (dir, login, agent) = user("login-own");
        let own = "[Service]\nExecStart=/opt/gannet-agent --listen 0.0.0.0:7711\n";
        write(&login.unit, own).unwrap();
        assert!(!login.is_on());
        login.turn_on(&agent, None, true).unwrap();
        assert!(login.is_on());
        login.turn_off().unwrap();
        assert!(!login.is_on());
        assert_eq!(fs::read_to_string(&login.unit).unwrap(), own);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn paths_are_quoted() {
        let text = unit("/a $b 5%/x", None);
        assert!(text.contains("\nExecStart=:\"/a $b 5%%/x\"\n"), "{text}");
        let text = unit("/a $b 5% \"c\"/x", Some("/s 1%"));
        assert!(
            text.contains("\nExecStart=:/usr/bin/env \"/a $b 5%% \\\"c\\\"/x\"\n"),
            "{text}"
        );
        assert!(text.contains("\nConditionFileIsExecutable=/a $b 5%% \"c\"/x\n"));
        assert!(text.contains("\nEnvironment=\"XDG_STATE_HOME=/s 1%%\"\n"));
        let text = desktop_entry("/a $b 5%/x");
        assert!(text.contains("\nExec=\"/a \\\\$b 5%%/x\"\n"), "{text}");
        let (dir, login, _) = user("login-line");
        assert!(login.turn_on(Path::new("/a\nb"), None, true).is_err());
        assert_eq!(files(&dir.join("config")), 0);
        fs::remove_dir_all(&dir).unwrap();
    }
}
