//! Tells what limits the speed of a running job: the source, the network or
//! the target.
//!
//! Between the source and the target, every step hands its data on through a
//! short queue. The slowest step therefore never waits for long, and all the
//! others wait for it: a stream whose target is slow finds its queue full,
//! and one whose source is slow has nothing to send. So it is enough to see
//! what the streams wait for most of the time. The receiver sees when it
//! waits for a target, and the sender says how long it waits for the source.
//! When a stream waits for neither, its data is on its way: that is the
//! network.

use std::time::{Duration, Instant};

/// What the other parts of a copy wait for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Limit {
    /// Reading the source.
    Source = 1,
    /// The way from one PC to the other.
    Network = 2,
    /// Writing to a target.
    Target = 3,
}

impl Limit {
    pub(super) fn from_u8(n: u8) -> Option<Self> {
        [Self::Source, Self::Network, Self::Target]
            .into_iter()
            .find(|l| *l as u8 == n)
    }
}

/// How often the judge decides.
const EVERY: Duration = Duration::from_secs(1);

/// What counts of the time before, each time: about the last 4 seconds
/// decide.
const KEEPS: f64 = 0.75;

/// Streams must have been at it for this long, all together, in seconds.
const ENOUGH: f64 = 1.5;

/// Decisions with streams at work before the network is named. What the
/// sender waited for is heard a second or more later, and until then it
/// looks like the network.
const HEARD: u32 = 3;

/// The share of their time that streams wait for something before it is
/// named, and before it is no longer named: it should not flicker.
const NAMED_FROM: f64 = 0.55;
const NAMED_TO: f64 = 0.4;

/// How much more of the time something else must take to be named instead.
const CLEARLY: f64 = 0.15;

/// Decides from what the streams wait for.
#[derive(Debug)]
pub(super) struct Judge {
    /// The sender says how long it waits for the source. Without that, the
    /// source and the network can't be told apart.
    knows_source: bool,
    /// There is a network between the two sides.
    network: bool,
    looked: Option<Instant>,
    decided: Option<Instant>,
    /// Seconds that streams were fetching, and that they waited for a target
    /// or the source.
    fetching: f64,
    target: f64,
    source: f64,
    /// Decisions so far with streams at work, up to [`HEARD`].
    heard: u32,
    now: Option<Limit>,
}

impl Judge {
    pub fn new(knows_source: bool, network: bool) -> Self {
        Self {
            knows_source,
            network,
            looked: None,
            decided: None,
            fetching: 0.,
            target: 0.,
            source: 0.,
            heard: 0,
            now: None,
        }
    }

    /// `fetching` streams are at work `at` this moment, `for_target` of them
    /// waiting for a target; `writing`: some target is being written to.
    /// `source` gives how long the sender waited for the source since it was
    /// last asked. Returns the answer when it is time for a new one.
    pub fn look(
        &mut self,
        at: Instant,
        fetching: u32,
        for_target: u32,
        writing: bool,
        source: impl FnOnce() -> Duration,
    ) -> Option<Option<Limit>> {
        let past = self
            .looked
            .replace(at)
            .map_or(0., |before| (at - before).as_secs_f64());
        if fetching == 0 && writing {
            // Everything arrived, and the rest is up to the target.
            self.fetching += past;
            self.target += past;
        } else {
            self.fetching += past * f64::from(fetching);
            self.target += past * f64::from(for_target.min(fetching));
        }
        if at - *self.decided.get_or_insert(at) < EVERY {
            return None;
        }
        self.decided = Some(at);
        self.source += source().as_secs_f64();
        if fetching > 0 {
            self.heard = (self.heard + 1).min(HEARD);
        }
        self.now = self.decide();
        for sum in [&mut self.fetching, &mut self.target, &mut self.source] {
            *sum *= KEEPS;
        }
        Some(self.now)
    }

    fn decide(&self) -> Option<Limit> {
        if self.fetching < ENOUGH {
            return None;
        }
        let target = (self.target / self.fetching).min(1.);
        // Said a little later than it happened, so it can be too much.
        let source = (self.source / self.fetching).min(1.);
        let network = match self.network && self.heard >= HEARD {
            true => (1. - target - source).max(0.),
            false => 0.,
        };
        let shares = [
            (Limit::Target, target),
            (Limit::Source, if self.knows_source { source } else { 0. }),
            (Limit::Network, network),
        ];
        let (most, share) = shares.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
        let named = shares.into_iter().find(|(l, _)| Some(*l) == self.now);
        if let Some((limit, before)) = named
            && before >= NAMED_TO
            && share - before < CLEARLY
        {
            return Some(limit);
        }
        (share >= NAMED_FROM).then_some(most)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A job whose streams wait for the target and the source for these
    /// shares of the time.
    struct Job {
        judge: Judge,
        at: Instant,
        streams: u32,
    }

    impl Job {
        fn new(judge: Judge) -> Self {
            Self {
                judge,
                at: Instant::now(),
                streams: 4,
            }
        }

        fn run(&mut self, secs: u32, target: f64, source: f64) -> Option<Limit> {
            let mut last = self.judge.now;
            for tick in 0..secs * 20 {
                self.at += Duration::from_millis(50);
                let waiting = f64::from(tick % 20) < target * 20.;
                let waiting = if waiting { self.streams } else { 0 };
                let said = Duration::from_secs_f64(source * f64::from(self.streams));
                if let Some(now) = (self.judge).look(self.at, self.streams, waiting, true, || said)
                {
                    last = now;
                }
            }
            last
        }
    }

    #[test]
    fn names_what_the_streams_wait_for() {
        let job = || Job::new(Judge::new(true, true));
        assert_eq!(job().run(5, 0.9, 0.05), Some(Limit::Target));
        assert_eq!(job().run(5, 0.05, 0.9), Some(Limit::Source));
        assert_eq!(job().run(5, 0.05, 0.05), Some(Limit::Network));
    }

    #[test]
    fn names_nothing_when_nothing_stands_out() {
        let mut job = Job::new(Judge::new(true, true));
        assert_eq!(job.run(10, 0.35, 0.3), None);
    }

    #[test]
    fn on_one_pc_it_is_never_the_network() {
        let mut job = Job::new(Judge::new(true, false));
        assert_eq!(job.run(5, 0.1, 0.1), None);
        assert_eq!(job.run(10, 0.1, 0.8), Some(Limit::Source));
    }

    #[test]
    fn an_old_sender_leaves_only_the_target_to_be_named() {
        let mut job = Job::new(Judge::new(false, false));
        assert_eq!(job.run(5, 0.05, 0.), None);
        assert_eq!(job.run(10, 0.9, 0.), Some(Limit::Target));
    }

    #[test]
    fn follows_a_change_within_seconds_but_does_not_flicker() {
        let mut job = Job::new(Judge::new(true, true));
        assert_eq!(job.run(10, 0., 0.7), Some(Limit::Source));
        // About even: it stays with what it said.
        assert_eq!(job.run(10, 0., 0.48), Some(Limit::Source));
        assert_eq!(job.run(6, 0.95, 0.), Some(Limit::Target));
    }

    #[test]
    fn a_job_that_only_just_began_has_no_answer() {
        let mut job = Job::new(Judge::new(true, true));
        job.streams = 1;
        assert_eq!(job.run(1, 1., 0.), None);
    }

    #[test]
    fn the_network_is_not_blamed_before_the_sender_was_heard() {
        let mut job = Job::new(Judge::new(true, true));
        assert_eq!(job.run(2, 0., 0.), None);
        assert_eq!(job.run(5, 0., 0.9), Some(Limit::Source));
    }

    #[test]
    fn what_is_left_to_write_is_up_to_the_target() {
        let mut job = Job::new(Judge::new(true, true));
        assert_eq!(job.run(10, 0., 0.), Some(Limit::Network));
        job.streams = 0;
        assert_eq!(job.run(10, 0., 0.), Some(Limit::Target));
    }
}
