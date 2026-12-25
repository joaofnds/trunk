use super::*;
use git2::{Oid, Repository};
use std::ops::RangeInclusive;
use trunk_git::error::Code;
use trunk_git::history_start::HistoryStart;
use trunk_git::line_origin::OriginOptions;
use trunk_git::shown_file::ShownFile;
use trunk_git::test_repo::{
    by, commit_files_as, fixture, head_commit, merging_into_a_rename, stage, stage_move,
};

fn query(shown: ShownFile, path: &str, lines: RangeInclusive<u32>) -> ShownLines {
    ShownLines {
        shown,
        path: path.to_owned(),
        lines: lines.try_into().unwrap(),
        shown_id: None,
        origin: OriginOptions {
            ignore_whitespace: false,
        },
    }
}

fn pressed(dir: &Path, query: &ShownLines) -> (Vec<ShownStep>, Vec<ShownStart>) {
    match press_of(dir, query).unwrap() {
        HistoryPress::Pressed { steps, starts, .. } => (steps, starts),
        HistoryPress::Refused { reason } => panic!("refused: {reason:?}"),
    }
}

fn changes(steps: &[ShownStep]) -> Vec<UncommittedChange> {
    steps.iter().map(|step| step.change).collect()
}

fn start(commit: Oid, path: &str, lines: Option<RangeInclusive<u32>>) -> ShownStart {
    ShownStart::from(PressStart {
        start: HistoryStart::new(commit, path),
        lines: lines.map(|lines| lines.try_into().unwrap()),
    })
}

fn committed(repo: &Repository, text: &str) -> Oid {
    commit_files_as(repo, &[("a.txt", Some(text))], &by("Mia", 100), "One");
    head_commit(repo)
}

fn write(dir: &Path, path: &str, text: &str) {
    std::fs::write(dir.join(path), text).unwrap();
}

#[test]
fn follows_a_commits_lines_from_that_commit() {
    let (dir, repo) = fixture();
    let head = committed(&repo, "a\nb\nc\n");

    let (steps, starts) = pressed(dir.path(), &query(ShownFile::Head, "a.txt", 2..=3));

    assert_eq!(changes(&steps), []);
    assert_eq!(starts, [start(head, "a.txt", Some(2..=3))]);
}

#[test]
fn lists_an_unstaged_line_and_offers_the_file_it_was_typed_into() {
    let (dir, repo) = fixture();
    let head = committed(&repo, "a\nb\n");
    write(dir.path(), "a.txt", "a\nnew\nb\n");

    let (steps, starts) = pressed(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 2..=2));

    assert_eq!(changes(&steps), [UncommittedChange::Unstaged]);
    assert_eq!(starts, [start(head, "a.txt", None)]);
}

#[test]
fn lists_both_changes_of_a_staged_line_the_working_tree_changed_back() {
    let (dir, repo) = fixture();
    let head = committed(&repo, "a\nb\n");
    stage(&repo, &[("a.txt", "a\nX\n")]);
    write(dir.path(), "a.txt", "a\nb\n");

    let (steps, starts) = pressed(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 2..=2));

    assert_eq!(
        changes(&steps),
        [UncommittedChange::Unstaged, UncommittedChange::Staged]
    );
    assert_eq!(starts, [start(head, "a.txt", Some(2..=2))]);
}

#[test]
fn lists_both_changes_of_a_line_unstaged_removed_and_typed_back() {
    let (dir, repo) = fixture();
    let head = committed(&repo, "a\nb\nc\n");
    stage(&repo, &[("a.txt", "a\nc\n")]);
    write(dir.path(), "a.txt", "a\nb\nc\n");

    let (steps, starts) = pressed(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 2..=2));

    assert_eq!(
        changes(&steps),
        [UncommittedChange::Unstaged, UncommittedChange::Staged]
    );
    assert_eq!(starts, [start(head, "a.txt", Some(2..=2))]);
}

#[test]
fn lists_a_deletion_inside_the_selection_and_follows_the_deleted_line() {
    let (dir, repo) = fixture();
    let head = committed(&repo, "a\nb\nc\n");
    write(dir.path(), "a.txt", "a\nc\n");

    let (steps, starts) = pressed(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 1..=2));

    assert_eq!(changes(&steps), [UncommittedChange::Unstaged]);
    assert_eq!(starts, [start(head, "a.txt", Some(1..=3))]);
}

#[test]
fn follows_a_stashed_line_from_the_stashs_base() {
    let (dir, mut repo) = fixture();
    let base = committed(&repo, "a\nb\n");
    write(dir.path(), "a.txt", "a\nmine\n");
    let stash = repo.stash_save(&by("Mia", 300), "wip", None).unwrap();

    let (steps, starts) = pressed(dir.path(), &query(ShownFile::Stash(stash), "a.txt", 1..=2));

    assert_eq!(changes(&steps), [UncommittedChange::Stashed]);
    assert_eq!(starts, [start(base, "a.txt", Some(1..=2))]);
}

#[test]
fn follows_a_reviews_kept_line_from_the_snapshots_parent() {
    let (dir, repo) = fixture();
    let parent = committed(&repo, "a\n");
    commit_files_as(
        &repo,
        &[("a.txt", Some("a\nkept\n"))],
        &by("Trunk", 200),
        "Snapshot",
    );
    let snapshot = head_commit(&repo);

    let (steps, starts) = pressed(
        dir.path(),
        &query(ShownFile::Snapshot(snapshot), "a.txt", 2..=2),
    );

    assert_eq!(changes(&steps), [UncommittedChange::KeptByReview]);
    assert_eq!(starts, [start(parent, "a.txt", None)]);
}

#[test]
fn follows_a_line_across_a_staged_rename() {
    let (dir, repo) = fixture();
    commit_files_as(
        &repo,
        &[("old.txt", Some("1\n2\n3\n4\n5\n"))],
        &by("Mia", 100),
        "One",
    );
    let head = head_commit(&repo);
    stage_move(&repo, "old.txt", "new.txt");

    let (steps, starts) = pressed(dir.path(), &query(ShownFile::Index, "new.txt", 3..=3));

    assert_eq!(changes(&steps), []);
    assert_eq!(starts, [start(head, "old.txt", Some(3..=3))]);
}

#[test]
fn follows_a_merged_in_line_from_the_merged_commit_at_its_own_path() {
    let (dir, repo) = fixture();
    let (_ours, theirs) = merging_into_a_rename(&repo);

    let (steps, starts) = pressed(dir.path(), &query(ShownFile::Index, "g", 5..=5));

    assert_eq!(changes(&steps), []);
    assert_eq!(starts, [start(theirs, "f", Some(5..=5))]);
}

#[test]
fn follows_each_side_of_a_merge_from_its_own_path() {
    let (dir, repo) = fixture();
    let (ours, theirs) = merging_into_a_rename(&repo);

    let (_steps, starts) = pressed(dir.path(), &query(ShownFile::Index, "g", 4..=5));

    assert_eq!(
        starts,
        [
            start(ours, "g", Some(4..=4)),
            start(theirs, "f", Some(5..=5))
        ]
    );
}

#[test]
fn says_why_a_binary_file_has_no_lines_to_follow() {
    let (dir, repo) = fixture();
    committed(&repo, "a\0b\n");

    assert_eq!(
        press_of(dir.path(), &query(ShownFile::Head, "a.txt", 1..=1)).unwrap(),
        HistoryPress::Refused {
            reason: Refusal::Binary
        }
    );
}

#[test]
fn refuses_a_press_on_a_version_the_view_did_not_draw() {
    let (dir, repo) = fixture();
    committed(&repo, "a\n");
    let mut query = query(ShownFile::Head, "a.txt", 1..=1);
    query.shown_id = Some(Oid::ZERO_SHA1.into());

    assert_eq!(
        press_of(dir.path(), &query).unwrap_err().code,
        Code::VersionChanged
    );
}

#[test]
fn refuses_lines_past_the_end_of_the_file() {
    let (dir, repo) = fixture();
    committed(&repo, "a\n");

    let error = press_of(dir.path(), &query(ShownFile::Head, "a.txt", 1..=2)).unwrap_err();

    assert_eq!(error.code, Code::VersionChanged);
}

#[test]
fn serializes_steps_and_starts_for_the_view() {
    let (dir, repo) = fixture();
    let head = committed(&repo, "a\nb\n");
    write(dir.path(), "a.txt", "a\nnew\nb\n");

    let press = press_of(dir.path(), &query(ShownFile::WorkingTree, "a.txt", 2..=2)).unwrap();

    assert_eq!(
        serde_json::to_value(&press).unwrap(),
        serde_json::json!({
            "status": "pressed",
            "steps": [{ "change": "unstaged" }],
            "starts": [{
                "commit": head.to_string(),
                "path": "a.txt",
                "lines": null,
            }],
        })
    );
}

#[test]
fn serializes_the_block_a_start_follows_as_a_span() {
    let (dir, repo) = fixture();
    let head = committed(&repo, "a\nb\nc\n");

    let press = press_of(dir.path(), &query(ShownFile::Head, "a.txt", 2..=3)).unwrap();

    assert_eq!(
        serde_json::to_value(&press).unwrap(),
        serde_json::json!({
            "status": "pressed",
            "steps": [],
            "starts": [{
                "commit": head.to_string(),
                "path": "a.txt",
                "lines": { "first": 2, "last": 3 },
            }],
        })
    );
}
