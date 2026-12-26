mod files;
mod pairings;
mod trees;

use git2::Delta;

use super::{Sides, paired_diff};
use crate::diff::DiffRequestOptions;
use crate::test_repo::fixture;
use files::{directory, edited, file, link, text};
use pairings::{all_renamed, changed, changes, listed, renamed};
use trees::{index_of, tree_of};

/// Past the number of files Trunk pairs by comparing every one with every other.
const MANY: usize = 120;

#[test]
fn pairs_a_moved_file_with_the_path_it_had() {
    let (_dir, repo) = fixture();

    let changes = changes(&repo, &[file("old", text("a"))], &[file("new", text("a"))]);

    assert_eq!(changes, [renamed("old", "new")]);
}

mod when_a_directory_of_many_files_moves {
    use super::*;

    #[test]
    fn pairs_every_file() {
        let (_dir, repo) = fixture();

        let changes = changes(&repo, &directory("old", MANY), &directory("new", MANY));

        assert_eq!(changes, all_renamed("old", "new", MANY));
    }

    #[test]
    fn pairs_every_file_past_gits_limit_on_comparisons() {
        let (_dir, repo) = fixture();
        repo.config()
            .unwrap()
            .set_i32("diff.renameLimit", 10)
            .unwrap();

        let changes = changes(
            &repo,
            &directory("old", MANY),
            &edited(directory("new", MANY)),
        );

        assert_eq!(changes, all_renamed("old", "new", MANY));
    }

    #[test]
    fn leaves_a_deleted_file_like_a_moved_one_deleted() {
        let (_dir, repo) = fixture();
        let mut old = directory("old", MANY);
        old.push(file("like", format!("{}and its own end\n", text("0"))));

        let changes = changes(&repo, &old, &directory("new", MANY));

        let mut expected = vec![changed(Delta::Deleted, "like")];
        expected.extend(all_renamed("old", "new", MANY));
        assert_eq!(changes, expected);
    }

    #[test]
    fn pairs_a_file_that_was_renamed_and_edited_too() {
        let (_dir, repo) = fixture();
        let mut old = directory("old", MANY);
        old.push(file("before", text("own")));
        let mut new = directory("new", MANY);
        new.push(file("after", format!("{}edited\n", text("own"))));

        let changes = changes(&repo, &old, &new);

        let mut expected = vec![renamed("before", "after")];
        expected.extend(all_renamed("old", "new", MANY));
        assert_eq!(changes, expected);
    }

    #[test]
    fn keeps_the_files_edited_added_and_deleted_beside_it() {
        let (_dir, repo) = fixture();
        let mut old = directory("old", MANY);
        old.extend([file("edited", "1\n"), file("gone", text("gone"))]);
        let mut new = directory("new", MANY);
        new.extend([file("edited", "2\n"), file("fresh", text("fresh"))]);

        let changes = changes(&repo, &old, &new);

        let mut expected = vec![
            changed(Delta::Modified, "edited"),
            changed(Delta::Added, "fresh"),
            changed(Delta::Deleted, "gone"),
        ];
        expected.extend(all_renamed("old", "new", MANY));
        assert_eq!(changes, expected);
    }

    #[test]
    fn pairs_a_file_whose_old_path_became_a_link() {
        let (_dir, repo) = fixture();
        let mut old = directory("old", MANY);
        old.push(file("a", text("own")));
        let mut new = directory("new", MANY);
        new.extend([link("a", "b"), file("b", text("own"))]);

        let changes = changes(&repo, &old, &new);

        let mut expected = vec![changed(Delta::Added, "a"), renamed("a", "b")];
        expected.extend(all_renamed("old", "new", MANY));
        assert_eq!(changes, expected);
    }

    #[test]
    fn pairs_a_file_moved_into_a_directory_named_as_a_deleted_file() {
        let (_dir, repo) = fixture();
        let mut old = directory("old", MANY);
        old.extend([file("a", text("gone")), file("b", text("own"))]);
        let mut new = directory("new", MANY);
        new.push(file("a/b", text("own")));

        let changes = changes(&repo, &old, &new);

        let mut expected = vec![changed(Delta::Deleted, "a"), renamed("b", "a/b")];
        expected.extend(all_renamed("old", "new", MANY));
        assert_eq!(changes, expected);
    }

    #[test]
    fn counts_only_the_lines_edited() {
        let (_dir, repo) = fixture();
        let (old, new) = (
            tree_of(&repo, &directory("old", MANY)),
            tree_of(&repo, &edited(directory("new", MANY))),
        );
        let sides = Sides::Trees {
            old: Some(&old),
            new: Some(&new),
        };

        let stats = paired_diff(&repo, sides, &DiffRequestOptions::default())
            .unwrap()
            .stats()
            .unwrap();

        assert_eq!((stats.insertions(), stats.deletions()), (MANY, 0));
    }

    #[test]
    fn pairs_every_file_the_index_moved() {
        let (_dir, repo) = fixture();
        let head = tree_of(&repo, &directory("old", MANY));
        let index = index_of(&repo, &directory("new", MANY));
        let sides = Sides::Index {
            head: Some(&head),
            index: &index,
        };

        let diff = paired_diff(&repo, sides, &DiffRequestOptions::default()).unwrap();

        assert_eq!(listed(&diff), all_renamed("old", "new", MANY));
    }
}

#[test]
fn compares_no_unlike_named_files_past_gits_limit_on_comparisons() {
    let (_dir, repo) = fixture();
    repo.config()
        .unwrap()
        .set_i32("diff.renameLimit", 10)
        .unwrap();
    let mut old = directory("old", MANY);
    for file in &mut old {
        file.path.push_str(".before");
    }
    let mut new = edited(directory("new", MANY));
    for file in &mut new {
        file.path.push_str(".after");
    }

    let changes = changes(&repo, &old, &new);

    assert!(changes.iter().all(|(delta, ..)| *delta != Delta::Renamed));
}
