//! When a batch of the changes a watch reports goes out, and what holds it back.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use git2::Repository;
use notify::event::{AccessKind, AccessMode};
use notify::{Event, EventKind};
use trunk_git::write_gate::{self, GateKey};

/// How long the first change after a quiet spell waits for the writes that come
/// with it, such as an editor's rename over the file it saved.
pub const GATHER_WINDOW: Duration = Duration::from_millis(25);

/// The least time between two deliveries, which bounds the refreshes a burst of
/// writes such as a checkout or a build can cause.
pub const PACING_INTERVAL: Duration = Duration::from_millis(300);

/// How long a due batch waits for Git to release the index lock.
///
/// An operation run outside the app, such as a checkout, then shows its result
/// rather than a state halfway through it. A lock left behind by a crashed Git
/// still lets changes through after this.
pub const LOCK_PATIENCE: Duration = Duration::from_secs(1);

/// How often a batch held for one of the app's own writes checks whether the write
/// has ended. Nothing else wakes the pacer then, since the run's last writes may
/// already have been reported.
pub const APP_WRITE_RECHECK: Duration = Duration::from_millis(20);

/// Who is midway through writing the repository when a batch falls due.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Writer {
    Nobody,
    /// A git process holds the index lock. It may be one run outside the app, or one
    /// left behind by a crash.
    Git,
    /// A writer in this app holds the repository, such as a pull running git. Its
    /// writes are shown once it ends rather than halfway through. No patience
    /// bounds this wait, so while a git run that never ends holds the repository,
    /// such as one whose commit hook hangs, no change is shown.
    App,
}

/// What changed on disk.
#[derive(Debug, PartialEq, Eq)]
pub enum Changes {
    /// The paths the file system named.
    Paths(BTreeSet<PathBuf>),
    /// The file system lost track of what changed, so every view refreshes.
    Unscoped,
}

impl Changes {
    /// What `event` says changed, or `None` when it changed nothing: it names no
    /// path, or it only read a file.
    #[must_use]
    pub fn of(event: notify::Result<Event>) -> Option<Self> {
        let Ok(event) = event else {
            return Some(Self::Unscoped);
        };

        if event.need_rescan() {
            return Some(Self::Unscoped);
        }

        if is_a_read(event.kind) || event.paths.is_empty() {
            return None;
        }

        Some(Self::Paths(event.paths.into_iter().collect()))
    }

    fn absorb(&mut self, more: Self) {
        match (self, more) {
            (Self::Unscoped, _) => {}
            (held, Self::Unscoped) => *held = Self::Unscoped,
            (Self::Paths(held), Self::Paths(more)) => held.extend(more),
        }
    }
}

/// An access that left the file as it was: anything but closing a handle opened
/// for writing.
fn is_a_read(kind: EventKind) -> bool {
    matches!(kind, EventKind::Access(access) if access != AccessKind::Close(AccessMode::Write))
}

/// What a held batch waits for once it is due.
#[derive(Clone, Copy)]
enum Wait {
    /// Nothing yet: it goes out at its due time unless someone is writing then.
    Nothing,
    /// Git has held the index lock since this time.
    IndexLock { since: Duration },
    /// The app was writing the repository, so the batch looks again at this time.
    AppWrite { look_again: Duration },
}

struct Held {
    due: Duration,
    changes: Changes,
    wait: Wait,
}

/// Releases changes in batches, at times measured from when the watch began.
///
/// The first change after a quiet spell goes out when its gather window closes,
/// and a change that follows a refresh waits until the pacing interval since that
/// refresh has passed. A change never moves the deadline already set.
#[derive(Default)]
pub struct Pacer {
    held: Option<Held>,
    delivered_at: Option<Duration>,
}

impl Pacer {
    /// Adds `changes`, seen at `now`, to the batch held for release.
    pub fn record(&mut self, now: Duration, changes: Changes) {
        if let Some(held) = &mut self.held {
            held.changes.absorb(changes);
            return;
        }

        let gathered = now + GATHER_WINDOW;
        let due = self.delivered_at.map_or(gathered, |delivered| {
            gathered.max(delivered + PACING_INTERVAL)
        });

        self.held = Some(Held {
            due,
            changes,
            wait: Wait::Nothing,
        });
    }

    /// When the held batch next needs looking at, or `None` when nothing is held.
    #[must_use]
    pub fn deadline(&self) -> Option<Duration> {
        self.held.as_ref().map(|held| match held.wait {
            Wait::Nothing => held.due,
            Wait::IndexLock { since } => since + LOCK_PATIENCE,
            Wait::AppWrite { look_again } => look_again,
        })
    }

    /// The held batch once it is due, unless the app is writing the repository,
    /// or the index is locked and has not been for [`LOCK_PATIENCE`] yet.
    pub fn release(&mut self, now: Duration, writer: impl FnOnce() -> Writer) -> Option<Changes> {
        let held = self.held.as_mut()?;
        if now < held.due {
            return None;
        }

        match writer() {
            Writer::App => {
                held.wait = Wait::AppWrite {
                    look_again: now + APP_WRITE_RECHECK,
                };
                return None;
            }
            Writer::Git => {
                let since = match held.wait {
                    Wait::IndexLock { since } => since,
                    Wait::Nothing | Wait::AppWrite { .. } => now,
                };
                if now < since + LOCK_PATIENCE {
                    held.wait = Wait::IndexLock { since };
                    return None;
                }
            }
            Writer::Nobody => {}
        }

        self.held.take().map(|held| held.changes)
    }

    /// Starts the pacing interval: a released batch reached a view at `at`.
    pub const fn refreshed(&mut self, at: Duration) {
        self.delivered_at = Some(at);
    }

    /// Whether a batch is held for release.
    #[must_use]
    pub const fn holds(&self) -> bool {
        self.held.is_some()
    }

    /// Drops the held batch, for a refresh that covers it.
    pub fn discard(&mut self) {
        self.held = None;
    }
}

/// Where to look for a writer midway through a worktree.
pub struct Writers {
    /// The lock git holds on this worktree's index while it writes it.
    index_lock: PathBuf,
    gate: GateKey,
}

impl Writers {
    /// The writers of `repo`'s worktree: git, by the lock it takes on the index, and
    /// this process, by the write gate.
    #[must_use]
    pub fn of(repo: &Repository) -> Self {
        Self {
            index_lock: repo.path().join("index.lock"),
            gate: GateKey::of(repo),
        }
    }

    /// Who is writing the repository now. The app is named over the index lock,
    /// which its own git run takes.
    #[must_use]
    pub fn current(&self) -> Writer {
        if write_gate::is_held(&self.gate) {
            Writer::App
        } else if self.index_lock.exists() {
            Writer::Git
        } else {
            Writer::Nobody
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use notify::event::{AccessKind, AccessMode, CreateKind, Flag, ModifyKind, RemoveKind};
    use notify::{Event, EventKind};

    use super::{
        APP_WRITE_RECHECK, Changes, GATHER_WINDOW, LOCK_PATIENCE, PACING_INTERVAL, Pacer, Writer,
    };

    const START: Duration = Duration::from_millis(100);

    const fn ms(count: u64) -> Duration {
        Duration::from_millis(count)
    }

    fn paths(names: &[&str]) -> Changes {
        Changes::Paths(names.iter().map(PathBuf::from).collect())
    }

    const fn unlocked() -> Writer {
        Writer::Nobody
    }

    const fn locked() -> Writer {
        Writer::Git
    }

    const fn app_writing() -> Writer {
        Writer::App
    }

    /// A pacer that released a batch at the returned time and refreshed a view with it.
    fn refreshed_once() -> (Pacer, Duration) {
        let delivered = START + GATHER_WINDOW;
        let mut pacer = Pacer::default();
        pacer.record(START, paths(&["a"]));
        pacer.release(delivered, unlocked);
        pacer.refreshed(delivered);
        (pacer, delivered)
    }

    mod changes_of {
        use super::*;

        #[test]
        fn an_event_names_the_paths_it_changed() {
            let event = Event::new(EventKind::Modify(ModifyKind::Any))
                .add_path("/repo/a".into())
                .add_path("/repo/b".into());

            assert_eq!(Changes::of(Ok(event)), Some(paths(&["/repo/a", "/repo/b"])));
        }

        #[test]
        fn an_event_without_paths_is_no_change() {
            let event = Event::new(EventKind::Modify(ModifyKind::Any));

            assert_eq!(Changes::of(Ok(event)), None);
        }

        #[test]
        fn a_rescan_is_an_unscoped_change() {
            let event = Event::new(EventKind::Any)
                .add_path("/repo/a".into())
                .set_flag(Flag::Rescan);

            assert_eq!(Changes::of(Ok(event)), Some(Changes::Unscoped));
        }

        #[test]
        fn a_rescan_naming_no_path_is_an_unscoped_change() {
            let event = Event::new(EventKind::Any).set_flag(Flag::Rescan);

            assert_eq!(Changes::of(Ok(event)), Some(Changes::Unscoped));
        }

        #[test]
        fn a_rescan_on_a_read_is_an_unscoped_change() {
            let event = Event::new(EventKind::Access(AccessKind::Open(AccessMode::Any)))
                .add_path("/repo/a".into())
                .set_flag(Flag::Rescan);

            assert_eq!(Changes::of(Ok(event)), Some(Changes::Unscoped));
        }

        #[test]
        fn a_backend_error_is_an_unscoped_change() {
            let error = notify::Error::generic("events were lost");

            assert_eq!(Changes::of(Err(error)), Some(Changes::Unscoped));
        }

        macro_rules! a_read {
            ($($name:ident: $access:expr,)*) => {$(
                #[test]
                fn $name() {
                    let event = Event::new(EventKind::Access($access)).add_path("/repo/a".into());

                    assert_eq!(Changes::of(Ok(event)), None);
                }
            )*};
        }

        a_read! {
            opening_a_file_is_no_change: AccessKind::Open(AccessMode::Any),
            reading_a_file_is_no_change: AccessKind::Read,
            closing_a_read_handle_is_no_change: AccessKind::Close(AccessMode::Read),
        }

        macro_rules! a_write {
            ($($name:ident: $kind:expr,)*) => {$(
                #[test]
                fn $name() {
                    let event = Event::new($kind).add_path("/repo/a".into());

                    assert_eq!(Changes::of(Ok(event)), Some(paths(&["/repo/a"])));
                }
            )*};
        }

        a_write! {
            closing_a_write_handle_changes_its_path:
                EventKind::Access(AccessKind::Close(AccessMode::Write)),
            creating_a_file_changes_its_path: EventKind::Create(CreateKind::File),
            modifying_a_file_changes_its_path: EventKind::Modify(ModifyKind::Any),
            removing_a_file_changes_its_path: EventKind::Remove(RemoveKind::File),
            an_unknown_event_changes_its_path: EventKind::Any,
        }
    }

    mod pacer {
        use super::*;

        #[test]
        fn has_no_deadline_while_nothing_is_held() {
            assert_eq!(Pacer::default().deadline(), None);
        }

        #[test]
        fn holds_an_isolated_change_until_the_gather_window_closes() {
            let mut pacer = Pacer::default();

            pacer.record(START, paths(&["a"]));

            assert_eq!(
                pacer.release(START + GATHER_WINDOW.saturating_sub(ms(1)), unlocked),
                None
            );
        }

        #[test]
        fn releases_an_isolated_change_when_the_gather_window_closes() {
            let mut pacer = Pacer::default();
            pacer.record(START, paths(&["a"]));

            let released = pacer.release(START + GATHER_WINDOW, unlocked);

            assert_eq!(released, Some(paths(&["a"])));
        }

        #[test]
        fn a_released_batch_leaves_nothing_held() {
            let mut pacer = Pacer::default();
            pacer.record(START, paths(&["a"]));

            pacer.release(START + GATHER_WINDOW, unlocked);

            assert_eq!(pacer.deadline(), None);
        }

        #[test]
        fn releases_changes_inside_the_gather_window_as_one_batch() {
            let mut pacer = Pacer::default();
            pacer.record(START, paths(&["b"]));
            pacer.record(START + ms(10), paths(&["a", "b"]));

            let released = pacer.release(START + GATHER_WINDOW, unlocked);

            assert_eq!(released, Some(paths(&["a", "b"])));
        }

        #[test]
        fn keeps_the_first_changes_deadline_while_changes_continue() {
            let mut pacer = Pacer::default();
            pacer.record(START, paths(&["a"]));

            pacer.record(START + GATHER_WINDOW.saturating_sub(ms(1)), paths(&["b"]));

            assert_eq!(pacer.deadline(), Some(START + GATHER_WINDOW));
        }

        #[test]
        fn holds_a_change_after_a_refresh_until_the_pacing_interval_ends() {
            let (mut pacer, delivered) = refreshed_once();

            pacer.record(delivered + ms(1), paths(&["b"]));

            assert_eq!(pacer.deadline(), Some(delivered + PACING_INTERVAL));
        }

        #[test]
        fn releases_every_change_held_during_the_pacing_interval_together() {
            let (mut pacer, delivered) = refreshed_once();
            pacer.record(delivered + ms(50), paths(&["c"]));
            pacer.record(delivered + ms(100), paths(&["b"]));
            pacer.record(delivered + ms(200), paths(&["c"]));

            let released = pacer.release(delivered + PACING_INTERVAL, unlocked);

            assert_eq!(released, Some(paths(&["b", "c"])));
        }

        #[test]
        fn gives_a_change_after_a_quiet_interval_the_gather_window_again() {
            let (mut pacer, delivered) = refreshed_once();
            let quiet = delivered + PACING_INTERVAL + ms(1);

            pacer.record(quiet, paths(&["b"]));

            assert_eq!(pacer.deadline(), Some(quiet + GATHER_WINDOW));
        }

        #[test]
        fn gives_a_change_after_a_release_that_refreshed_nothing_the_gather_window() {
            let released = START + GATHER_WINDOW;
            let mut pacer = Pacer::default();
            pacer.record(START, paths(&["target/out.o"]));
            pacer.release(released, unlocked);

            pacer.record(released + ms(1), paths(&["a"]));

            assert_eq!(pacer.deadline(), Some(released + ms(1) + GATHER_WINDOW));
        }

        #[test]
        fn an_unscoped_change_leaves_the_whole_batch_unscoped() {
            let mut pacer = Pacer::default();
            pacer.record(START, paths(&["a"]));
            pacer.record(START, Changes::Unscoped);
            pacer.record(START, paths(&["b"]));

            let released = pacer.release(START + GATHER_WINDOW, unlocked);

            assert_eq!(released, Some(Changes::Unscoped));
        }

        #[test]
        fn holds_nothing_at_first() {
            assert!(!Pacer::default().holds());
        }

        #[test]
        fn holds_a_recorded_change() {
            let mut pacer = Pacer::default();

            pacer.record(START, paths(&["a"]));

            assert!(pacer.holds());
        }

        #[test]
        fn never_releases_a_discarded_batch() {
            let mut pacer = Pacer::default();
            pacer.record(START, paths(&["a"]));

            pacer.discard();

            assert_eq!(pacer.release(START + GATHER_WINDOW, unlocked), None);
        }

        mod when_the_index_is_locked {
            use super::*;

            #[test]
            fn holds_a_due_batch() {
                let mut pacer = Pacer::default();
                pacer.record(START, paths(&["a"]));

                assert_eq!(pacer.release(START + GATHER_WINDOW, locked), None);
            }

            #[test]
            fn waits_out_the_lock_patience_from_when_the_batch_fell_due() {
                let due = START + GATHER_WINDOW;
                let mut pacer = Pacer::default();
                pacer.record(START, paths(&["a"]));

                pacer.release(due, locked);

                assert_eq!(pacer.deadline(), Some(due + LOCK_PATIENCE));
            }

            #[test]
            fn does_not_look_at_the_lock_before_the_batch_is_due() {
                let mut pacer = Pacer::default();
                pacer.record(START, paths(&["a"]));

                let released = pacer.release(START + GATHER_WINDOW.saturating_sub(ms(1)), || {
                    panic!("looked for a writer before the batch was due")
                });

                assert_eq!(released, None);
            }

            #[test]
            fn runs_the_patience_from_when_the_lock_was_first_seen() {
                let seen = START + GATHER_WINDOW;
                let mut pacer = Pacer::default();
                pacer.record(START, paths(&["a"]));
                pacer.release(seen, locked);
                pacer.release(seen + ms(500), locked);

                let held = pacer.release(seen + LOCK_PATIENCE.saturating_sub(ms(1)), locked);
                let released = pacer.release(seen + LOCK_PATIENCE, locked);

                assert_eq!((held, released), (None, Some(paths(&["a"]))));
            }

            #[test]
            fn releases_the_batch_once_the_lock_clears() {
                let due = START + GATHER_WINDOW;
                let mut pacer = Pacer::default();
                pacer.record(START, paths(&["a"]));
                pacer.release(due, locked);
                pacer.record(due + ms(40), paths(&["index"]));

                let released = pacer.release(due + ms(40), unlocked);

                assert_eq!(released, Some(paths(&["a", "index"])));
            }

            #[test]
            fn releases_the_batch_when_a_lock_outlasts_the_patience() {
                let due = START + GATHER_WINDOW;
                let mut pacer = Pacer::default();
                pacer.record(START, paths(&["a"]));
                pacer.release(due, locked);

                let released = pacer.release(due + LOCK_PATIENCE, locked);

                assert_eq!(released, Some(paths(&["a"])));
            }
        }

        /// Trunk's own git run, such as a pull that rebases, writes the repository for
        /// seconds. Released midway, its batches showed each step of the run.
        mod when_the_app_is_writing_the_repository {
            use super::*;

            #[test]
            fn holds_a_due_batch_past_the_lock_patience() {
                let due = START + GATHER_WINDOW;
                let mut pacer = Pacer::default();
                pacer.record(START, paths(&["a"]));
                pacer.release(due, app_writing);

                assert_eq!(pacer.release(due + LOCK_PATIENCE, app_writing), None);
            }

            #[test]
            fn looks_again_a_recheck_interval_after_it_last_looked() {
                let due = START + GATHER_WINDOW;
                let mut pacer = Pacer::default();
                pacer.record(START, paths(&["a"]));
                pacer.release(due, app_writing);
                let looked = due + APP_WRITE_RECHECK + ms(3);

                pacer.release(looked, app_writing);

                assert_eq!(pacer.deadline(), Some(looked + APP_WRITE_RECHECK));
            }

            #[test]
            fn waits_out_the_lock_patience_when_git_locks_the_index_as_the_write_ends() {
                let due = START + GATHER_WINDOW;
                let mut pacer = Pacer::default();
                pacer.record(START, paths(&["a"]));
                pacer.release(due, app_writing);
                let ended = due + APP_WRITE_RECHECK;

                pacer.release(ended, locked);

                assert_eq!(pacer.deadline(), Some(ended + LOCK_PATIENCE));
            }

            #[test]
            fn gives_a_lock_seen_before_the_write_its_patience_again_after_it() {
                let due = START + GATHER_WINDOW;
                let mut pacer = Pacer::default();
                pacer.record(START, paths(&["a"]));
                pacer.release(due, locked);
                pacer.release(due + LOCK_PATIENCE * 2, app_writing);
                let ended = due + LOCK_PATIENCE * 2 + APP_WRITE_RECHECK;

                let released = pacer.release(ended, locked);

                assert_eq!(
                    (released, pacer.deadline()),
                    (None, Some(ended + LOCK_PATIENCE))
                );
            }

            #[test]
            fn releases_every_change_it_held_once_the_write_ends() {
                let due = START + GATHER_WINDOW;
                let mut pacer = Pacer::default();
                pacer.record(START, paths(&["a"]));
                pacer.release(due, app_writing);
                let midway = due + ms(500);
                pacer.record(midway, paths(&["b"]));
                pacer.release(midway, app_writing);

                let released = pacer.release(midway + APP_WRITE_RECHECK, unlocked);

                assert_eq!(released, Some(paths(&["a", "b"])));
            }
        }
    }

    mod writers {
        use super::super::Writers;
        use super::Writer;

        /// The writers a watch of the worktree at `path` looks for. A temporary
        /// directory on macOS sits under `/var`, whose canonical form is `/private/var`,
        /// so these tests also pin that the watch names the repository as the gate does.
        fn watching(path: &std::path::Path) -> Writers {
            Writers::of(&git2::Repository::open(path).unwrap())
        }

        #[test]
        fn names_the_app_while_a_turn_on_the_watched_path_holds_it() {
            let dir = tempfile::tempdir().unwrap();
            git2::Repository::init(dir.path()).unwrap();
            let writers = watching(dir.path());

            let repo = git2::Repository::open(dir.path()).unwrap();
            let turn = trunk_git::write_gate::wait_for_turn(&repo);
            let during = writers.current();
            drop(turn);

            assert_eq!((during, writers.current()), (Writer::App, Writer::Nobody));
        }

        #[test]
        fn names_the_app_over_the_index_lock_its_own_git_run_takes() {
            let dir = tempfile::tempdir().unwrap();
            let repo = git2::Repository::init(dir.path()).unwrap();
            std::fs::write(repo.path().join("index.lock"), "").unwrap();
            let writers = watching(dir.path());

            let turn = trunk_git::write_gate::wait_for_turn(&repo);
            let during = writers.current();
            drop(turn);

            assert_eq!((during, writers.current()), (Writer::App, Writer::Git));
        }
    }
}
