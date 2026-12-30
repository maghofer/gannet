//! Which hard disks a folder is on, to keep two copies from making the heads
//! of one move back and forth between them.

use std::path::Path;

/// The hard disks that hold `path`, named so that two paths on one disk give
/// the same name, also on different partitions of it. Empty for an SSD, a
/// share, and where the system does not say (always on macOS).
pub fn hard_disks_of(path: &Path) -> Vec<String> {
    #[cfg(any(windows, target_os = "linux"))]
    let mut disks = sys::hard_disks_of(path).unwrap_or_default();
    #[cfg(not(any(windows, target_os = "linux")))]
    let mut disks: Vec<String> = {
        let _ = path;
        Vec::new()
    };
    disks.sort();
    disks.dedup();
    disks
}

#[cfg(target_os = "linux")]
mod sys {
    use std::ffi::OsString;
    use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
    use std::os::unix::fs::MetadataExt as _;
    use std::path::{Path, PathBuf};

    pub fn hard_disks_of(path: &Path) -> Option<Vec<String>> {
        let dev = std::fs::metadata(path).ok()?.dev();
        let dev = match libc::major(dev) {
            // Btrfs and some others have a number of their own, which is no
            // disk's: ask what is mounted there.
            0 => {
                let path = path.canonicalize().ok()?;
                let mounts = std::fs::read("/proc/self/mountinfo").ok()?;
                std::fs::metadata(mounted_from(&mounts, &path)?)
                    .ok()?
                    .rdev()
            }
            _ => dev,
        };
        let block = format!("/sys/dev/block/{}:{}", libc::major(dev), libc::minor(dev));
        let mut found = Vec::new();
        collect(&Path::new(&block).canonicalize().ok()?, &mut found, 0);
        Some(found)
    }

    /// The device that is mounted where `path` is.
    pub fn mounted_from(mountinfo: &[u8], path: &Path) -> Option<PathBuf> {
        let mut best: Option<(usize, PathBuf)> = None;
        for line in mountinfo.split(|b| *b == b'\n') {
            let mut fields = line.split(|b| *b == b' ');
            let Some(at) = fields.nth(4).map(unescape) else {
                continue;
            };
            // After any number of tags and a dash: the type, then the device.
            let Some(from) = fields.skip_while(|f| *f != b"-").nth(2).map(unescape) else {
                continue;
            };
            let len = at.as_os_str().len();
            // Of two at the same place, the later one covers the other.
            if path.starts_with(&at) && best.as_ref().is_none_or(|(l, _)| len >= *l) {
                best = Some((len, from));
            }
        }
        best.map(|(_, from)| from).filter(|f| f.is_absolute())
    }

    /// Spaces and the like are written as `\040`.
    fn unescape(field: &[u8]) -> PathBuf {
        let mut out = Vec::with_capacity(field.len());
        let mut rest = field;
        while let Some((&b, after)) = rest.split_first() {
            let code = (b == b'\\')
                .then(|| after.get(..3))
                .flatten()
                .and_then(|d| std::str::from_utf8(d).ok())
                .and_then(|d| u8::from_str_radix(d, 8).ok());
            match code {
                Some(c) => {
                    out.push(c);
                    rest = &after[3..];
                }
                None => {
                    out.push(b);
                    rest = after;
                }
            }
        }
        OsString::from_vec(out).into()
    }

    /// Add the hard disks under `block`, a device's folder in /sys: the disk
    /// of a partition, all those of a RAID, a volume group or an encrypted
    /// disk.
    pub fn collect(block: &Path, found: &mut Vec<String>, depth: u32) {
        if depth > 8 {
            return;
        }
        let disk = match block.join("partition").exists() {
            true => block.parent().unwrap_or(block),
            false => block,
        };
        let under: Vec<PathBuf> = std::fs::read_dir(disk.join("slaves"))
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok()?.path().canonicalize().ok())
            .collect();
        for u in &under {
            collect(u, found, depth + 1);
        }
        let turns = || std::fs::read_to_string(disk.join("queue/rotational"));
        if under.is_empty()
            && turns().is_ok_and(|s| s.trim() == "1")
            && let Some(name) = disk.file_name()
        {
            found.push(String::from_utf8_lossy(name.as_bytes()).into_owned());
        }
    }
}

#[cfg(windows)]
mod sys {
    use std::fs::{File, OpenOptions};
    use std::os::windows::ffi::OsStrExt as _;
    use std::os::windows::fs::OpenOptionsExt as _;
    use std::os::windows::io::AsRawHandle as _;
    use std::path::Path;

    use windows_sys::Win32::Storage::FileSystem::GetVolumeNameForVolumeMountPointW;
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::{DISK_EXTENT, VOLUME_DISK_EXTENTS};

    use crate::direct;

    /// `CTL_CODE(IOCTL_VOLUME_BASE, 0, METHOD_BUFFERED, FILE_ANY_ACCESS)`; not
    /// in windows-sys.
    const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;

    /// Disks one volume can span here; one over more is as if on an SSD.
    const MOST: usize = 64;

    #[repr(C)]
    struct Extents {
        head: VOLUME_DISK_EXTENTS,
        more: [DISK_EXTENT; MOST - 1],
    }

    pub fn hard_disks_of(path: &Path) -> Option<Vec<String>> {
        let numbers = disks_of(&open_volume(path)?)?;
        let turns = |n: &u32| {
            let disk = open(&format!(r"\\.\PhysicalDrive{n}"));
            disk.and_then(|d| direct::seek_penalty(&d)) == Some(true)
        };
        Some(
            (numbers.iter())
                .filter(|n| turns(n))
                .map(|n| format!("disk {n}"))
                .collect(),
        )
    }

    /// Opened only to ask about it, which needs no rights.
    fn open(name: &str) -> Option<File> {
        OpenOptions::new().access_mode(0).open(name).ok()
    }

    /// The volume `path` is on, also one that is mounted in a folder.
    fn open_volume(path: &Path) -> Option<File> {
        let mut root = direct::volume_of(path)?;
        if !root.ends_with('\\') {
            root.push('\\');
        }
        let root: Vec<u16> = Path::new(&root)
            .as_os_str()
            .encode_wide()
            .chain([0])
            .collect();
        let mut name = [0u16; 64];
        // SAFETY: `root` is NUL-terminated; `name` holds `name.len()` u16s.
        let ok = unsafe {
            GetVolumeNameForVolumeMountPointW(root.as_ptr(), name.as_mut_ptr(), name.len() as u32)
        };
        if ok == 0 {
            // A share, or a letter that stands for a folder.
            return None;
        }
        let end = name.iter().position(|c| *c == 0)?;
        // Without the backslash at its end, which would mean its top folder.
        open(String::from_utf16_lossy(&name[..end]).trim_end_matches('\\'))
    }

    /// The numbers of the disks that `volume` is on.
    fn disks_of(volume: &File) -> Option<Vec<u32>> {
        let mut answer = Extents {
            head: VOLUME_DISK_EXTENTS::default(),
            more: [DISK_EXTENT::default(); MOST - 1],
        };
        let mut written = 0u32;
        // SAFETY: `volume` is open for the whole call; `answer` is writable
        // for its size, there is no input, and `written` is writable.
        let ok = unsafe {
            DeviceIoControl(
                volume.as_raw_handle(),
                IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
                std::ptr::null(),
                0,
                std::ptr::from_mut(&mut answer).cast(),
                std::mem::size_of::<Extents>() as u32,
                &mut written,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return None;
        }
        let all = answer.head.Extents.iter().chain(&answer.more);
        Some(
            all.take(answer.head.NumberOfDiskExtents as usize)
                .map(|e| e.DiskNumber)
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asking_is_harmless_and_gives_the_same_each_time() {
        let dir = tempfile::tempdir().unwrap();
        let disks = hard_disks_of(dir.path());
        std::fs::create_dir(dir.path().join("in")).unwrap();
        assert_eq!(hard_disks_of(&dir.path().join("in")), disks);
        assert!(hard_disks_of(&dir.path().join("not there")).is_empty());
    }

    /// On one disk, both ways to ask agree.
    #[test]
    #[cfg(windows)]
    fn a_hard_disk_is_one_with_a_seek_penalty() {
        let dir = std::env::temp_dir();
        let turns = crate::direct::has_seek_penalty(&dir) == Some(true);
        assert_eq!(!hard_disks_of(&dir).is_empty(), turns);
    }

    #[cfg(target_os = "linux")]
    mod linux {
        use super::super::sys::{collect, mounted_from};
        use std::path::Path;

        #[test]
        fn the_device_is_that_of_the_mount_a_path_is_in() {
            let mounts = b"22 1 0:21 / / rw - btrfs /dev/sda2 rw,subvol=/@\n\
                30 22 0:21 /@home /home rw shared:3 master:1 - btrfs /dev/sda2 rw\n\
                31 22 0:44 / /mnt/my\\040disk rw,noatime shared:9 - fuseblk /dev/sdb1 rw\n\
                32 22 0:50 / /mnt/nas rw - nfs4 nas:/scans rw\n\
                33 22 0:51 / /over rw - tmpfs tmpfs rw\n\
                34 33 0:52 / /over rw - btrfs /dev/sdc1 rw\n";
            let of = |p: &str| mounted_from(mounts, Path::new(p));
            assert_eq!(of("/home/x").as_deref(), Some(Path::new("/dev/sda2")));
            assert_eq!(
                of("/mnt/my disk/a").as_deref(),
                Some(Path::new("/dev/sdb1"))
            );
            assert_eq!(of("/mnt/my").as_deref(), Some(Path::new("/dev/sda2")));
            assert_eq!(of("/mnt/nas/a"), None);
            assert_eq!(of("/over/a").as_deref(), Some(Path::new("/dev/sdc1")));
        }

        /// Two partitions of a hard disk, an SSD, and an encrypted RAID over
        /// both.
        #[test]
        fn what_lies_under_a_device_is_found() {
            let sys = tempfile::tempdir().unwrap();
            // As the real ones, which are canonical.
            let sys = sys.path().canonicalize().unwrap();
            let disk = |name: &str, rotational: &str| {
                std::fs::create_dir_all(sys.join(name).join("queue")).unwrap();
                std::fs::create_dir_all(sys.join(name).join("slaves")).unwrap();
                std::fs::write(sys.join(name).join("queue/rotational"), rotational).unwrap();
            };
            let part = |disk: &str, name: &str| {
                std::fs::create_dir_all(sys.join(disk).join(name)).unwrap();
                std::fs::write(sys.join(disk).join(name).join("partition"), "1\n").unwrap();
            };
            let on = |name: &str, under: &str| {
                let link = sys.join(name).join("slaves").join(under.replace('/', "-"));
                std::os::unix::fs::symlink(sys.join(under), link).unwrap();
            };
            disk("sda", "1\n");
            part("sda", "sda1");
            part("sda", "sda2");
            disk("sdb", "1\n");
            disk("nvme0n1", "0\n");
            part("nvme0n1", "nvme0n1p1");
            disk("md0", "1\n");
            on("md0", "sda/sda2");
            on("md0", "sdb");
            on("md0", "nvme0n1/nvme0n1p1");
            disk("dm-0", "1\n");
            on("dm-0", "md0");

            let of = |name: &str| {
                let mut found = Vec::new();
                collect(&sys.join(name), &mut found, 0);
                found.sort();
                found
            };
            assert_eq!(of("sda/sda1"), ["sda"]);
            assert_eq!(of("sda/sda2"), ["sda"]);
            assert!(of("nvme0n1/nvme0n1p1").is_empty());
            assert_eq!(of("dm-0"), ["sda", "sdb"]);
            assert!(of("gone").is_empty());
        }
    }
}
