use crate::machines::fixtures::answers::not_open;
use crate::machines::fixtures::machine::Delta;
use crate::machines::fixtures::notices::replaced;
use crate::machines::fixtures::scripts::{HANGS_UP, MAX_REQUEST_BYTES};

#[test]
fn an_asset_of_a_repository_open_on_a_machine_is_read_there_and_typed_here() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();

    let served = delta.asset("/repository", "logo.png");

    assert_eq!(served, Ok((b"PNG".to_vec(), "image/png")));
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "asset trunk-asset://asset/?repo=%2Frepository&rev=head&path=logo.png"
        ]
    );
}

#[test]
fn an_asset_of_a_repository_the_window_has_not_opened_reaches_no_machine() {
    let delta = Delta::reachable();

    let served = delta.asset("/repository", "logo.png");

    assert_eq!(served, Err(not_open("tailnet://delta/repository")));
    assert_eq!(delta.heard(), Vec::<&str>::new());
}

#[test]
fn an_oversized_open_does_not_make_the_repository_available_to_assets() {
    let delta = Delta::reachable();
    let path = format!("/{}", "x".repeat(MAX_REQUEST_BYTES));
    delta.answer("open_repo", &path).unwrap_err();

    let served = delta.asset(&path, "logo.png");

    assert_eq!(served, Err(not_open(&format!("tailnet://delta{path}"))));
    assert_eq!(delta.heard(), ["connected"]);
}

#[test]
fn an_asset_of_a_repository_the_window_closed_is_not_asked_for() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer("close_repo", "/repository").unwrap();

    let served = delta.asset("/repository", "logo.png");

    assert_eq!(served, Err(not_open("tailnet://delta/repository")));
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "close_repo /repository"
        ]
    );
}

#[test]
fn an_asset_asked_for_after_its_connection_ended_is_read_on_a_new_one() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    let served = delta.asset("/repository", "logo.png");

    assert_eq!(served, Ok((b"PNG".to_vec(), "image/png")));
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "hang_up /repository",
            "connected",
            "open_repo /repository",
            "asset trunk-asset://asset/?repo=%2Frepository&rev=head&path=logo.png"
        ]
    );
    assert_eq!(delta.told(), replaced("/repository"));
}
