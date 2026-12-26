use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use trunk_git::error::{Code, TrunkError};
use trunk_git::graph::CommitMemo;
use trunk_git::refs::{self, AheadBehindMemo, Refs};

use super::graph_read::{GraphRead, read_graph};
use crate::repo_path::RepoPath;

pub struct RepoState(pub Mutex<OpenRepos>);

impl RepoState {
    #[must_use]
    pub(crate) fn snapshot(&self) -> OpenRepos {
        self.0.lock().unwrap().clone()
    }

    #[must_use]
    pub(crate) fn repository(&self, path: &RepoPath) -> Option<OpenRepo> {
        self.0.lock().unwrap().repository(path).ok().cloned()
    }
}

/// Commands take a clone of this rather than holding the lock across their work, so a
/// repository closed after the clone still resolves here.
#[derive(Clone, Debug, Default)]
pub struct OpenRepos(HashMap<RepoPath, OpenRepo>);

impl OpenRepos {
    /// # Errors
    ///
    /// Returns `not_open` when `path` names no open repository.
    pub fn repository(&self, path: &RepoPath) -> Result<&OpenRepo, TrunkError> {
        self.0.get(path).ok_or_else(|| {
            let name = path
                .location()
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_else(|| path.as_str());

            TrunkError::new(Code::NotOpen, format!("Repository not open: {name}"))
        })
    }

    pub(crate) fn path_for(&self, path: &RepoPath) -> Result<&Path, TrunkError> {
        self.repository(path).map(OpenRepo::location)
    }

    /// # Errors
    ///
    /// Returns `not_open` when `path` names no open repository, and whatever
    /// `OpenRepo::list_refs` returns.
    pub fn list_refs(&self, path: &RepoPath) -> Result<Refs, TrunkError> {
        self.repository(path)?.list_refs()
    }

    pub(crate) fn open(&self, path: &RepoPath) -> Result<git2::Repository, TrunkError> {
        git2::Repository::open(self.path_for(path)?).map_err(TrunkError::from)
    }

    #[must_use]
    pub fn is_open(&self, path: &RepoPath) -> bool {
        self.0.contains_key(path)
    }

    pub fn register(&mut self, path: RepoPath, repository: OpenRepo) {
        self.0.insert(path, repository);
    }

    pub(crate) fn forget(&mut self, path: &RepoPath) {
        self.0.remove(path);
    }

    pub(crate) fn repositories(&self) -> impl Iterator<Item = (&RepoPath, &OpenRepo)> {
        self.0.iter()
    }

    pub(crate) fn locations(&self) -> impl Iterator<Item = (&RepoPath, &Path)> {
        self.0
            .iter()
            .map(|(path, repository)| (path, repository.location()))
    }

    #[must_use]
    pub fn canonical_locations(&self) -> Vec<PathBuf> {
        self.locations()
            .filter_map(|(_, location)| location.canonicalize().ok())
            .collect()
    }
}

impl FromIterator<(RepoPath, PathBuf)> for OpenRepos {
    fn from_iter<T: IntoIterator<Item = (RepoPath, PathBuf)>>(entries: T) -> Self {
        Self(
            entries
                .into_iter()
                .map(|(path, location)| (path, OpenRepo::new(location)))
                .collect(),
        )
    }
}

#[derive(Clone, Debug)]
pub struct OpenRepo {
    location: PathBuf,
    pub(super) commits: Arc<CommitMemo>,
    ahead_behind: Arc<AheadBehindMemo>,
}

impl OpenRepo {
    #[must_use]
    pub fn new(location: PathBuf) -> Self {
        Self {
            location,
            commits: Arc::default(),
            ahead_behind: Arc::default(),
        }
    }

    #[must_use]
    pub(crate) fn location(&self) -> &Path {
        &self.location
    }

    /// # Errors
    ///
    /// The git error when the repository will not open, and whatever `read_graph` returns.
    pub fn read_graph(&self) -> Result<GraphRead, TrunkError> {
        self.read_graph_through(git2::Repository::open(&self.location)?)
    }

    pub(crate) fn read_graph_through(
        &self,
        mut handle: git2::Repository,
    ) -> Result<GraphRead, TrunkError> {
        read_graph(&mut handle, &self.commits)
    }

    pub(crate) fn list_refs(&self) -> Result<Refs, TrunkError> {
        let mut repo = git2::Repository::open(&self.location)?;
        refs::list(&mut repo, &self.ahead_behind)
    }
}

#[cfg(test)]
mod tests;
