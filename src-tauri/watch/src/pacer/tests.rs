use std::path::PathBuf;
use std::time::Duration;

use super::{
    APP_WRITE_RECHECK, Changes, GATHER_WINDOW, LOCK_PATIENCE, PACING_INTERVAL, Pacer, Writer,
};
use crate::changes::Paths;

const START: Duration = Duration::from_millis(100);

const fn ms(count: u64) -> Duration {
    Duration::from_millis(count)
}

fn paths(names: &[&str]) -> Changes {
    Changes::Paths(Paths::of(names.iter().map(PathBuf::from)).unwrap())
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

/// What `pacer` releases at `now`, delivered to a view that refreshes with it.
fn released(pacer: &mut Pacer, now: Duration, writer: impl FnOnce() -> Writer) -> Option<Changes> {
    let mut delivered = None;
    pacer.release(now, writer, |changes| {
        delivered = Some(changes);
        true
    });

    delivered
}

/// A pacer that released a batch at the returned time and refreshed a view with it.
fn refreshed_once() -> (Pacer, Duration) {
    let delivered = START + GATHER_WINDOW;
    let mut pacer = Pacer::default();
    pacer.record(START, paths(&["a"]));
    released(&mut pacer, delivered, unlocked);

    (pacer, delivered)
}

#[test]
fn has_no_deadline_while_nothing_is_held() {
    assert_eq!(Pacer::default().deadline(), None);
}

#[test]
fn holds_an_isolated_change_until_the_gather_window_closes() {
    let mut pacer = Pacer::default();

    pacer.record(START, paths(&["a"]));

    assert_eq!(
        released(
            &mut pacer,
            START + GATHER_WINDOW.saturating_sub(ms(1)),
            unlocked
        ),
        None
    );
}

#[test]
fn releases_an_isolated_change_when_the_gather_window_closes() {
    let mut pacer = Pacer::default();
    pacer.record(START, paths(&["a"]));

    let released = released(&mut pacer, START + GATHER_WINDOW, unlocked);

    assert_eq!(released, Some(paths(&["a"])));
}

#[test]
fn a_released_batch_leaves_nothing_held() {
    let mut pacer = Pacer::default();
    pacer.record(START, paths(&["a"]));

    released(&mut pacer, START + GATHER_WINDOW, unlocked);

    assert_eq!(pacer.deadline(), None);
}

#[test]
fn releases_changes_inside_the_gather_window_as_one_batch() {
    let mut pacer = Pacer::default();
    pacer.record(START, paths(&["b"]));
    pacer.record(START + ms(10), paths(&["a", "b"]));

    let released = released(&mut pacer, START + GATHER_WINDOW, unlocked);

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

    let released = released(&mut pacer, delivered + PACING_INTERVAL, unlocked);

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
    pacer.release(released, unlocked, |_| false);

    pacer.record(released + ms(1), paths(&["a"]));

    assert_eq!(pacer.deadline(), Some(released + ms(1) + GATHER_WINDOW));
}

#[test]
fn an_unscoped_change_leaves_the_whole_batch_unscoped() {
    let mut pacer = Pacer::default();
    pacer.record(START, paths(&["a"]));
    pacer.record(START, Changes::Unscoped);
    pacer.record(START, paths(&["b"]));

    let released = released(&mut pacer, START + GATHER_WINDOW, unlocked);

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

    assert_eq!(released(&mut pacer, START + GATHER_WINDOW, unlocked), None);
}

mod when_the_index_is_locked {
    use super::*;

    #[test]
    fn holds_a_due_batch() {
        let mut pacer = Pacer::default();
        pacer.record(START, paths(&["a"]));

        assert_eq!(released(&mut pacer, START + GATHER_WINDOW, locked), None);
    }

    #[test]
    fn waits_out_the_lock_patience_from_when_the_batch_fell_due() {
        let due = START + GATHER_WINDOW;
        let mut pacer = Pacer::default();
        pacer.record(START, paths(&["a"]));

        released(&mut pacer, due, locked);

        assert_eq!(pacer.deadline(), Some(due + LOCK_PATIENCE));
    }

    #[test]
    fn does_not_look_at_the_lock_before_the_batch_is_due() {
        let mut pacer = Pacer::default();
        pacer.record(START, paths(&["a"]));

        let released = released(
            &mut pacer,
            START + GATHER_WINDOW.saturating_sub(ms(1)),
            || panic!("looked for a writer before the batch was due"),
        );

        assert_eq!(released, None);
    }

    #[test]
    fn runs_the_patience_from_when_the_lock_was_first_seen() {
        let seen = START + GATHER_WINDOW;
        let mut pacer = Pacer::default();
        pacer.record(START, paths(&["a"]));
        released(&mut pacer, seen, locked);
        released(&mut pacer, seen + ms(500), locked);

        let held = released(
            &mut pacer,
            seen + LOCK_PATIENCE.saturating_sub(ms(1)),
            locked,
        );
        let released = released(&mut pacer, seen + LOCK_PATIENCE, locked);

        assert_eq!((held, released), (None, Some(paths(&["a"]))));
    }

    #[test]
    fn releases_the_batch_once_the_lock_clears() {
        let due = START + GATHER_WINDOW;
        let mut pacer = Pacer::default();
        pacer.record(START, paths(&["a"]));
        released(&mut pacer, due, locked);
        pacer.record(due + ms(40), paths(&["index"]));

        let released = released(&mut pacer, due + ms(40), unlocked);

        assert_eq!(released, Some(paths(&["a", "index"])));
    }

    #[test]
    fn releases_the_batch_when_a_lock_outlasts_the_patience() {
        let due = START + GATHER_WINDOW;
        let mut pacer = Pacer::default();
        pacer.record(START, paths(&["a"]));
        released(&mut pacer, due, locked);

        let released = released(&mut pacer, due + LOCK_PATIENCE, locked);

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
        released(&mut pacer, due, app_writing);

        assert_eq!(released(&mut pacer, due + LOCK_PATIENCE, app_writing), None);
    }

    #[test]
    fn looks_again_a_recheck_interval_after_it_last_looked() {
        let due = START + GATHER_WINDOW;
        let mut pacer = Pacer::default();
        pacer.record(START, paths(&["a"]));
        released(&mut pacer, due, app_writing);
        let looked = due + APP_WRITE_RECHECK + ms(3);

        released(&mut pacer, looked, app_writing);

        assert_eq!(pacer.deadline(), Some(looked + APP_WRITE_RECHECK));
    }

    #[test]
    fn waits_out_the_lock_patience_when_git_locks_the_index_as_the_write_ends() {
        let due = START + GATHER_WINDOW;
        let mut pacer = Pacer::default();
        pacer.record(START, paths(&["a"]));
        released(&mut pacer, due, app_writing);
        let ended = due + APP_WRITE_RECHECK;

        released(&mut pacer, ended, locked);

        assert_eq!(pacer.deadline(), Some(ended + LOCK_PATIENCE));
    }

    #[test]
    fn gives_a_lock_seen_before_the_write_its_patience_again_after_it() {
        let due = START + GATHER_WINDOW;
        let mut pacer = Pacer::default();
        pacer.record(START, paths(&["a"]));
        released(&mut pacer, due, locked);
        released(&mut pacer, due + LOCK_PATIENCE * 2, app_writing);
        let ended = due + LOCK_PATIENCE * 2 + APP_WRITE_RECHECK;

        let released = released(&mut pacer, ended, locked);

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
        released(&mut pacer, due, app_writing);
        let midway = due + ms(500);
        pacer.record(midway, paths(&["b"]));
        released(&mut pacer, midway, app_writing);

        let released = released(&mut pacer, midway + APP_WRITE_RECHECK, unlocked);

        assert_eq!(released, Some(paths(&["a", "b"])));
    }
}
