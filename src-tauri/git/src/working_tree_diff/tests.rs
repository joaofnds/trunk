mod emptied_files;

use git2::DiffOptions;

use super::{index_to_working_tree, tree_to_working_tree};
use emptied_files::{added_while_emptying, long_text, with_an_unstaged_file};

const FILE: &str = "rewritten.txt";

mod when_the_file_is_emptied_while_it_is_read {
    use super::*;

    #[test]
    fn the_unstaged_diff_shows_the_text_it_started_from() {
        let text = long_text();
        let (dir, repo) = with_an_unstaged_file(&text);
        let diff = index_to_working_tree(&repo, &mut DiffOptions::new()).unwrap();

        let added = added_while_emptying(&diff, &dir.path().join(FILE));

        assert_eq!(added, text);
    }

    #[test]
    fn the_diff_against_a_commit_shows_the_text_it_started_from() {
        let text = long_text();
        let (dir, repo) = with_an_unstaged_file(&text);
        let head = repo.head().unwrap().peel_to_tree().unwrap();
        let diff = tree_to_working_tree(&repo, Some(&head), &mut DiffOptions::new()).unwrap();

        let added = added_while_emptying(&diff, &dir.path().join(FILE));

        assert_eq!(added, text);
    }
}
