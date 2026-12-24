use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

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

/// What a `GraftMemo` held when a read began, and the graft files as they were then.
pub(crate) struct Recalled<T> {
    grafts: Option<Grafts>,
    kept: Option<Arc<Kept<T>>>,
}

impl<T> Recalled<T> {
    /// What the last read kept, when it was made under the graft files there are now.
    pub(crate) fn read(&self) -> Option<&T> {
        self.kept.as_ref().map(|kept| &kept.read)
    }
}

impl<T> GraftMemo<T> {
    pub(crate) fn recall(&self, repo: &git2::Repository) -> Recalled<T> {
        let grafts = Grafts::read(repo);
        let kept = self
            .0
            .lock()
            // What is kept is replaced whole, so a panic cannot leave it torn.
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .filter(|kept| Some(&kept.grafts) == grafts.as_ref());

        Recalled { grafts, kept }
    }

    /// Keeps `read`, unless the graft files have changed since `recalled` or will not read.
    pub(crate) fn keep(&self, repo: &git2::Repository, recalled: Recalled<T>, read: T) {
        let Some(grafts) = recalled.grafts else {
            return;
        };
        if Grafts::read(repo).as_ref() != Some(&grafts) {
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
#[derive(PartialEq, Eq)]
struct Grafts {
    info_grafts: Option<Vec<u8>>,
    shallow: Option<Vec<u8>>,
}

impl Grafts {
    /// The graft files as they are on disk now, from where libgit2 reads them. `None` when
    /// one exists but will not read, which leaves nothing to compare a memo against.
    fn read(repo: &git2::Repository) -> Option<Self> {
        Some(Self {
            info_grafts: read_graft_file(&repo.commondir().join("info/grafts")).ok()?,
            shallow: read_graft_file(&repo.path().join("shallow")).ok()?,
        })
    }
}

/// A graft file's bytes, or `None` when there is no such file. Reads only the size the file
/// reports, as libgit2 does, so a `shallow` linked to `/dev/zero` reads as empty rather
/// than without end.
fn read_graft_file(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let size = file.metadata()?.len();

    let mut bytes = Vec::new();
    file.take(size).read_to_end(&mut bytes)?;

    Ok(Some(bytes))
}
