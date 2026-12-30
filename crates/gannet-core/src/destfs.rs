//! Destination filesystem interface used by the receiver's commit logic.
//!
//! Paths are relative to the destination root and `/`-separated. The real
//! implementation (unbuffered, preallocated I/O) lives behind this trait so the
//! lifecycle can be tested against a simulated filesystem with crash injection.

use std::io;

use crate::hash::Digest;
use crate::manifest::{FileMeta, UnixNanos};

/// Operations the receiver needs on the destination.
pub trait DestFs {
    /// Create `path` empty, truncating it if it exists. Creates parent dirs.
    fn create(&mut self, path: &str) -> io::Result<()>;
    /// Make sure there is a folder at `path`, creating it and its parents.
    /// Anything else at `path` is an error. Durable when it returns, where
    /// [`sync_dir`](Self::sync_dir) can make it so.
    fn create_dir(&mut self, path: &str) -> io::Result<()>;
    /// Write `data` at `offset` into an existing file.
    fn write_at(&mut self, path: &str, offset: u64, data: &[u8]) -> io::Result<()>;
    /// Flush file data and size to stable storage.
    fn sync_file(&mut self, path: &str) -> io::Result<()>;
    /// Make renames/creates/removes in `dir` durable (no-op where not needed).
    fn sync_dir(&mut self, dir: &str) -> io::Result<()>;
    /// Atomically rename `from` to `to`, replacing `to` if it exists.
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()>;
    /// Remove a file. Removing a missing file is not an error.
    fn remove(&mut self, path: &str) -> io::Result<()>;
    /// Whether `path` exists.
    fn exists(&mut self, path: &str) -> io::Result<bool>;
    /// Size and modification time of the file at `path`, `None` if there is
    /// none. Anything else at `path` (a folder) is an error.
    fn stat(&mut self, path: &str) -> io::Result<Option<(u64, UnixNanos)>>;
    /// Read the file back and return its length and hash.
    fn hash_file(&mut self, path: &str) -> io::Result<(u64, Digest)>;
    /// The same, but give up with an error as soon as `go_on` says no: a
    /// large file takes long. The default reads all of it.
    fn hash_file_while(
        &mut self,
        path: &str,
        go_on: &dyn Fn() -> bool,
    ) -> io::Result<(u64, Digest)> {
        let _ = go_on;
        self.hash_file(path)
    }
    /// Apply the modification time and whatever `meta` carries (creation
    /// time, attributes) to a committed file. Must work again on a file it
    /// already ran on (made read-only, say), because crash recovery repeats
    /// it.
    fn set_meta(&mut self, path: &str, mtime: UnixNanos, meta: &FileMeta) -> io::Result<()>;
    /// [`rename`](Self::rename) each `(from, to)`, in any order or side by
    /// side; stops at an error (some may be done).
    fn rename_all(&mut self, pairs: &[(String, String)]) -> io::Result<()> {
        pairs
            .iter()
            .try_for_each(|(from, to)| self.rename(from, to))
    }
    /// [`set_meta`](Self::set_meta) for each `(path, mtime, meta)`, in any
    /// order or side by side.
    fn set_meta_all(&mut self, items: &[(String, UnixNanos, FileMeta)]) -> io::Result<()> {
        items
            .iter()
            .try_for_each(|(path, mtime, meta)| self.set_meta(path, *mtime, meta))
    }
    /// The files whose creation time or attributes the destination did not
    /// take since this was last asked, if any.
    fn take_unkept(&mut self) -> Option<Unkept> {
        None
    }
}

/// Files that are in place without the creation time or the attributes they
/// should have: not every file system or share takes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unkept {
    /// How many.
    pub files: u64,
    /// One of them.
    pub path: String,
    /// Why it was not possible there.
    pub why: String,
}

/// Whether `e` says that the disk (or the user's share of it) is full.
pub fn is_full(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
    )
}

/// Whether `e` says that the disk or share itself went away, not that one
/// file is in trouble.
pub fn is_gone(e: &io::Error) -> bool {
    use io::ErrorKind as K;
    let kind = matches!(
        e.kind(),
        K::ConnectionReset
            | K::ConnectionAborted
            | K::NotConnected
            | K::HostUnreachable
            | K::NetworkUnreachable
            | K::NetworkDown
            | K::TimedOut
            | K::StaleNetworkFileHandle
            | K::ReadOnlyFilesystem
    );
    let Some(code) = e.raw_os_error() else {
        return kind;
    };
    kind || if cfg!(windows) {
        // Write protected; no such unit, not ready; the network path, name
        // or session is gone (51 to 67); the semaphore timed out, which is
        // how a server that stopped answering shows; no such device, not
        // connected; the network cannot be reached; removed.
        matches!(
            code,
            19 | 20
                | 21
                | 51
                | 53
                | 55
                | 59
                | 64
                | 67
                | 121
                | 433
                | 1167
                | 1231
                | 1232
                | 1236
                | 1617
        )
    } else {
        // EIO, ENXIO, ENODEV; EHOSTDOWN is 112 on Linux and 64 on macOS.
        matches!(code, 5 | 6 | 19) || code == if cfg!(target_os = "macos") { 64 } else { 112 }
    }
}

/// Run `f` on every item, spread over a few threads: renames and
/// metadata changes of small files spend their time waiting (an
/// on-access scanner, the file system's locks), not working.
fn side_by_side<T: Sync>(items: &[T], f: impl Fn(&T) -> io::Result<()> + Sync) -> io::Result<()> {
    const THREADS: usize = 8;
    if items.len() < 16 {
        return items.iter().try_for_each(&f);
    }
    let chunk = items.len().div_ceil(THREADS);
    std::thread::scope(|s| {
        let handles: Vec<_> = items
            .chunks(chunk)
            .map(|part| {
                let f = &f;
                s.spawn(move || part.iter().try_for_each(f))
            })
            .collect();
        handles.into_iter().try_for_each(|h| {
            h.join()
                .unwrap_or_else(|_| Err(io::Error::other("a thread panicked")))
        })
    })
}

fn to_system_time(t: UnixNanos) -> std::time::SystemTime {
    use std::time::{Duration, UNIX_EPOCH};
    if t >= 0 {
        UNIX_EPOCH + Duration::from_nanos(t as u64)
    } else {
        UNIX_EPOCH - Duration::from_nanos(t.unsigned_abs())
    }
}

#[cfg(windows)]
fn open_for_times(p: &std::path::Path) -> io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    // winnt.h
    const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
    std::fs::OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .open(p)
}

#[cfg(not(windows))]
fn open_for_times(p: &std::path::Path) -> io::Result<std::fs::File> {
    // futimens needs ownership, not write access.
    std::fs::File::open(p)
}

/// Set attributes last: a read-only file refuses later changes.
/// Windows attributes go to Windows as they are; Unix permission bits go
/// to Unix. Across platforms only "read-only" carries over: no write bit
/// for anyone on Unix is the read-only attribute on Windows and the other
/// way round.
fn apply_attributes(p: &std::path::Path, meta: &FileMeta) -> io::Result<()> {
    #[cfg(windows)]
    {
        if let Some(a) = meta.attrs {
            return gannet_sys::meta::set_windows_attributes(p, a);
        }
        if let Some(m) = meta.mode {
            return set_readonly(p, m & 0o222 == 0);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Some(m) = meta.mode {
            // No set-user/group-ID: a copied file must not gain privileges.
            let perms = std::fs::Permissions::from_mode(m & 0o1777);
            return std::fs::set_permissions(p, perms);
        }
        if let Some(a) = meta.attrs {
            return set_readonly(p, a & gannet_sys::meta::ATTR_READONLY != 0);
        }
    }
    let _ = (p, meta);
    Ok(())
}

/// Run `f`, which replaces or removes the file at `p`. Windows refuses that
/// for a read-only file (local disks get around it, shares do not), as an
/// earlier copy that kept attributes may have left it.
fn even_if_readonly(p: &std::path::Path, f: impl Fn() -> io::Result<()>) -> io::Result<()> {
    let refused = match f() {
        Err(e) if cfg!(windows) && e.kind() == io::ErrorKind::PermissionDenied => e,
        r => return r,
    };
    if !std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().readonly()) {
        return Err(refused);
    }
    set_readonly(p, false)?;
    f().inspect_err(|_| {
        let _ = set_readonly(p, true);
    })
}

#[allow(dead_code)]
fn set_readonly(p: &std::path::Path, readonly: bool) -> io::Result<()> {
    let mut perms = std::fs::metadata(p)?.permissions();
    if perms.readonly() != readonly {
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(readonly);
        std::fs::set_permissions(p, perms)?;
    }
    Ok(())
}

/// Reference [`DestFs`] on top of `std::fs` (buffered I/O). Correct but not
/// fast; the unbuffered implementation comes from `gannet-sys`.
#[derive(Debug, Clone)]
pub struct StdFs {
    root: std::path::PathBuf,
    unkept: std::sync::Arc<std::sync::Mutex<Option<Unkept>>>,
}

impl StdFs {
    /// Destination rooted at `root`.
    pub fn new(root: impl Into<std::path::PathBuf>) -> Self {
        Self {
            root: root.into(),
            unkept: Default::default(),
        }
    }

    fn path(&self, rel: &str) -> std::path::PathBuf {
        let mut p = self.root.clone();
        p.extend(rel.split('/').filter(|c| !c.is_empty()));
        p
    }

    fn open_rw(&self, rel: &str) -> io::Result<std::fs::File> {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(self.path(rel))
    }
}

impl DestFs for StdFs {
    fn create(&mut self, path: &str) -> io::Result<()> {
        let p = self.path(path);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::File::create(p).map(drop)
    }

    fn create_dir(&mut self, path: &str) -> io::Result<()> {
        let p = self.path(path);
        if p.is_dir() {
            return Ok(());
        }
        std::fs::create_dir_all(p)?;
        // Each folder on the way may be new.
        let mut at = path;
        loop {
            at = at.rsplit_once('/').map_or("", |(dir, _)| dir);
            self.sync_dir(at)?;
            if at.is_empty() {
                return Ok(());
            }
        }
    }

    fn write_at(&mut self, path: &str, offset: u64, data: &[u8]) -> io::Result<()> {
        use std::io::{Seek, SeekFrom, Write};
        let mut f = self.open_rw(path)?;
        f.seek(SeekFrom::Start(offset))?;
        f.write_all(data)
    }

    fn sync_file(&mut self, path: &str) -> io::Result<()> {
        self.open_rw(path)?.sync_all()
    }

    fn sync_dir(&mut self, dir: &str) -> io::Result<()> {
        #[cfg(unix)]
        {
            std::fs::File::open(self.path(dir))?.sync_all()
        }
        #[cfg(not(unix))]
        {
            // NTFS journals renames itself; flushing a directory handle needs
            // FILE_FLAG_BACKUP_SEMANTICS, which the gannet-sys backend handles.
            let _ = dir;
            Ok(())
        }
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.rename_at(from, to)
    }

    fn remove(&mut self, path: &str) -> io::Result<()> {
        let p = self.path(path);
        match even_if_readonly(&p, || std::fs::remove_file(&p)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }

    fn exists(&mut self, path: &str) -> io::Result<bool> {
        self.path(path).try_exists()
    }

    fn stat(&mut self, path: &str) -> io::Result<Option<(u64, UnixNanos)>> {
        match std::fs::metadata(self.path(path)) {
            Ok(m) if m.is_file() => Ok(Some((
                m.len(),
                m.modified().map_or(0, crate::scan::to_unix_nanos),
            ))),
            Ok(_) => Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{path} exists at the destination and is not a file"),
            )),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn hash_file(&mut self, path: &str) -> io::Result<(u64, Digest)> {
        self.hash_file_while(path, &|| true)
    }

    fn hash_file_while(
        &mut self,
        path: &str,
        go_on: &dyn Fn() -> bool,
    ) -> io::Result<(u64, Digest)> {
        use std::io::Read;
        let mut f = std::fs::File::open(self.path(path))?;
        let mut h = crate::hash::Hasher::default();
        let mut buf = vec![0u8; 1 << 20];
        let mut len = 0u64;
        loop {
            if !go_on() {
                return Err(io::Error::other("stopped"));
            }
            let n = f.read(&mut buf)?;
            if n == 0 {
                return Ok((len, h.finish()));
            }
            h.update(&buf[..n]);
            len += n as u64;
        }
    }

    fn set_meta(&mut self, path: &str, mtime: UnixNanos, meta: &FileMeta) -> io::Result<()> {
        self.meta_at(path, mtime, meta)
    }

    fn rename_all(&mut self, pairs: &[(String, String)]) -> io::Result<()> {
        let me = &*self;
        side_by_side(pairs, |(from, to)| me.rename_at(from, to))
    }

    fn set_meta_all(&mut self, items: &[(String, UnixNanos, FileMeta)]) -> io::Result<()> {
        let me = &*self;
        side_by_side(items, |(path, mtime, meta)| me.meta_at(path, *mtime, meta))
    }

    fn take_unkept(&mut self) -> Option<Unkept> {
        self.unkept().take()
    }
}

impl StdFs {
    fn unkept(&self) -> std::sync::MutexGuard<'_, Option<Unkept>> {
        self.unkept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The file is whole and in place, so a destination that does not take
    /// its creation time or attributes is no reason to end the copy: note
    /// it, and go on. One that is gone or full is.
    fn or_unkept(&self, path: &str, set: io::Result<()>) -> io::Result<()> {
        let Err(e) = set else { return Ok(()) };
        if is_gone(&e) || is_full(&e) || e.kind() == io::ErrorKind::NotFound {
            return Err(e);
        }
        let mut unkept = self.unkept();
        match &mut *unkept {
            Some(u) => u.files += 1,
            None => {
                *unkept = Some(Unkept {
                    files: 1,
                    path: path.to_owned(),
                    why: e.to_string(),
                });
            }
        }
        Ok(())
    }

    fn rename_at(&self, from: &str, to: &str) -> io::Result<()> {
        let (from, to) = (self.path(from), self.path(to));
        even_if_readonly(&to, || std::fs::rename(&from, &to))
    }

    fn meta_at(&self, path: &str, mtime: UnixNanos, meta: &FileMeta) -> io::Result<()> {
        let p = self.path(path);
        // Opened only to change times, so it works on a file an earlier
        // attempt already made read-only.
        let file = open_for_times(&p)?;
        file.set_times(std::fs::FileTimes::new().set_modified(to_system_time(mtime)))?;
        // Only Windows can set a creation time; elsewhere it is dropped.
        #[cfg(windows)]
        let created = meta.created.map_or(Ok(()), |c| {
            use std::os::windows::fs::FileTimesExt;
            file.set_times(std::fs::FileTimes::new().set_created(to_system_time(c)))
        });
        #[cfg(not(windows))]
        let created = Ok(());
        // Closed first: attributes are set by name.
        drop(file);
        self.or_unkept(path, created.and(apply_attributes(&p, meta)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_that_takes_no_attributes_does_not_end_the_copy() {
        use io::ErrorKind as K;
        let mut fs = StdFs::new("unused");
        fs.or_unkept("fine.mov", Ok(())).unwrap();
        assert_eq!(fs.take_unkept(), None);
        for (path, kind) in [("a.mov", K::PermissionDenied), ("b.mov", K::Unsupported)] {
            fs.or_unkept(path, Err(kind.into())).unwrap();
        }
        let told = fs.take_unkept().unwrap();
        assert_eq!((told.files, told.path.as_str()), (2, "a.mov"));
        assert_eq!(fs.take_unkept(), None, "told once");
        // These say more than that: the disk or the file is gone, or full.
        for kind in [K::NotFound, K::NetworkDown, K::StorageFull] {
            assert!(fs.or_unkept("c.mov", Err(kind.into())).is_err());
        }
        assert_eq!(fs.take_unkept(), None);
    }

    /// What an earlier copy that kept attributes left there.
    #[test]
    fn read_only_files_are_replaced_and_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let mut fs = StdFs::new(tmp.path());
        let readonly = FileMeta {
            attrs: Some(gannet_sys::meta::ATTR_READONLY),
            ..Default::default()
        };
        std::fs::write(tmp.path().join("a"), "old").unwrap();
        fs.set_meta("a", 0, &readonly).unwrap();
        std::fs::write(tmp.path().join("a.partial"), "new").unwrap();
        fs.rename("a.partial", "a").unwrap();
        assert_eq!(std::fs::read(tmp.path().join("a")).unwrap(), b"new");
        fs.set_meta("a", 0, &readonly).unwrap();
        fs.remove("a").unwrap();
        assert!(!fs.exists("a").unwrap());
        assert_eq!(fs.take_unkept(), None);
    }
}
