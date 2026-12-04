//! Reads a repository into an `App`, again as it changes, and the selected row's detail
//! and open diff, and moves the changes the reader stages or unstages.

use std::fmt;
use std::path::{Path, PathBuf};

use git2::Repository;
use trunk_git::error::TrunkError;
use trunk_git::graph::{self, CommitMemo};
use trunk_git::graph_input::{GraphSnapshot, RefVisibility};
use trunk_git::types::GraphCommit;

use crate::app::{App, Notice};
use crate::sidebar::Refs;
use crate::staging::Staging;
use crate::{detail, diff, sidebar};

#[derive(Debug)]
pub enum OpenError {
    Git(git2::Error),
    Graph(TrunkError),
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Git(error) => write!(formatter, "{}", error.message()),
            Self::Graph(error) => write!(formatter, "{}", error.message),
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
        Self::Graph(error)
    }
}

/// The repository the app shows, and what the last capture of its history walked, so
/// the next capture reads only the commits that are new.
pub struct Repo {
    root: PathBuf,
    handle: Repository,
    memo: CommitMemo,
}

/// The repository holding `path`, with its whole history laid out and every ref shown,
/// and the repository kept open to read each selected row's detail from.
///
/// # Errors
///
/// Returns the git error when no repository holds `path` or its refs will not read, and
/// trunk-git's error when its history will not lay out.
pub fn open(path: &Path) -> Result<(App, Repo), OpenError> {
    let mut handle = Repository::discover(path)?;
    let root = handle.workdir().unwrap_or_else(|| handle.path()).to_owned();
    let memo = CommitMemo::default();
    let history = History::read(&mut handle, &memo)?;

    let name = root.file_name().map_or_else(
        || root.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let app = App::new(name, &history.refs, history.commits, history.worktree_dirty);

    Ok((app, Repo { root, handle, memo }))
}

impl Repo {
    /// The worktree's directory, or the git directory of a repository without one.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The working tree's directory, which a bare repository lacks.
    #[must_use]
    pub fn workdir(&self) -> Option<&Path> {
        self.handle.workdir()
    }

    /// Reads the refs and history again into `app`, which keeps the reader's place. When
    /// they will not read, `app` keeps what it showed and notes why.
    pub fn refresh(&mut self, app: &mut App) {
        if let Err(error) = self.reload(app) {
            app.note(Notice::ReadFailed(error.to_string()));
        }
    }

    /// Moves the changes `staging` names, noting in `app` why they stayed if they did,
    /// then reads the repository again into `app`, so the reader's next key acts on the
    /// lists as the move left them.
    pub fn stage(&mut self, app: &mut App, staging: Staging) {
        if let Err(refusal) = staging.run(&self.handle) {
            app.note(Notice::NotStaged(staging, refusal));
        }

        self.refresh(app);
        self.show_wanted(app);
    }

    /// Reads the refs and history again into `app`. The repository opens afresh, because
    /// libgit2 reads the graft files, `info/grafts` and `shallow`, only as a handle opens.
    /// `app` is left as it was when this fails.
    fn reload(&mut self, app: &mut App) -> Result<(), OpenError> {
        self.handle = Repository::open(&self.root)?;
        let history = History::read(&mut self.handle, &self.memo)?;

        app.reload(&history.refs, history.commits, history.worktree_dirty);

        Ok(())
    }

    /// Reads the detail `app`'s selection wants, then the diff its selected file wants,
    /// when they want one. A read that fails is shown as its error.
    pub fn show_wanted(&self, app: &mut App) {
        if let Some(selection) = app.detail_wanted() {
            let read =
                detail::read(&self.handle, &selection).map_err(|error| error.message().to_owned());
            app.show_detail(selection, read);
        }
        if let Some((changeset, path)) = app.diff_wanted() {
            let read = diff::read(&self.handle, &changeset, &path)
                .map_err(|error| error.message().to_owned());
            app.show_diff(changeset, path, read);
        }
    }
}

/// The refs and the laid-out history, as the repository holds them now.
struct History {
    refs: Refs,
    commits: Vec<GraphCommit>,
    worktree_dirty: bool,
}

impl History {
    fn read(repo: &mut Repository, memo: &CommitMemo) -> Result<Self, OpenError> {
        let refs = sidebar::read(repo)?;
        let snapshot = GraphSnapshot::new(
            graph::capture_remembering(repo, memo)?,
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
mod tests {
    use std::fs;

    use git2::Repository;
    use tempfile::TempDir;

    use super::open;
    use crate::app::{Action, Row};
    use crate::detail::{Detail, Selection};

    #[test]
    fn a_new_repository_with_an_uncommitted_file_opens_on_its_wip_row() {
        let dir = TempDir::new().unwrap();
        Repository::init(dir.path()).unwrap();
        fs::write(dir.path().join("notes.txt"), "draft").unwrap();

        let (app, _) = open(dir.path()).unwrap();

        assert_eq!(app.row_count(), 1);
        assert!(matches!(app.row(0), Row::Wip));
    }

    #[test]
    fn the_selected_rows_detail_is_read_from_the_repository() {
        let dir = TempDir::new().unwrap();
        Repository::init(dir.path()).unwrap();
        fs::write(dir.path().join("notes.txt"), "draft\n").unwrap();
        let (mut app, repo) = open(dir.path()).unwrap();

        repo.show_wanted(&mut app);

        assert!(
            matches!(app.detail(), Some(Ok(Detail::Uncommitted(uncommitted))) if uncommitted.unstaged.len() == 1),
            "{:?}",
            app.detail()
        );
        assert_eq!(app.detail_wanted(), None::<Selection>);
    }

    #[test]
    fn an_opened_files_diff_is_read_from_the_repository() {
        let dir = TempDir::new().unwrap();
        Repository::init(dir.path()).unwrap();
        fs::write(dir.path().join("notes.txt"), "draft\n").unwrap();
        let (mut app, repo) = open(dir.path()).unwrap();
        repo.show_wanted(&mut app);
        app.apply(Action::NextPane, 10);
        app.apply(Action::Open, 10);

        repo.show_wanted(&mut app);

        assert!(
            matches!(app.diff(), Some(Ok(diff)) if diff.hunks[0].lines[0].text() == "draft"),
            "{:?}",
            app.diff()
        );
    }
}
