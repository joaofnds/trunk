use std::fmt;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use git2::Repository;
use trunk_git::error::TrunkError;
use trunk_git::graph::{self, CommitMemo};
use trunk_git::graph_input::{GraphSnapshot, RefVisibility};
use trunk_git::graph_layout::GraphCommit;
use trunk_git::refs::{self, AheadBehindMemo, Refs};

use crate::app::{App, Notice};
use crate::staging::Staging;
use crate::{detail, diff};

#[derive(Debug)]
pub enum OpenError {
    Git(git2::Error),
    Trunk(TrunkError),
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Git(error) => write!(formatter, "{}", error.message()),
            Self::Trunk(error) => write!(formatter, "{}", error.message),
        }
    }
}

impl From<git2::Error> for OpenError {
    fn from(error: git2::Error) -> Self {
        Self::Git(error)
    }
}

impl From<TrunkError> for OpenError {
    fn from(error: TrunkError) -> Self {
        Self::Trunk(error)
    }
}

pub struct Repo {
    root: PathBuf,
    handle: Repository,
    memos: Memos,
    index_read: Option<IndexFile>,
}

/// # Errors
///
/// Returns the git error when no repository holds `path` or its refs will not read, and
/// trunk-git's error when its history will not lay out.
pub fn open(path: &Path) -> Result<(App, Repo), OpenError> {
    let mut handle = Repository::discover(path)?;
    let root = handle.workdir().unwrap_or_else(|| handle.path()).to_owned();
    let memos = Memos::default();
    let index_read = IndexFile::of(handle.path());
    let history = History::read(&mut handle, &memos)?;

    let name = root.file_name().map_or_else(
        || root.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let app = App::new(name, &history.refs, history.commits, history.worktree_dirty);

    Ok((
        app,
        Repo {
            root,
            handle,
            memos,
            index_read,
        },
    ))
}

impl Repo {
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn workdir(&self) -> Option<&Path> {
        self.handle.workdir()
    }

    pub fn refresh(&mut self, app: &mut App) {
        if let Err(error) = self.reload(app) {
            app.note(Notice::ReadFailed(error.to_string()));
        }

        self.show_wanted(app);
    }

    /// Whether the index file is another than the one the last read of the repository
    /// found, or either would not tell, so that a report of the index changing that the
    /// app's own write caused reads nothing again.
    #[must_use]
    pub fn index_moved(&self) -> bool {
        match (&self.index_read, IndexFile::of(self.handle.path())) {
            (Some(read), Some(now)) => *read != now,
            _ => true,
        }
    }

    pub fn move_changes(&mut self, app: &mut App, staging: Staging) {
        if let Err(refusal) = staging.run(&self.handle) {
            app.note(Notice::NotMoved(staging, refusal));
        }

        self.refresh(app);
    }

    /// Reads the refs and history again into `app`. The repository opens afresh, because
    /// libgit2 reads the graft files, `info/grafts` and `shallow`, only as a handle opens.
    /// The index file is noted before the read, so a write landing during it leaves the
    /// index looking moved. `app` is left as it was when this fails.
    fn reload(&mut self, app: &mut App) -> Result<(), OpenError> {
        let index_read = IndexFile::of(self.handle.path());
        self.handle = Repository::open(&self.root)?;
        let history = History::read(&mut self.handle, &self.memos)?;

        app.reload(&history.refs, history.commits, history.worktree_dirty);
        self.index_read = index_read;

        Ok(())
    }

    pub fn show_wanted(&self, app: &mut App) {
        if let Some(selection) = app.detail_wanted() {
            let read = detail::read(&self.handle, &selection);
            app.show_detail(selection, read);
        }
        if let Some((changeset, path)) = app.diff_wanted() {
            let read = diff::read(&self.handle, &changeset, &path);
            app.show_diff(changeset, path, read);
        }
    }
}

/// The index file of a git directory as the file system describes it. Git replaces the
/// index whole on every write, renaming a new file over it, so a write leaves another
/// file in its place.
#[derive(Debug, PartialEq, Eq)]
struct IndexFile {
    inode: u64,
    len: u64,
    modified: SystemTime,
}

impl IndexFile {
    fn of(git_dir: &Path) -> Option<Self> {
        let metadata = fs::metadata(git_dir.join("index")).ok()?;

        Some(Self {
            inode: metadata.ino(),
            len: metadata.len(),
            modified: metadata.modified().ok()?,
        })
    }
}

#[derive(Default)]
struct Memos {
    commits: CommitMemo,
    ahead_behind: AheadBehindMemo,
}

struct History {
    refs: Refs,
    commits: Vec<GraphCommit>,
    worktree_dirty: bool,
}

impl History {
    fn read(repo: &mut Repository, memos: &Memos) -> Result<Self, OpenError> {
        let refs = refs::list(repo, &memos.ahead_behind)?;
        let snapshot = GraphSnapshot::new(
            graph::capture_remembering(repo, &memos.commits)?,
            RefVisibility::default(),
        );
        let worktree_dirty = snapshot.worktree_dirty();

        Ok(Self {
            refs,
            commits: snapshot.layout().commits,
            worktree_dirty,
        })
    }
}

#[cfg(test)]
mod tests;
