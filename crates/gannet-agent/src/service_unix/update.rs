//! `gannet-agent service update`, which `gannet update` runs: one command
//! over SSH instead of the window's Update button. It looks for a new version
//! only when someone runs it.

use std::io::{IsTerminal as _, Write as _};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, anyhow, bail};
use gannet_agent::default_state_dir;
use gannet_api::text::human_bytes;
use gannet_update::{Progress, Release, Source, Version};

use super::{Account, system};

pub fn update(me: &Account, only_check: bool) -> anyhow::Result<()> {
    let this = Version::parse(env!("CARGO_PKG_VERSION")).context("this version has no number")?;
    if !only_check {
        // Otherwise the new one would be installed beside this one.
        let this_program = std::env::current_exe()?.canonicalize()?;
        if !is_installed(&this_program, system::installed_agent(me).as_deref()) {
            bail!(
                "only a gannet that `gannet-agent service install` installed for {} updates \
                 itself this way, and {} is not one. Update it the way it came here, or download \
                 the new version from {}/releases",
                me.name,
                this_program.display(),
                env!("CARGO_PKG_REPOSITORY")
            );
        }
    }
    let release = Source::published()
        .latest()
        .map_err(|e| anyhow!("can't look for a new version: {e}"))?;
    if release.version <= this {
        println!("gannet {this} is the newest version");
        return Ok(());
    }
    println!("gannet {} is out, this is {this}.", release.version);
    println!("What is new: {}", Release::page(release.version));
    if only_check {
        println!("`gannet update` installs it.");
        return Ok(());
    }

    // Not the folder for temporary files: programs may not run from there.
    let folder = default_state_dir().join("update");
    let programs = download(&release, &folder).map_err(|e| anyhow!("nothing was changed: {e}"))?;
    let installed = Command::new(programs.join("gannet-agent"))
        .args(["service", "install"])
        .status();
    let _ = std::fs::remove_dir_all(&folder);
    // It has said why.
    if !installed.context("run the new version")?.success() {
        bail!("the update to gannet {} did not finish", release.version);
    }
    Ok(())
}

/// Whether `program` is the agent that `install` put at `installed`.
fn is_installed(program: &Path, installed: Option<&Path>) -> bool {
    installed
        .and_then(|i| i.canonicalize().ok())
        .is_some_and(|i| i == program)
}

/// Shows how far it is, in a terminal.
fn download(release: &Release, folder: &Path) -> Result<std::path::PathBuf, String> {
    let mut terminal = std::io::stderr();
    let shown = terminal.is_terminal();
    let progress = Progress::default();
    std::thread::scope(|scope| {
        let fetching = scope.spawn(|| release.programs(folder, &progress));
        while shown && !fetching.is_finished() {
            let (done, total) = progress.bytes();
            if total > 0 {
                let (done, total) = (human_bytes(done), human_bytes(total));
                let _ = write!(terminal, "\r\x1b[KDownloading: {done} of {total}");
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if shown {
            let _ = write!(terminal, "\r\x1b[K");
        }
        fetching
            .join()
            .unwrap_or_else(|_| Err("gannet failed".into()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_installed_agent_counts() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        let (agent, link) = (dir.join("gannet-agent"), dir.join("link"));
        std::fs::write(&agent, "").unwrap();
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert!(is_installed(&agent, Some(&agent)));
        assert!(is_installed(&agent, Some(&link.join("gannet-agent"))));
        assert!(!is_installed(&agent, None));
        assert!(!is_installed(&agent, Some(&dir.join("gone"))));
        std::fs::write(dir.join("other"), "").unwrap();
        assert!(!is_installed(&agent, Some(&dir.join("other"))));
    }
}
