mod queue;

use queue::{
    a_rebuild, a_rebuild_in_the_current_session, assert_reopening_drops_the_queued_rebuild,
    assert_the_running_capture_is_published_first,
};

#[test]
fn a_queued_rebuild_lets_the_running_capture_publish() {
    assert_the_running_capture_is_published_first(a_rebuild);
}

#[test]
fn a_queued_session_rebuild_lets_the_running_capture_publish() {
    assert_the_running_capture_is_published_first(a_rebuild_in_the_current_session);
}

#[test]
fn a_queued_rebuild_does_not_run_once_its_repository_reopens() {
    assert_reopening_drops_the_queued_rebuild(a_rebuild);
}

#[test]
fn a_queued_session_rebuild_does_not_run_once_its_repository_reopens() {
    assert_reopening_drops_the_queued_rebuild(a_rebuild_in_the_current_session);
}
