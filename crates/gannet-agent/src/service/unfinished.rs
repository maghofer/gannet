//! The unfinished files of a copy that was cancelled. A copy that is paused,
//! failed, also one that is tried again, or was interrupted keeps its `.partial` files, to go on where it
//! stopped; one that was cancelled is not wanted any more, and they would only
//! take up room.

use gannet_core::receiver::discard_unfinished;

use super::*;

/// Delete the unfinished files of the copy `key`, below `folder`. Returns
/// the bytes of them that counted as done, and what to say about it, if there
/// is anything.
fn discard_in(inner: &Inner, key: &str, folder: &Path) -> (u64, Option<(&'static str, String)>) {
    let journal = StateFiles::of(inner, key).journal;
    // Never copied anything.
    if !journal.exists() {
        return (0, None);
    }
    // Another copy may write files of the same names there.
    let others: Vec<PathBuf> = lock(&inner.jobs)
        .values()
        .filter(|j| j.key != key && j.check.is_none() && j.is_running())
        .flat_map(|j| {
            let files = j.progress.current_files();
            files.into_iter().map(|f| j.folder.join(f))
        })
        .collect();
    let in_use = |path: &str| others.contains(&folder.join(path));
    let done = SqliteJournal::open(journal)
        .and_then(|mut j| discard_unfinished(&mut j, &mut StdFs::new(folder), &in_use));
    match done {
        // A disk that was unplugged, say.
        Ok((0, bytes)) if bytes > 0 && !folder.exists() => {
            let text = format!(
                "Unfinished files (.partial) may be left: {} is not there now",
                folder.display()
            );
            (bytes, Some(("warn", text)))
        }
        Ok((0, bytes)) => (bytes, None),
        Ok((files, bytes)) => {
            let s = if files == 1 { "" } else { "s" };
            let text = format!("Deleted {} unfinished file{s}", thousands(files));
            (bytes, Some(("info", text)))
        }
        Err(e) => {
            let text = format!(
                "The unfinished files (.partial) in {} could not all be deleted: {e}",
                folder.display()
            );
            (0, Some(("warn", text)))
        }
    }
}

/// Delete what the cancelled `job` left unfinished. No other run of the same
/// copy may be under way.
pub(super) fn discard(inner: &Inner, job: &Job) {
    let (bytes, said) = discard_in(inner, &job.key, &job.folder);
    let done = &job.progress.bytes_done;
    let left = done.load(Ordering::Relaxed).saturating_sub(bytes);
    done.store(left, Ordering::Relaxed);
    if let Some((level, text)) = said {
        job.note(level, text);
    }
}

impl AgentService {
    /// Cancel `id` if it is a paused copy, of this run of the agent or an
    /// earlier one, or one that broke off and waits to be tried again. Its
    /// unfinished files go in the background: a share may take a while to
    /// answer. `false` if it is something else.
    pub(super) fn cancel_waiting(&self, id: u64) -> bool {
        let job = self.job(id).ok();
        let key = match &job {
            Some(job) => {
                let paused = matches!(&*lock(&job.outcome), Some(Outcome::Paused));
                (paused || self.tries_again(job)).then(|| job.key.clone())
            }
            None => {
                let history = lock(&self.inner.history);
                let past = history.get(&id);
                past.filter(|p| p.status.state == JobState::Paused as i32)
                    .map(|p| p.key.clone())
            }
        };
        let Some(key) = key else {
            return false;
        };
        {
            // In this order, as where copies start.
            let jobs = lock(&self.inner.jobs);
            let runs = jobs.values().any(|j| j.key == key && j.is_running());
            // Resumed or cancelled a moment ago.
            if runs || !lock(&self.inner.discarding).insert(key.clone()) {
                return true;
            }
        }
        self.stop_trying(id);
        let inner = Arc::clone(&self.inner);
        std::thread::spawn(move || {
            match job {
                Some(job) => cancel_ended(&inner, &job),
                None => cancel_past(&inner, id),
            }
            lock(&inner.discarding).remove(&key);
        });
        true
    }
}

fn cancel_ended(inner: &Inner, job: &Job) {
    job.note("info", "Cancel asked");
    discard(inner, job);
    let elapsed = job.ended_ms.load(Ordering::Relaxed);
    let report = job.report(&Outcome::Cancelled, elapsed);
    if let Err(e) = report::write(&StateFiles::of(inner, &job.key).report, &report) {
        eprintln!("cannot write the report of job {}: {e}", job.id);
    }
    *lock(&job.outcome) = Some(Outcome::Cancelled);
}

fn cancel_past(inner: &Inner, id: u64) {
    let past = lock(&inner.history).get(&id).cloned();
    let Some(mut past) = past else { return };
    let report = StateFiles::of(inner, &past.key).report;
    let (bytes, said) = discard_in(inner, &past.key, Path::new(&past.status.dest));
    if let Err(e) = past.cancel(&report, bytes, said) {
        eprintln!("cannot write the report of job {id}: {e}");
    }
    if let Some(listed) = lock(&inner.history).get_mut(&id) {
        *listed = past;
    }
}
