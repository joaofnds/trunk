use std::path::Path;

use git2::Repository;
use trunk_lib::merge_editor::{self, Draft, MergeReadPurpose, MergeSides};

use crate::common::conflicts::conflicted_file_txt;

#[test]
fn a_resolution_is_staged_there_alone() {
    let ctx = conflicted_file_txt();
    let linked = Repository::open(ctx.add_linked_worktree("linked", "feature")).unwrap();
    start_merging_main(&linked);

    resolve(&linked, "linked resolution");

    let mut index = linked.index().unwrap();
    index.read(true).unwrap();
    let entry = index.get_path(Path::new("file.txt"), 0).unwrap();
    assert_eq!(
        linked.find_blob(entry.id).unwrap().content(),
        b"linked resolution"
    );
    assert!(ctx.repo().index().unwrap().has_conflicts());
}

fn start_merging_main(repo: &Repository) {
    let main = repo.find_reference("refs/heads/main").unwrap();
    let main = repo.reference_to_annotated_commit(&main).unwrap();

    repo.merge(&[&main], None, None).unwrap();
}

fn resolve(repo: &Repository, text: &str) {
    let revision = MergeSides::read(repo, "file.txt", MergeReadPurpose::Editor)
        .unwrap()
        .revision;
    let draft = Draft {
        text,
        revision: &revision,
    };

    merge_editor::save(repo, "file.txt", draft).unwrap();
}
