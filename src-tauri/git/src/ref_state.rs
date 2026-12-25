use crate::error::{Code, TrunkError};
use crate::setting;
use git2::ErrorCode;

/// Ref identities, stash order and upstream configuration, without a history or status walk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefState {
    refs: Vec<RefIdentity>,
    upstreams: Vec<ConfigEntry>,
    fetch_refspecs: Vec<ConfigEntry>,
    stashes: Vec<git2::Oid>,
    head: Option<RefIdentity>,
    shallow: Option<Vec<u8>>,
    grafts: Option<Vec<u8>>,
}

impl RefState {
    /// Read refs, the worktree's HEAD, stash order and configured upstream mappings.
    ///
    /// # Errors
    ///
    /// Returns repository reference, configuration or reflog errors.
    pub fn read(repo: &git2::Repository) -> Result<Self, TrunkError> {
        let config = repo.config()?.snapshot()?;
        let mut upstreams = entries(&config, "branch.*", &["remote", "merge"])?;
        upstreams.sort_unstable();
        // Upstream resolution uses the first matching fetch refspec. Sort remote keys,
        // but retain each remote's configured refspec order.
        let mut fetch_refspecs = entries(&config, "remote.*", &["fetch"])?;
        fetch_refspecs.sort_by(|one, other| one.name.cmp(&other.name));

        Ok(Self {
            refs: refs(repo)?,
            upstreams,
            fetch_refspecs,
            stashes: stashes(repo)?,
            head: head(repo)?,
            // Follow libgit2: shallow belongs to gitdir, grafts to the common info directory.
            shallow: metadata_identity(&repo.path().join("shallow"))?,
            grafts: metadata_identity(&repo.commondir().join("info/grafts"))?,
        })
    }

    #[must_use]
    pub fn changes_worktree_context(&self, previous: &Self) -> bool {
        self.head != previous.head || self.stashes != previous.stashes
    }
}

/// A ref's name and what it points at.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct RefIdentity {
    name: Vec<u8>,
    target: Vec<u8>,
}

impl RefIdentity {
    fn of(reference: &git2::Reference<'_>) -> Self {
        let target = reference.target().map_or_else(
            || {
                reference
                    .symbolic_target_bytes()
                    .unwrap_or_default()
                    .to_vec()
            },
            |oid| oid.as_bytes().to_vec(),
        );

        Self {
            name: reference.name_bytes().to_vec(),
            target,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ConfigEntry {
    name: String,
    value: String,
}

/// Every ref, and HEAD as it is written, in order.
fn refs(repo: &git2::Repository) -> Result<Vec<RefIdentity>, TrunkError> {
    let mut refs = repo
        .references()?
        .map(|reference| reference.map(|reference| RefIdentity::of(&reference)))
        .collect::<Result<Vec<_>, _>>()?;
    match repo.find_reference("HEAD") {
        Ok(head) => refs.push(RefIdentity::of(&head)),
        Err(error) if error.code() == ErrorCode::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    refs.sort_unstable();

    Ok(refs)
}

/// What HEAD resolves to, or `None` on a branch with no commit.
fn head(repo: &git2::Repository) -> Result<Option<RefIdentity>, TrunkError> {
    match repo.head() {
        Ok(head) => Ok(Some(RefIdentity::of(&head))),
        Err(error) if matches!(error.code(), ErrorCode::NotFound | ErrorCode::UnbornBranch) => {
            Ok(None)
        }
        Err(error) => Err(error.into()),
    }
}

/// The stashes, newest first.
fn stashes(repo: &git2::Repository) -> Result<Vec<git2::Oid>, TrunkError> {
    // libgit2 creates the reflog it is asked to read when none exists, so the log
    // is read only behind the ref that keeps it, and reading writes nothing.
    match repo.find_reference("refs/stash") {
        Ok(_) => Ok(repo
            .reflog("refs/stash")?
            .iter()
            .map(|entry| entry.id_new())
            .collect()),
        Err(error) if error.code() == ErrorCode::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

/// The entries `glob` finds whose last part is one of `keys`, as configured.
fn entries(
    config: &git2::Config,
    glob: &str,
    keys: &[&str],
) -> Result<Vec<ConfigEntry>, TrunkError> {
    let mut found = Vec::new();
    config.entries(Some(glob))?.for_each(|entry| {
        if let Ok(name) = entry.name()
            && name
                .rsplit_once('.')
                .is_some_and(|(_, key)| keys.contains(&key))
        {
            found.push(ConfigEntry {
                name: name.to_owned(),
                value: setting::value_of(entry).unwrap_or_default().to_owned(),
            });
        }
    })?;

    Ok(found)
}

fn metadata_identity(path: &std::path::Path) -> Result<Option<Vec<u8>>, TrunkError> {
    match std::fs::read(path) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(TrunkError::new(Code::GraphMetadata, error.to_string())),
    }
}

#[cfg(test)]
mod tests;
