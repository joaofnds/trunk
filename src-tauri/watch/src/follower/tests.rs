mod followers;

use trunk_git::write_gate::wait_for_turn;

use crate::batch::Batch;
use crate::pacer::{APP_WRITE_RECHECK, GATHER_WINDOW, PACING_INTERVAL};
use crate::test_changes::changed;
use crate::test_times::ms;
use followers::{edit, follower};

#[test]
fn an_edit_goes_out_once_its_batch_is_due() {
    let (_dir, _repo, mut follower, root) = follower();

    follower.record(ms(0), changed(&root, &["src.rs"]));

    assert_eq!(follower.take_due(GATHER_WINDOW), Some(edit("src.rs")));
}

#[test]
fn the_catch_up_goes_out_unscoped() {
    let (_dir, _repo, mut follower, _root) = follower();

    follower.catch_up(ms(0));

    assert_eq!(follower.take_due(GATHER_WINDOW), Some(Batch::Unscoped));
}

#[test]
fn a_follower_holding_nothing_waits_without_a_deadline() {
    let (_dir, _repo, follower, _root) = follower();

    assert_eq!(follower.deadline(), None);
}

#[test]
fn a_batch_that_went_out_paces_the_next() {
    let (_dir, _repo, mut follower, root) = follower();
    follower.record(ms(0), changed(&root, &["src.rs"]));
    follower.take_due(ms(100));
    follower.record(ms(110), changed(&root, &["src.rs"]));

    let paced = follower.take_due(ms(110) + GATHER_WINDOW);
    let due = follower.take_due(ms(100) + PACING_INTERVAL);

    assert_eq!((paced, due), (None, Some(edit("src.rs"))));
}

mod when_a_batch_shows_nothing {
    use super::*;

    #[test]
    fn it_never_goes_out() {
        let (_dir, _repo, mut follower, root) = follower();

        follower.record(ms(0), changed(&root, &[".git/objects/ab/cdef"]));

        assert_eq!(follower.take_due(ms(5_000)), None);
    }

    #[test]
    fn it_does_not_pace_the_next() {
        let (_dir, _repo, mut follower, root) = follower();
        follower.record(ms(0), changed(&root, &[".git/objects/ab/cdef"]));
        follower.take_due(ms(100));

        follower.record(ms(110), changed(&root, &["src.rs"]));

        assert_eq!(
            follower.take_due(ms(110) + GATHER_WINDOW),
            Some(edit("src.rs"))
        );
    }
}

mod when_the_repository_is_being_written {
    use super::*;

    #[test]
    fn a_due_batch_waits_for_git_to_release_the_index_lock() {
        let (_dir, _repo, mut follower, root) = follower();
        let lock = root.join(".git/index.lock");
        std::fs::write(&lock, "").unwrap();
        follower.record(ms(0), changed(&root, &["src.rs"]));

        let locked = follower.take_due(GATHER_WINDOW);
        std::fs::remove_file(&lock).unwrap();
        let released = follower.take_due(GATHER_WINDOW + ms(5));

        assert_eq!((locked, released), (None, Some(edit("src.rs"))));
    }

    #[test]
    fn a_due_batch_waits_for_the_apps_own_write_to_end() {
        let (_dir, repo, mut follower, root) = follower();
        let turn = wait_for_turn(&repo);
        follower.record(ms(0), changed(&root, &["src.rs"]));

        let writing = follower.take_due(GATHER_WINDOW);
        drop(turn);
        let written = follower.take_due(GATHER_WINDOW + APP_WRITE_RECHECK);

        assert_eq!((writing, written), (None, Some(edit("src.rs"))));
    }
}

mod when_a_refresh_covers_what_is_pending {
    use super::*;

    #[test]
    fn the_changes_held_before_it_never_go_out() {
        let (_dir, _repo, mut follower, _root) = follower();
        follower.catch_up(ms(0));

        let mut held_any = None;
        follower.cover_pending(|held| {
            held_any = Some(held);
            true
        });

        assert_eq!((held_any, follower.take_due(ms(5_000))), (Some(true), None));
    }

    #[test]
    fn it_hears_that_nothing_was_held() {
        let (_dir, _repo, mut follower, _root) = follower();

        let mut held_any = None;
        follower.cover_pending(|held| {
            held_any = Some(held);
            true
        });

        assert_eq!(held_any, Some(false));
    }

    #[test]
    fn a_later_change_goes_out() {
        let (_dir, _repo, mut follower, root) = follower();
        follower.catch_up(ms(0));
        follower.cover_pending(|_| true);

        follower.record(ms(10), changed(&root, &["later.txt"]));

        assert_eq!(
            follower.take_due(ms(10) + GATHER_WINDOW),
            Some(edit("later.txt"))
        );
    }

    #[test]
    fn the_changes_stay_held_when_the_refresh_stopped_waiting_for_the_answer() {
        let (_dir, _repo, mut follower, _root) = follower();
        follower.catch_up(ms(0));

        follower.cover_pending(|_| false);

        assert_eq!(follower.take_due(GATHER_WINDOW), Some(Batch::Unscoped));
    }
}
