use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use trunk_git::error::{Code, TrunkError};
use trunk_git::graph::CommitMemo;

use super::graph_read::{GraphRead, read_graph};

// CRITICAL: Store PathBuf ONLY — git2::Repository is not Sync.
// Each Tauri command opens a fresh Repository::open(path) inside spawn_blocking.
// Storing Repository handles here would cause cargo build to fail with "not Sync".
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

    /// Open the git repository registered for `path`.
    ///
    /// # Errors
    ///
    /// Returns `not_open` when `path` names no open repository, and the
    /// underlying git error when the repository will not open.
    pub fn open(&self, path: &str) -> Result<git2::Repository, TrunkError> {
        git2::Repository::open(self.path_for(path)?).map_err(TrunkError::from)
    }

    /// Open the git repository registered for `path` and run `body` as this process's
    /// only writer of it, as `trunk_git::write_gate::hold` does.
    ///
    /// # Errors
    ///
    /// As `open`, then the git error when the index will not read, and whatever `body`
    /// returns.
    ///
    /// # Panics
    ///
    /// Panics when this thread already holds the repository, as `hold` does.
    pub fn hold_for_writing<T>(
        &self,
        path: &str,
        body: impl FnOnce(&git2::Repository) -> Result<T, TrunkError>,
    ) -> Result<T, TrunkError> {
        trunk_git::write_gate::hold(&self.open(path)?, body)
    }

    /// Open the git repository registered for `path` and run `body`, which leaves the
    /// writing to a git process, as this process's only writer of it, as
    /// `trunk_git::write_gate::hold_for_git` does.
    ///
    /// # Errors
    ///
    /// As `open`, then whatever `body` returns.
    ///
    /// # Panics
    ///
    /// Panics when this thread already holds the repository, as `hold_for_git` does.
    pub fn hold_for_git<T>(
        &self,
        path: &str,
        body: impl FnOnce(&git2::Repository) -> Result<T, TrunkError>,
    ) -> Result<T, TrunkError> {
        trunk_git::write_gate::hold_for_git(&self.open(path)?, body)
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

/// One repository the app has open: where it lives, and what its graph captures have read
/// so far, which goes when the repository closes.
#[derive(Clone, Debug)]
pub struct OpenRepo {
    location: PathBuf,
    pub(super) commits: Arc<CommitMemo>,
}

impl OpenRepo {
    /// `location`, with nothing its graph captures have read yet.
    #[must_use]
    pub fn new(location: PathBuf) -> Self {
        Self {
            location,
            commits: Arc::default(),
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
}

#[cfg(test)]
mod tests;
