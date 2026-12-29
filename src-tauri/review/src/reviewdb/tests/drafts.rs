use trunk_git::commit_id::CommitId;

use crate::anchor::{FileLines, Side, Source};
use crate::reviewdb::drafts::Draft;
use crate::reviewdb::statements::Statements;
use crate::reviewdb::tests::fixtures::comments::draft;
use crate::target::Target;
use crate::test_review::{Comment, ReviewRepo, lines_of};

#[test]
fn a_draft_opens_no_review() {
    let repo = ReviewRepo::empty();

    repo.autosave(&draft("half typed"));

    assert!(repo.reviews().is_empty());
}

#[test]
fn a_draft_survives_a_restart() {
    let repo = ReviewRepo::empty();
    let typed = draft("half typed");
    repo.autosave(&typed);

    assert_eq!(repo.reopened().draft(), Some(typed));
}

#[test]
fn a_draft_on_a_whole_file_stays_about_the_whole_file() {
    let repo = ReviewRepo::empty();
    let typed = Draft {
        whole_file: true,
        ..draft("split this file")
    };

    repo.autosave(&typed);

    assert_eq!(repo.draft(), Some(typed));
}

#[test]
fn a_draft_on_a_commit_keeps_that_commit() {
    let repo = ReviewRepo::empty();
    let typed = Draft {
        commit_oid: Some(CommitId::repeating('a')),
        ..draft("on a commit")
    };

    repo.autosave(&typed);

    assert_eq!(repo.draft(), Some(typed));
}

#[test]
fn a_later_draft_takes_the_place_of_the_one_before() {
    let repo = ReviewRepo::empty();
    repo.autosave(&draft("half typed"));
    let elsewhere = Draft {
        text: "split this file".to_owned(),
        commit_oid: Some(CommitId::repeating('a')),
        lines: FileLines {
            source: Source::FullFile,
            side: Side::Old,
            ..lines_of("a.txt", 1..=2)
        },
        whole_file: true,
    };

    repo.autosave(&elsewhere);

    assert_eq!(repo.draft(), Some(elsewhere));
}

/// A Trunk from before drafts could be on no commit reads this column as text.
#[test]
fn a_draft_on_no_commit_stores_something_for_the_commit() {
    let repo = ReviewRepo::empty();

    repo.autosave(&draft("not committed"));

    let is_missing: bool = repo
        .store
        .read(|connection| {
            connection.one("SELECT commit_oid IS NULL FROM drafts", [], |row| {
                row.get(0)
            })
        })
        .unwrap();
    assert!(!is_missing);
}

#[test]
fn a_comment_takes_the_place_of_its_draft() {
    let repo = ReviewRepo::empty();
    repo.autosave(&draft("half typed"));

    repo.comment("finished");

    assert_eq!(repo.draft(), None);
}

#[test]
fn a_discarded_draft_is_gone() {
    let repo = ReviewRepo::empty();
    repo.autosave(&draft("never sent"));

    repo.discard_draft();

    assert_eq!(repo.draft(), None);
}

#[test]
fn a_note_on_a_commit_leaves_the_draft_on_a_line() {
    let repo = ReviewRepo::empty();
    let typed = draft("half typed");
    repo.autosave(&typed);
    let note = Comment::saying("a note").on(Target::Commit(CommitId::repeating('d')));

    repo.submit(note, 1_000);

    assert_eq!(repo.draft(), Some(typed));
}
