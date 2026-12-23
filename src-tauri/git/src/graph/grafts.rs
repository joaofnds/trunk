use std::io::Read;
use std::path::Path;

/// The graft files a history was read under. libgit2 rewrites a commit's parents from
/// `info/grafts` and `shallow`, so once either changes, nothing read before it can be
/// trusted.
#[derive(PartialEq, Eq)]
pub(super) struct Grafts {
    info_grafts: Option<Vec<u8>>,
    shallow: Option<Vec<u8>>,
}

impl Grafts {
    /// The graft files as they are on disk now, from where libgit2 reads them. `None` when
    /// one exists but will not read, which leaves nothing to compare a memo against.
    pub(super) fn read(repo: &git2::Repository) -> Option<Self> {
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
