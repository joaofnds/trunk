use super::*;
use crate::head;
use crate::test_repo::{commit_files, fixture};

#[test]
fn a_shortened_id_names_the_commit_it_begins() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("a\n"))]);
    let commit = head::commit_id(&repo).unwrap().unwrap();
    let short = commit.short();

    let resolved = commit_hashes(&repo, std::slice::from_ref(&short)).unwrap();

    assert_eq!(resolved, HashMap::from([(short, commit)]));
}

#[test]
fn an_id_that_names_a_file_is_left_out() {
    let (_dir, repo) = fixture();
    let file = repo.blob(b"a\n").unwrap().to_string();

    let resolved = commit_hashes(&repo, &[file]).unwrap();

    assert_eq!(resolved, HashMap::new());
}

#[test]
fn an_id_too_short_to_look_up_is_left_out() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("a\n"))]);
    let commit = head::commit_id(&repo).unwrap().unwrap().to_string();

    let resolved = commit_hashes(&repo, &[commit[..3].to_owned()]).unwrap();

    assert_eq!(resolved, HashMap::new());
}

#[test]
fn more_ids_than_one_request_may_hold_are_refused() {
    let (_dir, repo) = fixture();

    let refused = commit_hashes(&repo, &vec!["abcdef0".to_owned(); MAX_HASHES + 1]).unwrap_err();

    assert_eq!(refused.code, Code::TooManyHashes);
}
