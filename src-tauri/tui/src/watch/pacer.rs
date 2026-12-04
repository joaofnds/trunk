//! Batches file system changes into refreshes, as Trunk's watcher batches them.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

/// How long the first change after a quiet spell waits for the writes that come with
/// it, such as an editor's rename over the file it saved.
pub const GATHER_WINDOW: Duration = Duration::from_millis(25);

/// The least time between two refreshes, which bounds the refreshes a burst of writes
/// such as a checkout or a build can cause.
pub const PACING_INTERVAL: Duration = Duration::from_millis(300);

/// How long a due batch waits for git to release the index lock, so a checkout or a
/// rebase run in a shell shows its result rather than a state halfway through it. A
/// lock a crashed git left behind still lets the batch through after this.
pub const LOCK_PATIENCE: Duration = Duration::from_secs(1);

/// What changed: the paths the file system named, or `Unknown` when it lost track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changes {
    Paths(BTreeSet<PathBuf>),
    Unknown,
}

impl Changes {
    fn absorb(&mut self, more: Self) {
        match (self, more) {
            (Self::Unknown, _) => {}
            (held, Self::Unknown) => *held = Self::Unknown,
            (Self::Paths(held), Self::Paths(more)) => held.extend(more),
        }
    }
}

/// Releases changes in batches. Times are how long the watch has run. The first change
/// after a quiet spell goes out when its gather window closes, and a change that follows
/// a refresh waits until the pacing interval since that refresh has passed. A change
/// never moves a deadline already set.
#[derive(Default)]
pub struct Pacer {
    held: Option<Held>,
    refreshed_at: Option<Duration>,
}

struct Held {
    due: Duration,
    changes: Changes,
    /// When the batch, due, first found git holding the index lock.
    locked_since: Option<Duration>,
}

impl Pacer {
    pub fn record(&mut self, now: Duration, changes: Changes) {
        if let Some(held) = &mut self.held {
            held.changes.absorb(changes);
            return;
        }

        let gathered = now + GATHER_WINDOW;
        let due = self.refreshed_at.map_or(gathered, |refreshed| {
            gathered.max(refreshed + PACING_INTERVAL)
        });

        self.held = Some(Held {
            due,
            changes,
            locked_since: None,
        });
    }

    /// When the held batch next needs looking at, or `None` when nothing is held.
    #[must_use]
    pub fn deadline(&self) -> Option<Duration> {
        self.held.as_ref().map(|held| {
            held.locked_since
                .map_or(held.due, |since| since + LOCK_PATIENCE)
        })
    }

    /// The held batch, once it is due and git is not midway through writing the index,
    /// or has held its lock for longer than [`LOCK_PATIENCE`].
    pub fn release(
        &mut self,
        now: Duration,
        git_is_writing: impl FnOnce() -> bool,
    ) -> Option<Changes> {
        let held = self.held.as_mut()?;
        if now < held.due {
            return None;
        }

        if git_is_writing() {
            let since = *held.locked_since.get_or_insert(now);
            if now < since + LOCK_PATIENCE {
                return None;
            }
        }

        self.held.take().map(|held| held.changes)
    }

    /// Starts the pacing interval: a released batch refreshed the app at `at`.
    pub const fn refreshed(&mut self, at: Duration) {
        self.refreshed_at = Some(at);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;
    use std::time::Duration;

    use super::{Changes, GATHER_WINDOW, LOCK_PATIENCE, PACING_INTERVAL, Pacer};

    const fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn paths(names: &[&str]) -> Changes {
        Changes::Paths(names.iter().map(PathBuf::from).collect::<BTreeSet<_>>())
    }

    const UNLOCKED: fn() -> bool = || false;
    const LOCKED: fn() -> bool = || true;

    #[test]
    fn a_first_change_is_held_until_its_gather_window_closes() {
        let mut pacer = Pacer::default();
        pacer.record(ms(100), paths(&["a.rs"]));

        let early = pacer.release(ms(99) + GATHER_WINDOW, UNLOCKED);
        let due = pacer.release(ms(100) + GATHER_WINDOW, UNLOCKED);

        assert_eq!((early, due), (None, Some(paths(&["a.rs"]))));
    }

    #[test]
    fn the_deadline_is_the_end_of_the_gather_window() {
        let mut pacer = Pacer::default();

        pacer.record(ms(100), paths(&["a.rs"]));

        assert_eq!(pacer.deadline(), Some(ms(100) + GATHER_WINDOW));
    }

    #[test]
    fn nothing_held_has_no_deadline() {
        assert_eq!(Pacer::default().deadline(), None);
    }

    #[test]
    fn changes_while_held_join_the_batch_without_moving_its_deadline() {
        let mut pacer = Pacer::default();
        pacer.record(ms(100), paths(&["a.rs"]));

        pacer.record(ms(120), paths(&["b.rs"]));

        assert_eq!(
            (pacer.deadline(), pacer.release(ms(125), UNLOCKED)),
            (Some(ms(125)), Some(paths(&["a.rs", "b.rs"])))
        );
    }

    #[test]
    fn a_released_batch_leaves_nothing_held() {
        let mut pacer = Pacer::default();
        pacer.record(ms(100), paths(&["a.rs"]));
        pacer.release(ms(200), UNLOCKED);

        assert_eq!(pacer.release(ms(300), UNLOCKED), None);
    }

    #[test]
    fn a_change_soon_after_a_refresh_waits_out_the_pacing_interval() {
        let mut pacer = Pacer::default();
        pacer.refreshed(ms(100));

        pacer.record(ms(150), paths(&["a.rs"]));

        assert_eq!(pacer.deadline(), Some(ms(100) + PACING_INTERVAL));
    }

    #[test]
    fn a_change_long_after_a_refresh_waits_only_its_gather_window() {
        let mut pacer = Pacer::default();
        pacer.refreshed(ms(100));

        pacer.record(ms(1_000), paths(&["a.rs"]));

        assert_eq!(pacer.deadline(), Some(ms(1_000) + GATHER_WINDOW));
    }

    #[test]
    fn an_unknown_change_makes_the_whole_batch_unknown() {
        let mut pacer = Pacer::default();
        pacer.record(ms(100), paths(&["a.rs"]));

        pacer.record(ms(110), Changes::Unknown);
        pacer.record(ms(120), paths(&["b.rs"]));

        assert_eq!(pacer.release(ms(200), UNLOCKED), Some(Changes::Unknown));
    }

    mod while_git_holds_the_index_lock {
        use super::{Changes, LOCK_PATIENCE, LOCKED, Pacer, UNLOCKED, ms, paths};

        fn due_at_125() -> Pacer {
            let mut pacer = Pacer::default();
            pacer.record(ms(100), paths(&["a.rs"]));
            pacer
        }

        #[test]
        fn a_due_batch_is_held() {
            let mut pacer = due_at_125();

            assert_eq!(pacer.release(ms(125), LOCKED), None);
        }

        #[test]
        fn the_deadline_moves_to_the_end_of_the_patience() {
            let mut pacer = due_at_125();

            pacer.release(ms(130), LOCKED);

            assert_eq!(pacer.deadline(), Some(ms(130) + LOCK_PATIENCE));
        }

        #[test]
        fn the_batch_goes_out_once_the_lock_is_gone() {
            let mut pacer = due_at_125();
            pacer.release(ms(130), LOCKED);

            assert_eq!(pacer.release(ms(400), UNLOCKED), Some(paths(&["a.rs"])));
        }

        #[test]
        fn the_patience_runs_from_when_the_lock_was_first_seen() {
            let mut pacer = due_at_125();
            pacer.release(ms(130), LOCKED);
            pacer.release(ms(600), LOCKED);

            let held = pacer.release(ms(129) + LOCK_PATIENCE, LOCKED);
            let released = pacer.release(ms(130) + LOCK_PATIENCE, LOCKED);

            assert_eq!((held, released), (None, Some(paths(&["a.rs"]))));
        }

        #[test]
        fn the_lock_is_not_looked_at_before_the_batch_is_due() {
            let mut pacer = due_at_125();

            let released = pacer.release(ms(110), || panic!("looked at the lock"));

            assert_eq!(released, None::<Changes>);
        }
    }
}
