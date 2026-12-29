use git2::{Oid, Repository};
use trunk_git::test_repo::{by, commit_beside, commit_files_as, delete_loose_object, head_commit};

pub(super) fn mia_then_leo(repo: &Repository) {
    let (mia, leo) = (by("Mia", 100), by("Leo", 200));
    commit_files_as(repo, &[("retry.ts", Some("a\nb\nc\n"))], &mia, "Retry");
    commit_files_as(repo, &[("retry.ts", Some("a\nB\nc\n"))], &leo, "Wait");
}

pub(super) fn commit_at(repo: &Repository, revision: &str) -> Oid {
    repo.revparse_single(revision).unwrap().id()
}

pub(super) fn lose_text(repo: &Repository, revision: &str, path: &str) {
    delete_loose_object(repo, commit_at(repo, &format!("{revision}:{path}")));
}

pub(super) fn merge_of_the_same_change(repo: &Repository) -> Oid {
    commit_files_as(repo, &[("retry.ts", Some("a\n"))], &by("Mia", 100), "Retry");
    let (base, ann) = (head_commit(repo), by("Ann", 300));
    let change = [("retry.ts", Some("b\n"))];
    commit_files_as(repo, &change, &by("Leo", 200), "Leo's");
    let first = head_commit(repo);
    let second = commit_beside(repo, &[base], &change, &ann, "Ann's");
    let merge = commit_beside(repo, &[first, second], &[], &ann, "Merge");
    repo.head().unwrap().set_target(merge, "merge").unwrap();

    second
}

pub(super) fn two_files(repo: &Repository) {
    let (mia, leo) = (by("Mia", 100), by("Leo", 200));
    let first = [("one.ts", Some("a\nb\n")), ("two.ts", Some("c\nd\n"))];
    let second = [("one.ts", Some("a\nB\n")), ("two.ts", Some("c\nD\n"))];

    commit_files_as(repo, &first, &mia, "First");
    commit_files_as(repo, &second, &leo, "Second");
}

pub(super) fn configure(repo: &Repository, name: &str, value: &str) {
    repo.config().unwrap().set_str(name, value).unwrap();
}
