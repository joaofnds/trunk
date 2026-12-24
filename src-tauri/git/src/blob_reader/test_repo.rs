use std::fs;
use std::path::Path;
use tempfile::TempDir;

/// # Panics
///
/// Never in practice: the name and email are valid literals.
#[must_use]
pub(crate) fn sig() -> git2::Signature<'static> {
    git2::Signature::new("Test", "test@example.com", &git2::Time::new(0, 0)).unwrap()
}

/// Repo with `doc.md` committed as "committed", staged as "staged", and left
/// as "workdir" in the working tree — so each rev returns a distinct value.
///
/// # Panics
///
/// When the temporary directory or any git write fails.
#[must_use]
pub fn with_three_revs() -> (TempDir, git2::Repository, git2::Oid) {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();

    fs::write(dir.path().join("doc.md"), b"committed").unwrap();
    let commit_oid = {
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("doc.md")).unwrap();
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let s = sig();
        repo.commit(Some("HEAD"), &s, &s, "initial", &tree, &[])
            .unwrap()
    };

    fs::write(dir.path().join("doc.md"), b"staged").unwrap();
    {
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("doc.md")).unwrap();
        index.write().unwrap();
    }

    fs::write(dir.path().join("doc.md"), b"workdir").unwrap();

    (dir, repo, commit_oid)
}
