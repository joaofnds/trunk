mod ref_labels;

use crate::graph_layout::RefType;
use crate::test_repo::{by, commit_files, fixture, head_commit, pack_refs, stage};
use ref_labels::{heads, labels};

const LOSSY: &str = "caf\u{FFFD}";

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

mod when_no_branch_is_checked_out {
    use super::*;

    #[test]
    fn labels_the_commit_head_is_on_beside_the_branch_there() {
        let (_directory, mut repo) = fixture();
        repo.set_head("refs/heads/main").unwrap();
        commit_files(&repo, &[("a", Some("1\n"))]);
        repo.set_head_detached(head_commit(&repo)).unwrap();

        let labels = labels(&mut repo);

        assert_eq!(labels.len(), 2);
        assert_eq!(heads(&labels), ["HEAD"]);
    }

    #[test]
    fn labels_the_commit_of_another_ref_that_head_names() {
        let (_directory, mut repo) = fixture();
        repo.set_head("refs/heads/main").unwrap();
        commit_files(&repo, &[("a", Some("1\n"))]);
        repo.reference("refs/review/one", head_commit(&repo), false, "")
            .unwrap();
        repo.reference_symbolic("HEAD", "refs/review/one", true, "")
            .unwrap();

        let labels = labels(&mut repo);

        assert_eq!(heads(&labels), ["HEAD"]);
    }
}

mod when_a_branch_name_is_not_utf8 {
    use super::*;

    #[test]
    fn names_it_with_the_bad_bytes_replaced() {
        let (_directory, mut repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        pack_refs(&repo, &[b"refs/heads/caf\xe9"], head_commit(&repo));

        let labels = labels(&mut repo);

        let lossy = labels.iter().find(|label| label.short_name == LOSSY);
        assert_eq!(lossy.unwrap().name, format!("refs/heads/{LOSSY}"));
    }

    #[test]
    fn marks_it_as_head_where_it_is_checked_out() {
        let (_directory, mut repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        pack_refs(&repo, &[b"refs/heads/caf\xe9"], head_commit(&repo));
        std::fs::write(repo.path().join("HEAD"), b"ref: refs/heads/caf\xe9\n").unwrap();

        let labels = labels(&mut repo);

        assert_eq!(heads(&labels), [format!("refs/heads/{LOSSY}")]);
    }

    #[test]
    fn tells_it_apart_from_one_that_differs_only_in_the_bad_bytes() {
        let (_directory, mut repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        pack_refs(
            &repo,
            &[b"refs/heads/caf\xe8", b"refs/heads/caf\xe9"],
            head_commit(&repo),
        );
        std::fs::write(repo.path().join("HEAD"), b"ref: refs/heads/caf\xe9\n").unwrap();

        let labels = labels(&mut repo);

        assert_eq!(heads(&labels).len(), 1);
    }
}
