use std::path::Path;

use crate::user_git::{UserGit, refusal};
use git2::Repository;

/// A blob-less partial clone of `source` into `clone`, made by the user's git,
/// which holds only the blobs its checkout of HEAD needed.
///
/// # Panics
///
/// When `source` is not a repository or git refuses the clone.
pub(crate) fn blobless_clone(source: &Path, clone: &Path) {
    Repository::open(source)
        .unwrap()
        .config()
        .unwrap()
        .set_bool("uploadpack.allowFilter", true)
        .unwrap();
    let output = UserGit::in_dir(clone)
        .args(["clone", "-q", "--filter=blob:none"])
        .arg(format!("file://{}", source.display()))
        .arg(".")
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", refusal(&output));
}

/// The id of the blob `revision` of the repository at `dir` holds at `path`,
/// after asserting the repository has not downloaded it.
///
/// # Panics
///
/// When `revision` names no commit, the commit holds no `path`, or the
/// repository has downloaded its blob.
#[must_use]
pub(crate) fn missing_blob(dir: &Path, revision: &str, path: &str) -> git2::Oid {
    let repo = Repository::open(dir).unwrap();
    let blob = repo
        .revparse_single(revision)
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .tree()
        .unwrap()
        .get_path(Path::new(path))
        .unwrap()
        .id();
    assert!(!repo.odb().unwrap().exists(blob));
    blob
}
