use std::path::Path;

use crate::user_git::{UserGit, refusal};
use git2::Repository;
use tempfile::TempDir;
use trunk_git::tree_entry;

/// A blob-less partial clone of `source`, made by the user's git, which holds only the
/// blobs its checkout of HEAD needed.
pub(crate) fn blobless_clone(source: &Path) -> TempDir {
    let clone = tempfile::tempdir().unwrap();
    Repository::open(source)
        .unwrap()
        .config()
        .unwrap()
        .set_bool("uploadpack.allowFilter", true)
        .unwrap();
    let output = UserGit::in_dir(clone.path())
        .args(["clone", "-q", "--filter=blob:none"])
        .arg(format!("file://{}", source.display()))
        .arg(".")
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", refusal(&output));

    clone
}

/// The id of the blob named `<revision>:<path>` in the repository at `dir`, after
/// asserting the repository has not downloaded it.
#[must_use]
pub(crate) fn missing_blob(dir: &Path, name: &str) -> git2::Oid {
    let repo = Repository::open(dir).unwrap();
    let (revision, path) = name.split_once(':').unwrap();
    let tree = repo
        .revparse_single(revision)
        .unwrap()
        .peel_to_tree()
        .unwrap();
    let blob = tree_entry::at(&tree, Path::new(path))
        .unwrap()
        .unwrap()
        .id();
    assert!(!repo.odb().unwrap().exists(blob));

    blob
}
