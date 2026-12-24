//! Journeys through the working tree's changes, staged and not.

use std::fs;

use git2::Repository;
use trunk_git::test_repo::stage;

use super::session::Session;
use super::two_files::two_files_changed;

/// The app open on [`two_files_changed`] with `a.txt`'s first line staged as "first
/// staged", then changed again in the working tree to "then edited".
fn changed_on_both_sides() -> Session {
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

#[test]
fn the_first_file_of_the_wip_row_opens_its_unstaged_diff() {
    let mut session = changed_on_both_sides();

    session.press("<enter><enter>");

    assert!(
        session.shows("then edited") && session.shows(" 1/2 "),
        "{}",
        session.dump()
    );
}

#[test]
fn a_file_below_the_unstaged_ones_opens_its_staged_diff() {
    let mut session = changed_on_both_sides();

    session.press("<enter>j<enter>");

    assert!(
        session.shows("first staged") && !session.shows("then edited") && session.shows(" 2/2 "),
        "{}",
        session.dump()
    );
}

/// The app open on [`two_files_changed`] with both files changed again in the working
/// tree, so its WIP row lists `a.txt` then `b.txt` as unstaged.
fn both_files_edited() -> Session {
    let dir = two_files_changed();
    fs::write(dir.path().join("a.txt"), "edited\n").unwrap();
    fs::write(dir.path().join("b.txt"), "edited\n").unwrap();

    Session::open(dir, 150, 30)
}

#[test]
fn s_on_an_unstaged_file_moves_it_to_the_staged_files() {
    let mut session = both_files_edited();

    session.press("<enter>s");

    assert!(
        session.shows("Unstaged files  1") && session.shows("Staged files  1"),
        "{}",
        session.dump()
    );
}

#[test]
fn u_on_a_staged_file_moves_it_back_to_the_unstaged_files() {
    let mut session = changed_on_both_sides();

    session.press("<enter>ju");

    assert!(
        session.shows("Unstaged files  1") && session.shows("Staged files  0"),
        "{}",
        session.dump()
    );
}

#[test]
fn s_on_a_file_the_repository_filters_stages_what_the_filter_makes() {
    let dir = two_files_changed();
    let repo = Repository::open(dir.path()).unwrap();
    let mut config = repo.config().unwrap();
    config
        .set_str("filter.hide.clean", "sed s/secret/hidden/")
        .unwrap();
    let attributes = dir.path().join(".git/info/attributes");
    fs::write(attributes, "a.txt filter=hide\n").unwrap();
    fs::write(dir.path().join("a.txt"), "a secret\n").unwrap();
    let mut session = Session::open(dir, 150, 30);

    session.press("<enter>s");

    let staged = repo.index().unwrap().get_path("a.txt".as_ref(), 0).unwrap();
    let staged = repo.find_blob(staged.id).unwrap();
    assert_eq!(staged.content(), b"a hidden\n", "{}", session.dump());
}

#[test]
fn a_second_s_typed_ahead_stages_the_file_that_moved_up_under_the_cursor() {
    let mut session = both_files_edited();
    session.press("<enter>");

    session.type_ahead("ss");

    assert!(
        session.shows("Unstaged files  0") && session.shows("Staged files  2"),
        "{}",
        session.dump()
    );
}

#[test]
fn s_typed_ahead_after_leaving_the_wip_row_stages_nothing() {
    let mut session = both_files_edited();

    session.type_ahead("jls");

    let staged = crate::detail::uncommitted(&session.repo).unwrap().staged;
    assert!(staged.is_empty(), "{staged:?}\n{}", session.dump());
}

#[test]
fn the_watch_telling_of_the_index_s_just_wrote_reads_nothing_again() {
    let mut session = both_files_edited();
    session.press("<enter>s");
    session.write("unreported.txt", "written as the index was\n");

    session.index_changes();

    assert!(!session.shows("unreported.txt"), "{}", session.dump());
}

#[test]
fn s_while_another_git_holds_the_index_says_why_nothing_moved() {
    let mut session = both_files_edited();
    session.press("<enter>");
    fs::write(session.repo.path().join("index.lock"), "").unwrap();

    session.press("s");

    assert!(
        session.footer().starts_with(" could not stage a.txt: ")
            && session.shows("Unstaged files  2"),
        "{}",
        session.dump()
    );
}

/// `a.txt` of [`two_files_changed`] with its first and its twenty-fifth line rewritten, so
/// its change is two hunks.
fn two_hunks(lines: &str) -> String {
    lines
        .replace("line 1\n", "first rewritten\n")
        .replace("line 25\n", "last rewritten\n")
}

/// The app open on [`two_files_changed`] with [`two_hunks`] in the working tree.
fn two_unstaged_hunks() -> Session {
    let dir = two_files_changed();
    let path = dir.path().join("a.txt");
    fs::write(&path, two_hunks(&fs::read_to_string(&path).unwrap())).unwrap();

    Session::open(dir, 150, 30)
}

#[test]
fn s_in_a_diff_stages_the_hunk_under_the_cursor_alone() {
    let mut session = two_unstaged_hunks();
    session.press("<enter><enter>");

    session.press("s");

    assert!(
        !session.shows("first rewritten") && session.shows("last rewritten"),
        "{}",
        session.dump()
    );
}

#[test]
fn s_on_the_last_hunk_of_a_diff_the_pane_holds_whole_stages_it_alone() {
    let mut session = two_unstaged_hunks();
    session.press("<enter><enter>}");

    session.press("s");

    assert!(
        session.shows("first rewritten") && !session.shows("last rewritten"),
        "{}",
        session.dump()
    );
}

#[test]
fn s_typed_ahead_after_capital_g_stages_the_last_hunk() {
    let mut session = two_unstaged_hunks();
    session.press("<enter><enter>");

    session.type_ahead("Gs");

    assert!(
        session.shows("first rewritten") && !session.shows("last rewritten"),
        "{}",
        session.dump()
    );
}

/// The app open on [`two_files_changed`] with [`two_hunks`] staged.
fn two_staged_hunks() -> Session {
    let dir = two_files_changed();
    let repo = Repository::open(dir.path()).unwrap();
    let lines = fs::read_to_string(dir.path().join("a.txt")).unwrap();
    stage(&repo, &[("a.txt", &two_hunks(&lines))]);

    Session::open(dir, 150, 30)
}

#[test]
fn u_in_a_staged_diff_unstages_the_hunk_under_the_cursor_alone() {
    let mut session = two_staged_hunks();
    session.press("<enter><enter>");

    session.press("u");

    assert!(
        !session.shows("first rewritten") && session.shows("last rewritten"),
        "{}",
        session.dump()
    );
}
