mod cleaning;
#[cfg(unix)]
mod links;
mod naming;
mod part_of_a_file;
mod refusals;
mod unstagings;
mod with_converted_line_endings;

use crate::status::{Change, working_tree};
use crate::test_repo::{commit_files, file, fixture, stage};
use unstagings::unstage_after;

#[test]
fn stashing_keeps_a_file_another_git_staged_meanwhile() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n")), ("b", Some("1\n"))]);
    stage(&repo, &[("a", "2\n")]);

    unstage_after(&repo, |other| stage(other, &[("b", "2\n")]));

    assert_eq!(
        working_tree(&repo).unwrap().staged,
        [file("b", Change::Modified)]
    );
}

#[test]
fn stashing_keeps_a_stashed_file_another_git_staged_again_meanwhile() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    stage(&repo, &[("a", "2\n")]);

    unstage_after(&repo, |other| stage(other, &[("a", "3\n")]));

    assert_eq!(
        working_tree(&repo).unwrap().staged,
        [file("a", Change::Modified)]
    );
}
