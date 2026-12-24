use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use trunk_git::error::{Code, TrunkError};
use trunk_git::graph::CommitMemo;
use trunk_git::refs::{self, AheadBehindMemo, Refs};

use super::graph_read::{GraphRead, read_graph};

pub struct RepoState(pub Mutex<OpenRepos>);

impl RepoState {
    /// A snapshot of the open repositories, taken without holding the lock past
    /// the clone.
    ///
    /// # Panics
    ///
    /// Panics when the lock is poisoned, matching every other reader of it.
    #[must_use]
    pub fn snapshot(&self) -> OpenRepos {
        self.0.lock().unwrap().clone()
    }

    /// Record `repository` as the one the frontend addresses as `path`.
    ///
    /// # Panics
    ///
    /// Panics when the lock is poisoned, matching every other writer of it.
    pub fn register(&self, path: String, repository: OpenRepo) {
        self.0.lock().unwrap().register(path, repository);
    }

    /// The repository the frontend addresses as `path`, or `None` once it has closed.
    ///
    /// # Panics
    ///
    /// Panics when the lock is poisoned, matching every other reader of it.
    #[must_use]
    pub fn repository(&self, path: &str) -> Option<OpenRepo> {
        self.0.lock().unwrap().repository(path).ok().cloned()
    }

    /// Drop the repository the frontend addresses as `path`.
    ///
    /// # Panics
    ///
    /// Panics when the lock is poisoned, matching every other writer of it.
    pub fn forget(&self, path: &str) {
        self.0.lock().unwrap().forget(path);
    }
}

/// The repositories the app currently has open, keyed by the path the frontend
/// addresses them with.
///
/// Commands take a clone of this rather than holding the lock across their work,
/// so it is a snapshot: a repository closed after the clone still resolves here.
/// The window is the command's own duration, and the repository it names is the
/// one the user was looking at when they acted.
#[derive(Clone, Debug, Default)]
pub struct OpenRepos(HashMap<String, OpenRepo>);

impl OpenRepos {
    /// The repository the frontend addresses as `path`, or `not_open` when the app has no
    /// such repository open.
    ///
    /// # Errors
    ///
    /// Returns `not_open` when `path` names no open repository.
    pub fn repository(&self, path: &str) -> Result<&OpenRepo, TrunkError> {
        self.0.get(path).ok_or_else(|| {
            // The message reaches the user as a toast, so it names the
            // repository rather than spelling out where it lives on disk.
            let name = Path::new(path)
                .file_name()
                .map_or(path, |n| n.to_str().unwrap_or(path));

            TrunkError::new(Code::NotOpen, format!("Repository not open: {name}"))
        })
    }

    /// Where `path` lives on disk, or `not_open` when the app has no such
    /// repository open.
    ///
    /// # Errors
    ///
    /// Returns `not_open` when `path` names no open repository.
    pub fn path_for(&self, path: &str) -> Result<&Path, TrunkError> {
        self.repository(path).map(OpenRepo::location)
    }

    /// Capture the graph of the repository the frontend addresses as `path`.
    ///
    /// # Errors
    ///
    /// Returns `not_open` when `path` names no open repository, and whatever
    /// `OpenRepo::read_graph` returns.
    pub fn read_graph(&self, path: &str) -> Result<GraphRead, TrunkError> {
        self.repository(path)?.read_graph()
    }

    /// List the refs of the repository the frontend addresses as `path`.
    ///
    /// # Errors
    ///
    /// Returns `not_open` when `path` names no open repository, and whatever
    /// `OpenRepo::list_refs` returns.
    pub fn list_refs(&self, path: &str) -> Result<Refs, TrunkError> {
        self.repository(path)?.list_refs()
    }

    /// Open the git repository registered for `path`.
    ///
    /// # Errors
    ///
    /// Returns `not_open` when `path` names no open repository, and the
    /// underlying git error when the repository will not open.
    pub fn open(&self, path: &str) -> Result<git2::Repository, TrunkError> {
        git2::Repository::open(self.path_for(path)?).map_err(TrunkError::from)
    }

    /// Whether the frontend's `path` names a repository this app has open.
    #[must_use]
    pub fn is_open(&self, path: &str) -> bool {
        self.0.contains_key(path)
    }

    /// Record `repository` as the one the frontend addresses as `path`.
    pub fn register(&mut self, path: String, repository: OpenRepo) {
        self.0.insert(path, repository);
    }

    /// Drop the repository the frontend addresses as `path`.
    pub fn forget(&mut self, path: &str) {
        self.0.remove(path);
    }

    pub fn repositories(&self) -> impl Iterator<Item = (&str, &OpenRepo)> {
        self.0
            .iter()
            .map(|(path, repository)| (path.as_str(), repository))
    }

    pub fn locations(&self) -> impl Iterator<Item = (&str, &Path)> {
        self.0
            .iter()
            .map(|(path, repository)| (path.as_str(), repository.location()))
    }

    /// Where each open repository really is, its links followed. One that is gone from the
    /// disk is left out.
    #[must_use]
    pub fn canonical_locations(&self) -> Vec<PathBuf> {
        self.locations()
            .filter_map(|(_, location)| location.canonicalize().ok())
            .collect()
    }
}

impl FromIterator<(String, PathBuf)> for OpenRepos {
    fn from_iter<T: IntoIterator<Item = (String, PathBuf)>>(entries: T) -> Self {
        Self(
            entries
                .into_iter()
                .map(|(path, location)| (path, OpenRepo::new(location)))
                .collect(),
        )
    }
}

/// One repository the app has open: where it lives, and what its graph captures and ref
/// listings have read so far, which goes when the repository closes.
#[derive(Clone, Debug)]
pub struct OpenRepo {
    location: PathBuf,
    pub(super) commits: Arc<CommitMemo>,
    ahead_behind: Arc<AheadBehindMemo>,
}

impl OpenRepo {
    /// `location`, with nothing read from it yet.
    #[must_use]
    pub fn new(location: PathBuf) -> Self {
        Self {
            location,
            commits: Arc::default(),
            ahead_behind: Arc::default(),
        }
    }

    #[must_use]
    pub fn location(&self) -> &Path {
        &self.location
    }

    /// Capture this repository's graph, reading only the commits earlier captures have not.
    ///
    /// # Errors
    ///
    /// The git error when the repository will not open, and whatever `read_graph` returns.
    pub fn read_graph(&self) -> Result<GraphRead, TrunkError> {
        let mut repo = git2::Repository::open(&self.location)?;
        read_graph(&mut repo, &self.commits)
    }

    /// List this repository's refs, counting how far a branch is from its upstream only
    /// when either has moved since the last listing.
    ///
    /// # Errors
    ///
    /// The git error when the repository will not open, and whatever `refs::list` returns.
    pub fn list_refs(&self) -> Result<Refs, TrunkError> {
        let mut repo = git2::Repository::open(&self.location)?;
        refs::list(&mut repo, &self.ahead_behind)
    }
}

#[cfg(test)]
mod tests;
