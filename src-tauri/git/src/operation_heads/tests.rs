use super::*;
use crate::error::Code;
use crate::test_repo::{commit_files, fixture, head_commit, keep_git_files};
#[cfg(unix)]
use crate::test_repo::{give_next_reader, make_unsized};

#[test]
fn an_octopus_merge_names_every_commit_it_merges() {
    let (_dir, repo) = fixture();
    let (one, two) = (CommitId::repeating('1'), CommitId::repeating('2'));
    keep_git_files(&repo, &[("MERGE_HEAD", &format!("{one}\n{two}\n"))]);

    assert_eq!(merge_heads(&repo).unwrap(), [one, two]);
}

#[test]
fn a_repository_that_is_not_merging_names_none() {
    let (_dir, repo) = fixture();

    assert_eq!(merge_heads(&repo).unwrap(), []);
}

#[cfg(unix)]
#[test]
fn the_merge_record_is_read_no_further_than_the_size_it_reports() {
    let (_dir, repo) = fixture();
    let record = repo.path().join("MERGE_HEAD");
    make_unsized(&record);

    let reader = give_next_reader(&record, "past the reported size\n");
    let heads = merge_heads(&repo);
    reader.join().unwrap();

    assert_eq!(heads.unwrap(), []);
}

#[test]
fn part_of_an_id_is_not_a_commit_being_merged() {
    let (_dir, repo) = fixture();
    keep_git_files(&repo, &[("MERGE_HEAD", "abc1234\n")]);

    assert_eq!(merge_heads(&repo).unwrap_err().code, Code::InvalidOid);
}

#[test]
fn the_commit_a_head_records_comes_back() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("a\n"))]);
    let picked = head_commit(&repo);
    keep_git_files(&repo, &[("CHERRY_PICK_HEAD", &format!("{picked}\n"))]);

    let commit = recorded(&repo, "CHERRY_PICK_HEAD").unwrap();

    assert_eq!(commit.map(|commit| commit.id()), Some(picked));
}

#[test]
fn a_head_git_did_not_write_records_none() {
    let (_dir, repo) = fixture();

    assert!(recorded(&repo, "CHERRY_PICK_HEAD").unwrap().is_none());
}

#[test]
fn a_head_that_will_not_read_is_never_taken_for_none() {
    let (_dir, repo) = fixture();
    keep_git_files(&repo, &[("CHERRY_PICK_HEAD", "not an id\n")]);

    assert!(recorded(&repo, "CHERRY_PICK_HEAD").is_err());
}
