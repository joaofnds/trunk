use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use crate::reported_size::read_reported_size;

/// What was last read from one repository, for as long as its graft files stay as they
/// were.
///
/// libgit2 reads those files once, as a handle opens, and parses every commit under them
/// after. So `recall` comes first, the commits are parsed through a handle opened after
/// it, and `keep` takes what they said only when the files still read the same.
pub(crate) struct GraftMemo<T>(Mutex<Option<Arc<Kept<T>>>>);

struct Kept<T> {
    grafts: Grafts,
    read: T,
}

pub(crate) struct Recalled<T> {
    /// `None` when a graft file would not read, which leaves nothing to compare with what
    /// is kept.
    grafts: Option<Grafts>,
    kept: Option<Arc<Kept<T>>>,
}

impl<T> Recalled<T> {
    pub(crate) fn read(&self) -> Option<&T> {
        self.kept.as_ref().map(|kept| &kept.read)
    }
}

impl<T> GraftMemo<T> {
    pub(crate) fn recall(&self, repo: &git2::Repository) -> Recalled<T> {
        let grafts = Grafts::read(repo).ok();
        let kept = self
            .0
            .lock()
            // What is kept is replaced whole, so a panic cannot leave it torn.
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .filter(|kept| Some(&kept.grafts) == grafts.as_ref());

        Recalled { grafts, kept }
    }

    pub(crate) fn keep(&self, repo: &git2::Repository, recalled: Recalled<T>, read: T) {
        let Some(grafts) = recalled.grafts else {
            return;
        };

        if Grafts::read(repo).ok().as_ref() != Some(&grafts) {
            return;
        }

        // The guard is a temporary, so what this replaces is freed after the lock is
        // released rather than under it.
        let replaced = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .replace(Arc::new(Kept { grafts, read }));
        drop(replaced);
    }
}

impl<T> Default for GraftMemo<T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<T> std::fmt::Debug for GraftMemo<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraftMemo").finish_non_exhaustive()
    }
}

/// The graft files a history was read under. libgit2 rewrites a commit's parents from
/// `info/grafts` and `shallow`, so once either changes, nothing read before it can be
/// trusted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Grafts {
    info_grafts: Option<Vec<u8>>,
    shallow: Option<Vec<u8>>,
}

impl Grafts {
    /// The graft files as they are on disk now, from where libgit2 reads them: `shallow` in
    /// the git directory and `info/grafts` in the one worktrees share.
    pub(crate) fn read(repo: &git2::Repository) -> io::Result<Self> {
        Ok(Self {
            info_grafts: read_graft_file(&repo.commondir().join("info/grafts"))?,
            shallow: read_graft_file(&repo.path().join("shallow"))?,
        })
    }
}

/// A graft file's bytes, or `None` when there is no such file.
fn read_graft_file(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match read_reported_size(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
