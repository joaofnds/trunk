use super::*;
use crate::head;
use crate::test_repo::histories::one_commit;
use crate::test_repo::{commit_files, fixture, git};

#[test]
fn a_branch_names_the_commit_it_points_at() {
    let repository = one_commit();
    let head = head::commit_id(&repository.repo()).unwrap().unwrap();

    let named = commit_named(&repository.repo(), "main").unwrap();

    assert_eq!(named, head);
}

#[test]
fn an_annotated_tag_names_the_commit_it_is_on() {
    let repository = one_commit();
    git(repository.repo_path(), &["tag", "--message", "one", "v1"]);

    let named = commit_named(&repository.repo(), "v1").unwrap();

    assert_eq!(named, repository.id_of("main"));
}

#[test]
fn a_name_nothing_has_is_not_found() {
    let repository = one_commit();

    let refused = commit_named(&repository.repo(), "refs/heads/gone").unwrap_err();

    assert_eq!(refused.code, Code::GitNotFound);
}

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
