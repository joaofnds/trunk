use super::*;

fn repository() -> (tempfile::TempDir, git2::Repository) {
    let dir = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    (dir, repo)
}

#[test]
fn a_held_repository_reads_what_another_handle_staged_after_this_one_read_the_index() {
    let (dir, repo) = repository();
    assert_eq!(repo.index().unwrap().len(), 0);
    std::fs::write(dir.path().join("a.txt"), "a").unwrap();
    let other = git2::Repository::open(dir.path()).unwrap();
    let mut index = other.index().unwrap();
    index.add_path(Path::new("a.txt")).unwrap();
    index.write().unwrap();

    let staged = hold(&repo, |repo| Ok(repo.index()?.len())).unwrap();

    assert_eq!(staged, 1);
}

#[test]
#[should_panic(expected = "is already held by this thread")]
fn holding_a_repository_again_from_inside_its_body_panics() {
    let (_dir, repo) = repository();

    let _ = hold(&repo, |repo| hold(repo, |_| Ok(())));
}

#[test]
#[should_panic(expected = "is already held by this thread")]
fn waiting_for_a_turn_from_inside_a_body_of_the_same_repository_panics() {
    let (_dir, repo) = repository();

    let _ = hold(&repo, |repo| {
        let _turn = wait_for_turn(repo);
        Ok(())
    });
}

#[test]
fn a_repository_can_be_held_again_after_a_body_panicked() {
    let (_dir, repo) = repository();
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        hold(&repo, |_| -> Result<(), TrunkError> {
            panic!("the body failed")
        })
    }));
    assert!(panicked.is_err());

    let again = hold(&repo, |_| Ok("again"));

    assert_eq!(again.unwrap(), "again");
}

#[test]
fn a_body_may_hold_another_repository() {
    let (_one_dir, one) = repository();
    let (_two_dir, two) = repository();

    let held = hold(&one, |_| hold(&two, |_| Ok("both")));

    assert_eq!(held.unwrap(), "both");
}

#[test]
fn a_git_process_can_be_held_for_on_an_index_libgit2_cannot_read() {
    let (dir, repo) = repository();
    std::fs::write(dir.path().join("a.txt"), "a").unwrap();
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    };
    git(&["add", "a.txt"]);
    git(&["update-index", "--split-index"]);

    let for_libgit2 = hold(&repo, |_| Ok(()));
    let for_git = hold_for_git(&repo, |_| Ok("ran"));

    assert!(for_libgit2.is_err(), "libgit2 reads a split index here");
    assert_eq!(for_git.unwrap(), "ran");
}

#[test]
fn a_repository_reads_as_held_only_while_a_writer_holds_it() {
    let (_dir, repo) = repository();
    let key = GateKey::of(&repo);
    let before = is_held(&key);

    let during = hold_for_git(&repo, |_| Ok(is_held(&key))).unwrap();

    assert_eq!((before, during, is_held(&key)), (false, true, false));
}

#[test]
fn a_turn_holds_the_repository_until_it_drops() {
    let (_dir, repo) = repository();
    let key = GateKey::of(&repo);
    let turn = wait_for_turn(&repo);
    let during = is_held(&key);

    drop(turn);

    assert_eq!((during, is_held(&key)), (true, false));
}

#[test]
fn a_repository_can_be_held_again_once_its_body_returned() {
    let (_dir, repo) = repository();
    hold(&repo, |_| Ok(())).unwrap();

    let again = hold(&repo, |_| Ok("again"));

    assert_eq!(again.unwrap(), "again");
}
