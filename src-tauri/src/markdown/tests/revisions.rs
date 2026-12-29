mod renames;

use std::fs;

use trunk_git::blob_reader::test_repo::with_three_revs;
use trunk_git::rev_spec::RevSpec;
use trunk_git::test_repo::{commit_files, fixture, head_commit, stage, stage_move};
#[cfg(unix)]
use trunk_git::test_repo::{replace_with_a_link, stage_link};

use super::fixtures::{ChangedBlock, asking_in, assert_has, file_rows, kinds, words};
use crate::markdown::MarkdownDiffRequest;

const DOCUMENT: &str = "# Title\n\nfirst paragraph\n\nsecond paragraph\n";

#[test]
fn an_unstaged_diff_starts_from_the_staged_file() {
    let (_dir, repo, _) = with_three_revs();

    let rows = file_rows(&asking_in(
        &repo,
        "doc.md",
        RevSpec::Index,
        RevSpec::WorkingTree,
    ));

    let paragraph = ChangedBlock::only_one_in(&rows);
    assert_eq!(words(&paragraph.before), "staged");
    assert_eq!(words(&paragraph.after), "workdir");
}

#[test]
fn an_image_that_changed_between_two_commits_is_shown_on_both_sides() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("page.md", Some("# T\n\n![first](one.svg)\n"))]);
    let before = head_commit(&repo);
    commit_files(&repo, &[("page.md", Some("# T\n\n![second](two.svg)\n"))]);
    let after = head_commit(&repo);

    let rows = file_rows(&asking_in(
        &repo,
        "page.md",
        RevSpec::Commit { oid: before.into() },
        RevSpec::Commit { oid: after.into() },
    ));

    let image = ChangedBlock::only_one_in(&rows);
    assert_has(&image.before, "<img");
    assert_has(&image.before, "one.svg");
    assert_has(&image.after, "<img");
    assert_has(&image.after, "two.svg");
}

/// git records a link as the path it holds, so the file it points to is no part of the
/// change.
#[cfg(unix)]
#[test]
fn a_link_pointed_elsewhere_shows_both_targets() {
    let (_dir, repo) = fixture();
    commit_files(
        &repo,
        &[
            ("guide.md", Some("guide")),
            ("one.md", Some("first")),
            ("two.md", Some("second")),
        ],
    );
    stage_link(&repo, "guide.md", "one.md");
    replace_with_a_link(&repo, "guide.md", "two.md");

    let rows = file_rows(&asking_in(
        &repo,
        "guide.md",
        RevSpec::Index,
        RevSpec::WorkingTree,
    ));

    let target = ChangedBlock::only_one_in(&rows);
    assert_eq!(words(&target.before), "one.md");
    assert_eq!(words(&target.after), "two.md");
}

mod when_one_side_has_no_file {
    use super::*;

    #[test]
    fn a_file_missing_from_the_before_side_is_all_added() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("other.md", Some("x"))]);
        fs::write(dir.path().join("new.md"), DOCUMENT).unwrap();

        let rows = file_rows(&asking_in(
            &repo,
            "new.md",
            RevSpec::Head,
            RevSpec::WorkingTree,
        ));

        assert_eq!(kinds(&rows), "AAA");
    }

    #[test]
    fn a_file_missing_from_the_after_side_is_all_removed() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("other.md", Some("x"))]);
        fs::write(dir.path().join("new.md"), DOCUMENT).unwrap();

        let rows = file_rows(&asking_in(
            &repo,
            "new.md",
            RevSpec::WorkingTree,
            RevSpec::Head,
        ));

        assert_eq!(kinds(&rows), "RRR");
    }

    #[test]
    fn a_file_staged_before_the_first_commit_is_all_added() {
        let (_dir, repo) = fixture();
        stage(&repo, &[("new.md", DOCUMENT)]);

        let rows = file_rows(&asking_in(&repo, "new.md", RevSpec::Head, RevSpec::Index));

        assert_eq!(kinds(&rows), "AAA");
    }

    /// The before side of a root commit is empty. Reading HEAD in its place would find
    /// the file there.
    #[test]
    fn a_file_of_the_root_commit_is_all_added() {
        let (_dir, repo, _) = with_three_revs();

        let rows = file_rows(&asking_in(
            &repo,
            "doc.md",
            RevSpec::Empty,
            RevSpec::WorkingTree,
        ));

        assert_eq!(kinds(&rows), "A");
    }
}

mod when_the_file_was_renamed {
    use super::renames::asking_after_the_rename;
    use super::*;

    #[test]
    fn every_block_is_unchanged() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("old.md", Some(DOCUMENT))]);
        stage_move(&repo, "old.md", "new.md");

        let rows = file_rows(&asking_after_the_rename(&repo));

        assert_eq!(kinds(&rows), "UUU");
    }

    #[test]
    fn only_an_edited_block_changed() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("old.md", Some(DOCUMENT))]);
        stage_move(&repo, "old.md", "new.md");
        stage(
            &repo,
            &[("new.md", &DOCUMENT.replace("second", "edited second"))],
        );

        let rows = file_rows(&asking_after_the_rename(&repo));

        assert_eq!(kinds(&rows), "UUC");
    }

    #[test]
    fn a_rename_between_two_commits_reads_each_side_under_its_own_name() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("old.md", Some(DOCUMENT))]);
        let before = head_commit(&repo);
        commit_files(&repo, &[("old.md", None), ("new.md", Some(DOCUMENT))]);
        let after = head_commit(&repo);

        let rows = file_rows(&MarkdownDiffRequest {
            before_rev: RevSpec::Commit { oid: before.into() },
            after_rev: RevSpec::Commit { oid: after.into() },
            ..asking_after_the_rename(&repo)
        });

        assert_eq!(kinds(&rows), "UUU");
    }
}
