use std::path::Path;

use git2::{ObjectType, Oid, Repository};

use super::TRACKED;
use crate::line_origin::Refusal;
use crate::test_repo::{commit_files, fixture, git};
use crate::working_text::cleaned;
use crate::working_tree_diff::index_to_working_tree;

pub(super) fn configure(repo: &Repository, attributes: &str) {
    let mut config = repo.config().unwrap();
    config.set_bool("core.autocrlf", false).unwrap();
    std::fs::write(repo.workdir().unwrap().join(".gitattributes"), attributes).unwrap();
}

pub(super) fn git_stored_id(dir: &Path, path: &str) -> Oid {
    Oid::from_str(&git(dir, &["hash-object", "--", path])).unwrap()
}

pub(super) fn cleaned_id(repo: &Repository, path: &str, raw: &[u8]) -> Oid {
    std::fs::write(repo.workdir().unwrap().join(path), raw).unwrap();
    let text = cleaned(repo, path, raw).unwrap().unwrap();
    Oid::hash_object(ObjectType::Blob, &text).unwrap()
}

/// The id libgit2's working-tree diff reports for `path`, which it fills in only
/// once the patch loads the file, as the views' patches do.
pub(super) fn diff_id(repo: &Repository, path: &str) -> Oid {
    let diff = index_to_working_tree(repo, &mut git2::DiffOptions::new()).unwrap();
    let delta = diff
        .deltas()
        .position(|delta| delta.new_file().path() == Some(Path::new(path)))
        .unwrap();
    let drawn = git2::Patch::from_diff(&diff, delta).unwrap().unwrap();
    drawn.delta().new_file().id()
}

pub(super) fn assert_git_stores(attributes: &str, raw: &[u8]) {
    let (dir, repo) = fixture();
    configure(&repo, attributes);
    commit_files(&repo, &[("f", Some(TRACKED))]);

    let id = cleaned_id(&repo, "f", raw);

    let context = format!("{attributes:?} over {raw:?}");
    assert_eq!(id, git_stored_id(dir.path(), "f"), "{context}");
    assert_eq!(id, diff_id(&repo, "f"), "{context}");
}

pub(super) fn refusal(attributes: &str, raw: &[u8]) -> Option<Refusal> {
    let (_dir, repo) = fixture();
    configure(&repo, attributes);
    std::fs::write(repo.workdir().unwrap().join("f"), raw).unwrap();
    cleaned(&repo, "f", raw).unwrap().err()
}
