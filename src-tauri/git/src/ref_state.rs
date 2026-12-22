use crate::error::{Code, TrunkError};

/// Ref identities, stash order and upstream configuration, without a history or status walk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefState {
    refs: Vec<(Vec<u8>, Vec<u8>)>,
    upstreams: Vec<(String, String)>,
    fetch_refspecs: Vec<(String, Vec<String>)>,
    stashes: Vec<git2::Oid>,
    head: Option<(Vec<u8>, Vec<u8>)>,
    shallow: Option<Vec<u8>>,
    grafts: Option<Vec<u8>>,
}

impl RefState {
    /// Read refs, the worktree's HEAD, stash order and configured upstream mappings.
    ///
    /// # Errors
    ///
    /// Returns repository reference, configuration or reflog errors.
    #[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
    pub fn read(repo: &git2::Repository) -> Result<Self, TrunkError> {
        let mut refs = repo
            .references()?
            .map(|reference| reference.map(|reference| identity(&reference)))
            .collect::<Result<Vec<_>, _>>()?;
        match repo.find_reference("HEAD") {
            Ok(head) => refs.push(identity(&head)),
            Err(error) if error.code() == git2::ErrorCode::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        refs.sort_unstable();
        let config = repo.config()?.snapshot()?;
        let mut upstreams = Vec::new();
        config.entries(Some("branch.*"))?.for_each(|entry| {
            if let Ok(name) = entry.name()
                && name
                    .rsplit_once('.')
                    .is_some_and(|(_, key)| matches!(key, "remote" | "merge"))
            {
                upstreams.push((
                    name.to_owned(),
                    entry.value().unwrap_or_default().to_owned(),
                ));
            }
        })?;
        upstreams.sort_unstable();
        // Upstream resolution uses the first matching fetch refspec. Sort remote keys,
        // but retain each remote's configured refspec order.
        let mut fetch_refspecs = std::collections::BTreeMap::<String, Vec<String>>::new();
        config.entries(Some("remote.*"))?.for_each(|entry| {
            if let Ok(name) = entry.name()
                && name.rsplit_once('.').is_some_and(|(_, key)| key == "fetch")
            {
                fetch_refspecs
                    .entry(name.to_owned())
                    .or_default()
                    .push(entry.value().unwrap_or_default().to_owned());
            }
        })?;
        // libgit2 creates the reflog it is asked to read when none exists, so the log
        // is read only behind the ref that keeps it, and reading writes nothing.
        let stashes = match repo.find_reference("refs/stash") {
            Ok(_) => repo
                .reflog("refs/stash")?
                .iter()
                .map(|entry| entry.id_new())
                .collect(),
            Err(error) if error.code() == git2::ErrorCode::NotFound => Vec::new(),
            Err(error) => return Err(error.into()),
        };
        let head = match repo.head() {
            Ok(head) => Some(identity(&head)),
            Err(error)
                if matches!(
                    error.code(),
                    git2::ErrorCode::NotFound | git2::ErrorCode::UnbornBranch
                ) =>
            {
                None
            }
            Err(error) => return Err(error.into()),
        };
        Ok(Self {
            refs,
            upstreams,
            fetch_refspecs: fetch_refspecs.into_iter().collect(),
            stashes,
            head,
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

fn metadata_identity(path: &std::path::Path) -> Result<Option<Vec<u8>>, TrunkError> {
    match std::fs::read(path) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(TrunkError::new(Code::GraphMetadata, error.to_string())),
    }
}

fn identity(reference: &git2::Reference<'_>) -> (Vec<u8>, Vec<u8>) {
    let target = reference.target().map_or_else(
        || {
            reference
                .symbolic_target_bytes()
                .unwrap_or_default()
                .to_vec()
        },
        |oid| oid.as_bytes().to_vec(),
    );
    (reference.name_bytes().to_vec(), target)
}

#[cfg(test)]
mod tests;
