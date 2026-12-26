use git2::build::CheckoutBuilder;
use git2::{Oid, Repository};

use crate::graph::tests::history::signature;
use crate::test_repo::{commit_beside, commit_files_as};

pub(super) fn commit_on(repo: &Repository, message: &str, parents: &[Oid]) -> Oid {
    commit_beside(repo, parents, &[], &signature(9_000_000), message)
}

pub(super) fn on_main_with_a_file(repo: &Repository) {
    repo.set_head("refs/heads/main").unwrap();
    repo.checkout_head(Some(CheckoutBuilder::new().force()))
        .unwrap();
    let work = [("work.txt", Some("work"))];
    commit_files_as(repo, &work, &signature(9_000_000), "add work");
}

pub(super) fn stash_an_edit(repo: &mut Repository) {
    let workdir = repo.workdir().unwrap().to_owned();
    std::fs::write(workdir.join("work.txt"), "edited").unwrap();
    repo.stash_save(&signature(9_000_100), "an edit", None)
        .unwrap();
}
