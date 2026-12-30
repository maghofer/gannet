//! Which copies run now: one per target disk and one per hard disk at a time,
//! the others wait in the order they were started, or as the user put them. A
//! copy waits until all its disks are free and takes them together; copies
//! behind it do not overtake it on any of them.

use std::collections::HashSet;

use super::*;

/// Copies and checks that wait for their disks, oldest first.
#[derive(Debug, Default)]
pub(super) struct Queue(Vec<Waiting>);

/// The work of the jobs it is given, on a thread of its own.
type Work = Box<dyn FnOnce(Vec<Arc<Job>>) + Send>;

struct Waiting {
    /// The jobs that start together. One that is paused or cancelled
    /// meanwhile leaves.
    jobs: Vec<Arc<Job>>,
    work: Work,
}

impl std::fmt::Debug for Waiting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ids: Vec<u64> = self.jobs.iter().map(|j| j.id).collect();
        write!(f, "Waiting({ids:?})")
    }
}

impl Waiting {
    fn disks(&self) -> Vec<Disk> {
        self.jobs.iter().flat_map(|j| j.disks.clone()).collect()
    }
}

impl Queue {
    /// Take out what can start, with `taken` being the disks in use, and tell
    /// the others their place.
    fn next(&mut self, mut taken: HashSet<String>) -> Vec<Waiting> {
        self.0.retain(|w| !w.jobs.is_empty());
        let waiting: Vec<_> = self.0.iter().map(Waiting::disks).collect();
        let mut free = can_start(&waiting, taken.clone()).into_iter();
        let start: Vec<Waiting> = self
            .0
            .extract_if(.., |_| free.next().unwrap_or(false))
            .collect();
        taken.extend(start.iter().flat_map(Waiting::disks).map(|d| d.key));
        let waiting: Vec<_> = self.0.iter().map(Waiting::disks).collect();
        for (w, place) in self.0.iter().zip(places(&waiting, &taken)) {
            for j in &w.jobs {
                *lock(&j.place) = Some(place.clone());
            }
        }
        start
    }

    /// Put those with one of the jobs `ids` first; `false` if there are none.
    fn put_first(&mut self, ids: &[u64]) -> bool {
        let meant = |w: &mut Waiting| w.jobs.iter().any(|j| ids.contains(&j.id));
        let mut first: Vec<Waiting> = self.0.extract_if(.., meant).collect();
        let any = !first.is_empty();
        first.append(&mut self.0);
        self.0 = first;
        any
    }
}

/// Which of those that wait for these disks can start now.
fn can_start(waiting: &[Vec<Disk>], mut taken: HashSet<String>) -> Vec<bool> {
    waiting
        .iter()
        .map(|disks| {
            let free = !disks.iter().any(|d| taken.contains(&d.key));
            // Also the disks of one that has to wait: it keeps its place.
            taken.extend(disks.iter().map(|d| d.key.clone()));
            free
        })
        .collect()
}

/// What each of those that have to wait waits for, and how many come before
/// it there. `in_use` are the disks of what runs.
fn places(waiting: &[Vec<Disk>], in_use: &HashSet<String>) -> Vec<QueuePlace> {
    let share = |a: &[Disk], b: &[Disk]| a.iter().any(|d| b.iter().any(|e| d.key == e.key));
    (waiting.iter().enumerate())
        .map(|(i, disks)| {
            let ahead: Vec<_> = waiting[..i].iter().filter(|w| share(w, disks)).collect();
            let kept = |d: &&Disk| ahead.iter().flat_map(|w| w.iter()).any(|e| e.key == d.key);
            let named = || disks.iter().filter(|d| !d.name.is_empty());
            // Rather one that is busy than one that is kept for another.
            let disk = (named().find(|d| in_use.contains(&d.key))).or_else(|| named().find(kept));
            QueuePlace {
                disk: disk.map(|d| d.name.clone()).unwrap_or_default(),
                ahead: u32::try_from(ahead.len()).unwrap_or(u32::MAX),
            }
        })
        .collect()
}

impl Inner {
    /// Start `jobs` together with `work`, now or once their disks are free.
    pub(super) fn launch(
        &self,
        jobs: Vec<Arc<Job>>,
        work: impl FnOnce(Vec<Arc<Job>>) + Send + 'static,
    ) {
        let mut queue = lock(&self.queue);
        for j in &jobs {
            j.queued.store(true, Ordering::Relaxed);
        }
        queue.0.push(Waiting {
            jobs: jobs.clone(),
            work: Box::new(work),
        });
        let start = self.next(&mut queue);
        if let Some(first) = jobs.first().filter(|j| j.is_queued()) {
            let disks: HashSet<&str> = (jobs.iter())
                .flat_map(|j| j.disks.iter().map(|d| d.key.as_str()))
                .collect();
            let check = lock(&self.jobs).values().any(|j| {
                j.id != first.id
                    && j.check.is_some()
                    && j.is_running()
                    && j.disks.iter().any(|d| disks.contains(d.key.as_str()))
            });
            let what = match check {
                false => "copy",
                true => "check",
            };
            let disk = lock(&first.place).clone().unwrap_or_default().disk;
            let disk = match disk.as_str() {
                "" => "the same disk",
                name => name,
            };
            for j in &jobs {
                j.note("info", format!("Queued: waits for the {what} on {disk}"));
            }
        }
        drop(queue);
        run_all(start);
    }

    /// Start what waited for a disk that is free now.
    pub(super) fn launch_next(&self) {
        let start = self.next(&mut lock(&self.queue));
        run_all(start);
    }

    /// Let the waiting jobs `ids` start before all others that wait, with
    /// those they start together with; `false` if none of them waits.
    pub(super) fn start_next(&self, ids: &[u64]) -> bool {
        let mut queue = lock(&self.queue);
        if !queue.put_first(ids) {
            return false;
        }
        for w in &queue.0 {
            for j in w.jobs.iter().filter(|j| ids.contains(&j.id)) {
                j.note("info", "Put first in the queue");
            }
        }
        // It may have waited only for another that waits.
        let start = self.next(&mut queue);
        drop(queue);
        run_all(start);
        true
    }

    fn next(&self, queue: &mut Queue) -> Vec<Waiting> {
        let taken = lock(&self.jobs)
            .values()
            .filter(|j| j.is_running() && !j.is_queued())
            .flat_map(|j| j.disks.iter().map(|d| d.key.clone()))
            .collect();
        let start = queue.next(taken);
        for j in start.iter().flat_map(|w| &w.jobs) {
            j.queued.store(false, Ordering::Relaxed);
        }
        start
    }

    /// Take `job` out of the queue; `false` if it does not wait there. It
    /// stays marked as queued until it has an outcome.
    pub(super) fn leave_queue(&self, job: &Job) -> bool {
        let mut queue = lock(&self.queue);
        let before: usize = queue.0.iter().map(|w| w.jobs.len()).sum();
        for w in &mut queue.0 {
            w.jobs.retain(|j| j.id != job.id);
        }
        before > queue.0.iter().map(|w| w.jobs.len()).sum()
    }
}

fn run_all(start: Vec<Waiting>) {
    for w in start {
        std::thread::spawn(move || (w.work)(w.jobs));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One disk for each letter.
    fn disks(letters: &str) -> Vec<Disk> {
        let disk = |c: char| Disk {
            key: c.to_string(),
            name: format!("{}:", c.to_uppercase()),
        };
        letters.chars().map(disk).collect()
    }

    fn taken(letters: &str) -> HashSet<String> {
        letters.chars().map(String::from).collect()
    }

    #[test]
    fn a_copy_takes_all_its_disks_and_keeps_its_place() {
        let starts = |in_use: &str, waiting: &[&str]| {
            let waiting: Vec<_> = waiting.iter().map(|w| disks(w)).collect();
            can_start(&waiting, taken(in_use))
        };
        assert_eq!(starts("", &["d", "e", "d"]), [true, true, false]);
        // To D and E, with D in use: it waits, and nobody overtakes it on E.
        assert_eq!(starts("d", &["de", "e", "f"]), [false, false, true]);
        assert_eq!(starts("", &["de", "e", "f"]), [true, false, true]);
        // Two targets on one disk, and a copy from another PC, which waits
        // for none.
        assert_eq!(starts("", &["dd"]), [true]);
        assert_eq!(starts("d", &["", "d"]), [true, false]);
    }

    #[test]
    fn those_that_wait_know_for_what_and_how_many_come_first() {
        let place = |in_use: &str, waiting: &[&str]| -> Vec<(String, u32)> {
            let waiting: Vec<_> = waiting.iter().map(|w| disks(w)).collect();
            (places(&waiting, &taken(in_use)).into_iter())
                .map(|p| (p.disk, p.ahead))
                .collect()
        };
        let at = |disk: &str, ahead| (disk.to_owned(), ahead);
        assert_eq!(place("d", &["d", "fd"]), [at("D:", 0), at("D:", 1)]);
        // Two that have nothing to do with each other are both next.
        assert_eq!(place("de", &["d", "e"]), [at("D:", 0), at("E:", 0)]);
        // It waits only for one that waits itself.
        assert_eq!(place("d", &["de", "e"]), [at("D:", 0), at("E:", 1)]);
        // The one in use says more than the one kept for the other.
        assert_eq!(place("d", &["ed", "ed"]), [at("D:", 0), at("D:", 1)]);
    }
}
