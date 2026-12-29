use std::fs;

use git2::Repository;
use trunk_git::test_repo::stage;

use crate::journeys::session::Session;
use crate::journeys::two_files::two_files_changed;

pub(super) fn changed_on_both_sides() -> Session {
    let dir = two_files_changed();
    let repo = Repository::open(dir.path()).unwrap();
    let lines = fs::read_to_string(dir.path().join("a.txt")).unwrap();
    stage(
        &repo,
        &[("a.txt", &lines.replace("line 1\n", "first staged\n"))],
    );
    fs::write(
        dir.path().join("a.txt"),
        lines.replace("line 1\n", "then edited\n"),
    )
    .unwrap();

    Session::open(dir, 150, 30)
}

pub(super) fn both_files_edited() -> Session {
    let dir = two_files_changed();
    fs::write(dir.path().join("a.txt"), "edited\n").unwrap();
    fs::write(dir.path().join("b.txt"), "edited\n").unwrap();

    Session::open(dir, 150, 30)
}

pub(super) fn two_unstaged_hunks() -> Session {
    let dir = two_files_changed();
    let path = dir.path().join("a.txt");
    fs::write(&path, two_hunks(&fs::read_to_string(&path).unwrap())).unwrap();

    Session::open(dir, 150, 30)
}

fn two_hunks(lines: &str) -> String {
    lines
        .replace("line 1\n", "first rewritten\n")
        .replace("line 25\n", "last rewritten\n")
}

pub(super) fn two_staged_hunks() -> Session {
    let dir = two_files_changed();
    let repo = Repository::open(dir.path()).unwrap();
    let lines = fs::read_to_string(dir.path().join("a.txt")).unwrap();
    stage(&repo, &[("a.txt", &two_hunks(&lines))]);

    Session::open(dir, 150, 30)
}
