//! Starting the agent at login on a Mac: a file in `~/Library/LaunchAgents`,
//! which launchd reads whenever this user logs in. The user can turn it off
//! in macOS too (System Settings, Login Items), which leaves the file there.

use std::io;
use std::path::{Path, PathBuf};

/// What launchd knows the agent as; also the file's name.
pub const LABEL: &str = "io.github.maghofer.gannet.agent";

/// The app's own name in the system (`scripts/build-dmg.sh`).
const APP: &str = "io.github.maghofer.gannet";

/// Where the file goes for the user whose folder is `home`.
pub fn file_in(home: &Path) -> PathBuf {
    home.join(format!("Library/LaunchAgents/{LABEL}.plist"))
}

/// Whether launchd starts an agent at login: the file is there, and so is the
/// program it names. (Without the program, as after the app was moved,
/// nothing starts.)
pub fn is_on(home: &Path) -> bool {
    std::fs::read_to_string(file_in(home))
        .is_ok_and(|text| program(&text).is_none_or(|p| p.is_file()))
}

/// Start `agent` at each login from now on.
pub fn turn_on(home: &Path, agent: &Path) -> io::Result<()> {
    if !stays(agent) {
        return Err(io::Error::other(
            "gannet runs from a disk image or an external disk, or macOS runs it from a \
             temporary place. Move gannet to Applications, open it there and try again.",
        ));
    }
    let text = plist(home, agent)?;
    let file = file_in(home);
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // Whole or not at all. Not named .plist, so launchd leaves it alone.
    let new = file.with_extension("new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, &file)
}

/// No longer start it at login. One that runs goes on.
pub fn turn_off(home: &Path) -> io::Result<()> {
    match std::fs::remove_file(file_in(home)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Whether `agent` is where it will also be at the next login. The disk image
/// and other disks may be gone by then. An app that was downloaded and not
/// moved yet runs from a folder macOS makes up each time.
fn stays(agent: &Path) -> bool {
    !agent.starts_with("/Volumes") && !agent.iter().any(|part| part == "AppTranslocation")
}

/// The file's text.
fn plist(home: &Path, agent: &Path) -> io::Result<String> {
    let text = |path: &Path| {
        path.to_str()
            .map(escape)
            .ok_or_else(|| io::Error::other(format!("{} is no valid text", path.display())))
    };
    let program = text(agent)?;
    let log = text(&home.join("Library/Logs/gannet-agent.log"))?;
    // Whose agent it is: macOS then shows gannet's name in Login Items, and
    // asks once, for the app, whether it may use the local network.
    let app = if agent
        .iter()
        .any(|p| Path::new(p).extension() == Some("app".as_ref()))
    {
        format!("    <key>AssociatedBundleIdentifiers</key>\n    <string>{APP}</string>\n")
    } else {
        String::new()
    };
    // Interactive: copies are not slowed down as background work. The agent
    // may take 30 s to wind its copies down. It is not started again when it
    // ends, so that quitting gannet works.
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<!-- Made by gannet: Settings, "Start when I log in". -->
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{program}</string>
    </array>
{app}    <key>RunAtLoad</key>
    <true/>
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

/// The program that such a file starts, if it can be told.
fn program(plist: &str) -> Option<PathBuf> {
    let (_, rest) = plist.split_once("<key>ProgramArguments</key>")?;
    let (_, rest) = rest.split_once("<string>")?;
    let (program, _) = rest.split_once("</string>")?;
    Some(PathBuf::from(unescape(program)))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty home folder of its own for a test.
    fn home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("gannet-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        home
    }

    #[test]
    fn it_is_turned_on_and_off_again() {
        let home = home("login <&> on");
        let agent = home.join("gannet.app/Contents/MacOS/gannet-agent");
        std::fs::create_dir_all(agent.parent().unwrap()).unwrap();
        std::fs::write(&agent, "").unwrap();
        assert!(!is_on(&home));
        turn_off(&home).unwrap();

        turn_on(&home, &agent).unwrap();
        assert!(is_on(&home));
        let text = std::fs::read_to_string(file_in(&home)).unwrap();
        assert_eq!(program(&text).unwrap(), agent);
        assert!(text.contains(&format!("<string>{APP}</string>")));
        #[cfg(target_os = "macos")]
        valid(&file_in(&home));

        std::fs::remove_file(&agent).unwrap();
        assert!(!is_on(&home), "the app is gone");
        std::fs::write(&agent, "").unwrap();
        turn_on(&home, &agent).unwrap();
        turn_off(&home).unwrap();
        assert!(!is_on(&home));
        let left = std::fs::read_dir(file_in(&home).parent().unwrap()).unwrap();
        assert_eq!(left.count(), 0);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn an_agent_outside_the_app_has_no_app() {
        let text = plist(Path::new("/Users/a"), Path::new("/opt/gannet/gannet-agent")).unwrap();
        assert!(!text.contains("AssociatedBundleIdentifiers"));
    }

    #[test]
    fn a_place_that_goes_away_is_refused() {
        let home = home("login-place");
        for agent in [
            "/Volumes/gannet/gannet.app/Contents/MacOS/gannet-agent",
            "/private/var/folders/x/T/AppTranslocation/1-2/d/gannet.app/Contents/MacOS/gannet-agent",
        ] {
            let e = turn_on(&home, Path::new(agent)).unwrap_err();
            assert!(e.to_string().contains("Applications"));
        }
        assert!(!is_on(&home));
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// The scripts that build the app and the file for a Mac without a user
    /// use the same names.
    #[test]
    fn the_app_has_that_name() {
        let script = include_str!("../../../scripts/build-dmg.sh");
        assert!(script.contains(&format!(
            "<key>CFBundleIdentifier</key><string>{APP}</string>"
        )));
    }

    #[cfg(target_os = "macos")]
    fn valid(file: &Path) {
        let lint = std::process::Command::new("/usr/bin/plutil")
            .arg("-lint")
            .arg(file)
            .output()
            .unwrap();
        assert!(lint.status.success(), "{lint:?}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_ready_made_daemon_is_valid() {
        valid(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../contrib/{}.plist",
            LABEL.replace("agent", "daemon")
        )));
    }
}
