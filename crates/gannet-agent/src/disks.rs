//! Which disks a job uses, to tell which jobs have to wait for each other.

use std::collections::HashSet;
use std::path::Path;

/// Something that one job at a time uses: a volume that is written to, or a
/// hard disk, whatever is done with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    /// The same for all paths on it.
    pub key: String,
    /// What the user knows it as (`E:\`, `/mnt/scans`): where the job's own
    /// files are on it. Empty if that says nothing.
    pub name: String,
}

/// The disks of a folder that a job has to itself, whether it exists yet or
/// not: the volume, and the hard disks that is on.
pub fn used_by(folder: &Path) -> Vec<Disk> {
    let volume = volume_of(folder);
    let mut disks = hard_disks_of([folder]);
    disks.insert(0, volume);
    disks
}

/// The hard disks that `paths` are on: what a job only reads. Several can
/// read from an SSD at once without slowing each other down; a share says
/// nothing of the disks behind it.
pub fn hard_disks_of<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Vec<Disk> {
    let mut volumes = HashSet::new();
    let mut disks: Vec<Disk> = Vec::new();
    for path in paths {
        let volume = volume_of(path);
        if !volumes.insert(volume.key) {
            continue;
        }
        for disk in gannet_sys::hard_disks::hard_disks_of(nearest(path)) {
            let key = format!("hard disk {disk}");
            if disks.iter().all(|d| d.key != key) {
                disks.push(Disk {
                    key,
                    name: volume.name.clone(),
                });
            }
        }
    }
    disks
}

/// `path`, or the nearest folder above it that exists.
fn nearest(path: &Path) -> &Path {
    path.ancestors().find(|p| p.exists()).unwrap_or(path)
}

/// The volume `path` is on, as far as can be told: on Unix, the device.
fn volume_of(path: &Path) -> Disk {
    let p = nearest(path);
    #[cfg(windows)]
    if let Some(v) = gannet_sys::direct::volume_of(p) {
        let name = v.trim_start_matches(r"\\?\");
        return Disk {
            key: v.to_lowercase(),
            // `E:\`, but `\\nas\scans`, as elsewhere.
            name: match name.len() {
                0..=3 => name.to_uppercase(),
                _ => name.trim_end_matches('\\').to_owned(),
            },
        };
    }
    #[cfg(unix)]
    if let Ok(m) = std::fs::metadata(p) {
        let dev = std::os::unix::fs::MetadataExt::dev(&m);
        return Disk {
            key: format!("dev:{dev}"),
            name: mount_of(p, dev),
        };
    }
    let key = (p.components().next())
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .unwrap_or_default();
    Disk {
        key,
        name: String::new(),
    }
}

/// Where the device `dev` that `path` is on is mounted; empty for `/`.
#[cfg(unix)]
fn mount_of(path: &Path, dev: u64) -> String {
    use std::os::unix::fs::MetadataExt as _;
    let on_it = |p: &&Path| std::fs::metadata(p).is_ok_and(|m| m.dev() == dev);
    // A link can lead to another disk than the folder it is in.
    let real = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    match real.ancestors().take_while(on_it).last() {
        Some(top) if top.parent().is_some() => top.display().to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_on_the_disks_of_the_one_above_it() {
        let dir = tempfile::tempdir().unwrap();
        let disks = used_by(dir.path());
        assert_eq!(used_by(&dir.path().join("not/there/yet")), disks);
        let read = hard_disks_of([dir.path(), &dir.path().join("a")]);
        assert_eq!(read, disks[1..]);
        assert!(!disks[0].key.is_empty());
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_disk_is_called_by_where_it_is_mounted() {
        assert_eq!(volume_of(Path::new("/proc/sys")).name, "/proc");
        assert_eq!(volume_of(Path::new("/")).name, "");
    }

    #[test]
    #[cfg(windows)]
    fn a_disk_is_called_by_its_letter() {
        let name = volume_of(Path::new(r"c:\windows\system32")).name;
        assert_eq!(name, r"C:\");
    }
}
