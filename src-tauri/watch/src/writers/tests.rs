use git2::Repository;
use trunk_git::test_repo::fixture;
use trunk_git::write_gate::wait_for_turn;

use super::{Writer, Writers};

#[test]
fn names_the_app_while_a_turn_on_another_open_of_the_repository_holds_it() {
    let (dir, repo) = fixture();
    let writers = Writers::of(&Repository::open(dir.path()).unwrap());

    let turn = wait_for_turn(&repo);
    let during = writers.current();
    drop(turn);

    assert_eq!((during, writers.current()), (Writer::App, Writer::Nobody));
}

#[test]
fn names_the_app_over_the_index_lock_its_own_git_run_takes() {
    let (_dir, repo) = fixture();
    std::fs::write(repo.path().join("index.lock"), "").unwrap();
    let writers = Writers::of(&repo);

    let turn = wait_for_turn(&repo);
    let during = writers.current();
    drop(turn);

    assert_eq!((during, writers.current()), (Writer::App, Writer::Git));
}
