use git2::Repository;

use super::build_ref_map;
use crate::graph_layout::{RefLabel, RefType};
use crate::head;
use crate::stash;
use crate::test_repo::{by, commit_files, fixture, head_commit, stage};

const LOSSY: &str = "caf\u{FFFD}";

/// Writes branches whose names hold a byte that is not UTF-8 straight into
/// `packed-refs`, at HEAD's commit, since neither git2's API nor a macOS file name
/// accepts one.
fn pack_branches_not_utf8(repo: &Repository, names: &[&[u8]]) {
    let tip = head_commit(repo);
    let mut lines = Vec::new();
    for name in names {
        lines.extend_from_slice(format!("{tip} ").as_bytes());
        lines.extend_from_slice(name);
        lines.push(b'\n');
    }
    std::fs::write(repo.path().join("packed-refs"), lines).unwrap();
}

fn labels(repo: &mut Repository) -> Vec<RefLabel> {
    let stashes = stash::list(repo).unwrap();
    let head = head::reference(repo).unwrap();

    build_ref_map(repo, head.as_ref(), &stashes)
        .unwrap()
        .into_values()
        .flatten()
        .collect()
}

fn heads(labels: &[RefLabel]) -> Vec<&str> {
    labels
        .iter()
        .filter(|label| label.is_head)
        .map(|label| label.name.as_str())
        .collect()
}

#[test]
fn marks_the_checked_out_branch_apart_from_another_at_its_commit() {
    let (_directory, mut repo) = fixture();
    repo.set_head("refs/heads/main").unwrap();
    commit_files(&repo, &[("a", Some("1\n"))]);
    let commit = repo.head().unwrap().peel_to_commit().unwrap();
    repo.branch("beside", &commit, false).unwrap();
    drop(commit);

    let labels = labels(&mut repo);

    assert_eq!(labels.len(), 2);
    assert_eq!(heads(&labels), ["refs/heads/main"]);
}

#[test]
fn labels_a_stash_with_its_message() {
    let (_directory, mut repo) = fixture();
    repo.set_head("refs/heads/main").unwrap();
    commit_files(&repo, &[("a", Some("1\n"))]);
    stage(&repo, &[("a", "2\n")]);
    repo.stash_save(&by("T", 0), "half done", None).unwrap();

    let labels = labels(&mut repo);

    let stashes: Vec<&str> = labels
        .iter()
        .filter(|label| matches!(label.ref_type, RefType::Stash))
        .map(|label| label.name.as_str())
        .collect();
    assert_eq!(stashes, ["On main: half done"]);
}

mod when_a_branch_name_is_not_utf8 {
    use super::*;

    #[test]
    fn names_it_with_the_bad_bytes_replaced() {
        let (_directory, mut repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        pack_branches_not_utf8(&repo, &[b"refs/heads/caf\xe9"]);

        let labels = labels(&mut repo);

        let lossy = labels.iter().find(|label| label.short_name == LOSSY);
        assert_eq!(lossy.unwrap().name, format!("refs/heads/{LOSSY}"));
    }

    #[test]
    fn marks_it_as_head_where_it_is_checked_out() {
        let (_directory, mut repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        pack_branches_not_utf8(&repo, &[b"refs/heads/caf\xe9"]);
        std::fs::write(repo.path().join("HEAD"), b"ref: refs/heads/caf\xe9\n").unwrap();

        let labels = labels(&mut repo);

        assert_eq!(heads(&labels), [format!("refs/heads/{LOSSY}")]);
    }

    #[test]
    fn tells_it_apart_from_one_that_differs_only_in_the_bad_bytes() {
        let (_directory, mut repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        pack_branches_not_utf8(&repo, &[b"refs/heads/caf\xe8", b"refs/heads/caf\xe9"]);
        std::fs::write(repo.path().join("HEAD"), b"ref: refs/heads/caf\xe9\n").unwrap();

        let labels = labels(&mut repo);

        assert_eq!(heads(&labels).len(), 1);
    }
}
