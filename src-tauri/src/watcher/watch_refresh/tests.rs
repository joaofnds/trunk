use trunk_watch::batch::Batch;
use trunk_watch::following::followed;

use super::*;

#[tokio::test]
async fn an_abandoned_full_refresh_requests_a_catch_up() {
    let directory = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(directory.path()).unwrap();
    let turn = trunk_git::write_gate::wait_for_turn(&repo);
    let (watch, batches, _following) = followed(directory.path());

    let refresh = WatchRefresh::request(watch).await;
    drop(refresh);
    drop(turn);

    assert_eq!(batches.recv(), Ok(Batch::Unscoped));
}
