//! gannet from a release's `.tar.gz`: the programs alone, for a machine
//! without a screen. They are put in place by the new agent itself
//! (`gannet-agent service install`), so this only gets them.

use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::{Progress, Release};

/// The programs a machine without a screen needs.
const PROGRAMS: [&str; 2] = ["gannet-agent", "gannet"];

impl Release {
    /// Download this release's programs for this system into `folder`, check
    /// them, and unpack them there. What was in `folder` before is deleted,
    /// and so is `folder` if this fails. Returns where the programs are. The
    /// error is a sentence's end.
    pub fn programs(&self, folder: &Path, progress: &Progress) -> Result<PathBuf, String> {
        let programs = self.unpacked(folder, progress);
        if programs.is_err() {
            let _ = fs::remove_dir_all(folder);
        }
        programs
    }

    fn unpacked(&self, folder: &Path, progress: &Progress) -> Result<PathBuf, String> {
        let cannot_write = |e: io::Error| format!("can't write to {}: {e}", folder.display());
        match fs::remove_dir_all(folder) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(cannot_write(e)),
            _ => {}
        }
        // Nobody else gets to change what is about to run.
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)
            .map_err(cannot_write)?;
        let name = self.folder_name();
        let archive = folder.join(format!("{name}.tar.gz"));
        self.fetch(&format!("{name}.tar.gz"), &archive, progress)?;

        let mut tar = Command::new("tar");
        tar.arg("-xzf").arg(&archive).arg("-C").arg(folder);
        // To root, it would give the files to whoever packed them.
        tar.arg("--no-same-owner");
        output(tar).map_err(|e| format!("can't unpack the download: {e}"))?;
        let _ = fs::remove_file(&archive);

        // Better to learn now than from an agent that does not start.
        let programs = folder.join(name);
        for program in PROGRAMS {
            let mut version = Command::new(programs.join(program));
            version.arg("--version");
            let said = output(version)
                .map_err(|e| format!("the new version does not start on this system: {e}"))?;
            if said.trim() != format!("{program} {}", self.version) {
                return Err(format!("the new {program} says it is {:?}", said.trim()));
            }
        }
        Ok(programs)
    }

    /// The folder in the `.tar.gz` for this system, and that file's name.
    fn folder_name(&self) -> String {
        // As the release workflow has them.
        let arch = match std::env::consts::ARCH {
            "aarch64" if cfg!(target_os = "macos") => "arm64",
            arch => arch,
        };
        format!("gannet-v{}-{}-{arch}", self.version, std::env::consts::OS)
    }
}

/// What `command` prints, if it ends well. The error has what it complains
/// about.
pub(crate) fn output(mut command: Command) -> Result<String, String> {
    command.stdin(Stdio::null());
    let mut tries = 0;
    let output = loop {
        match command.output() {
            // Another program started at this moment holds it open, until it
            // gets going itself.
            Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy && tries < 50 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return Err(e.to_string()),
            Ok(output) => break output,
        }
    };
    if !output.status.success() {
        let why = String::from_utf8_lossy(&output.stderr);
        return Err(match why.trim() {
            "" => output.status.to_string(),
            why => why.to_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use sha2::{Digest as _, Sha256};

    use super::*;
    use crate::testing::{Site, scratch};

    /// Release 0.4.0, whose programs are these scripts.
    fn release(dir: &Path, agent: &str, gannet: &str) -> (Site, Release) {
        let name = Release::bare(crate::Version::parse("0.4.0").unwrap()).folder_name();
        let packed = dir.join("packed").join(&name);
        fs::create_dir_all(&packed).unwrap();
        for (program, text) in [("gannet-agent", agent), ("gannet", gannet)] {
            let file = packed.join(program);
            fs::write(&file, text).unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut tar = Command::new("tar");
        tar.arg("-C").arg(dir.join("packed"));
        tar.arg("-czf").arg(dir.join("a.tar.gz")).arg(&name);
        output(tar).unwrap();
        let archive = fs::read(dir.join("a.tar.gz")).unwrap();
        let sum: String = Sha256::digest(&archive)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let file = format!("{name}.tar.gz");
        let site = Site::with(&[
            (&file, &archive),
            ("SHA256SUMS.txt", format!("{sum}  {file}\n").as_bytes()),
        ]);
        let release = site.source().latest().unwrap();
        (site, release)
    }

    fn says(text: &str) -> String {
        format!("#!/bin/sh\necho {text}\n")
    }

    #[test]
    fn the_programs_are_unpacked() {
        let dir = scratch("tarball");
        let (_site, release) = release(&dir, &says("gannet-agent 0.4.0"), &says("gannet 0.4.0"));
        let folder = dir.join("state/update");
        // What an earlier try left does not matter.
        fs::create_dir_all(folder.join("old")).unwrap();
        let programs = release.programs(&folder, &Progress::default()).unwrap();
        assert!(programs.starts_with(&folder));
        for program in PROGRAMS {
            assert!(programs.join(program).is_file());
        }
        // Not the download, nor what was there before.
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_does_not_start_is_refused() {
        let good = says("gannet-agent 0.4.0");
        for (agent, gannet, expected) in [
            (
                "#!/bin/sh\necho GLIBC_9 >&2\nexit 1\n",
                "",
                "start on this system: GLIBC_9",
            ),
            ("#!/nowhere/sh\n", "", "does not start"),
            (&good, &says("gannet 0.4.0-dev"), "0.4.0-dev"),
            (&says("gannet-agent 0.3.0"), "", "0.3.0"),
        ] {
            let dir = scratch("tarball-broken");
            let (_site, release) = release(&dir, agent, gannet);
            let folder = dir.join("update");
            let why = release.programs(&folder, &Progress::default()).unwrap_err();
            assert!(why.contains(expected), "{why}");
            assert!(!folder.exists());
            fs::remove_dir_all(dir).unwrap();
        }
    }

    /// Such as while the files for the Mac are not there yet.
    #[test]
    fn a_release_without_them_is_named() {
        let dir = scratch("tarball-none");
        let release = Release::bare(crate::Version::parse("0.4.0").unwrap());
        let folder = dir.join("update");
        let why = release.programs(&folder, &Progress::default()).unwrap_err();
        assert!(why.contains("the release has no gannet-v0.4.0-"), "{why}");
        assert!(!folder.exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
