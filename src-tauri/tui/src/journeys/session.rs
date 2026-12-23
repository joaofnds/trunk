//! The app as a journey drives it: keys in, the repository changing beside it, the screen out.

use std::fmt::Write as _;
use std::sync::mpsc;
use std::time::Duration;

use git2::Repository;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use tempfile::TempDir;
use trunk_watch::error::WatchError;

use crate::app::{App, EditorFailure, Entry, Row};
use crate::event_loop::{Cause, Screen};
use crate::fake_editor::{FakeEditor, Opened};
use crate::fixture::{commit_files, signature};
use crate::keyboard::{self, Keyboard};
use crate::loader;
use crate::watch::Report;

/// The time every wake happens at: half a million hours after the epoch.
const NOW: Duration = Duration::from_hours(500_000);

/// The app open on a repository, woken through the same loop the terminal runs, on a
/// test terminal and a keyboard the test types on.
pub(super) struct Session {
    _dir: TempDir,
    /// The repository as a shell in the next pane writes it.
    pub(super) repo: Repository,
    pub(super) shown: loader::Repo,
    pub(super) app: App,
    pub(super) screen: Screen<TestBackend, Keyboard, FakeEditor>,
    pub(super) keyboard: Keyboard,
    pub(super) editor: FakeEditor,
}

impl Session {
    pub(super) fn open(dir: TempDir, width: u16, height: u16) -> Self {
        let (app, shown) = loader::open(dir.path()).unwrap();
        let (wake, _causes) = mpsc::channel();
        let terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let keyboard = Keyboard::default();
        let editor = FakeEditor::on(keyboard.clone());
        let mut session = Self {
            repo: Repository::open(dir.path()).unwrap(),
            _dir: dir,
            shown,
            app,
            screen: Screen::new(terminal, keyboard.clone(), editor.clone(), wake),
            keyboard,
            editor,
        };
        session.wake(Vec::new());

        session
    }

    /// Types `keys` in turn, as [`keyboard::parse`] reads them, and wakes the loop after
    /// each, as a person typing does.
    pub(super) fn press(&mut self, keys: &str) {
        for key in keyboard::parse(keys) {
            self.keyboard.type_key(key);
            self.wake(vec![Cause::Input]);
        }
    }

    /// Types `keys` all at once, as a fast typist or a paste does, and wakes the loop
    /// once.
    pub(super) fn type_ahead(&mut self, keys: &str) {
        self.keyboard.type_keys(keys);
        self.wake(vec![Cause::Input]);
    }

    /// The worktree file `name`, where the editor opens it.
    pub(super) fn path_of(&self, name: &str) -> std::path::PathBuf {
        self.repo.workdir().unwrap().join(name)
    }

    /// Makes the next editor opened fail with `failure`.
    pub(super) fn editor_fails(&self, failure: EditorFailure) {
        self.editor.fail_next(failure);
    }

    /// The files the editor has opened, in turn.
    pub(super) fn opened(&self) -> Vec<Opened> {
        self.editor.opened()
    }

    /// Writes `contents` to the worktree file `name`, as an editor in the next pane does.
    pub(super) fn write(&self, name: &str, contents: &str) {
        std::fs::write(self.repo.workdir().unwrap().join(name), contents).unwrap();
    }

    /// Deletes the worktree file `name`, as a shell in the next pane does.
    pub(super) fn delete(&self, name: &str) {
        std::fs::remove_file(self.path_of(name)).unwrap();
    }

    /// Commits `files` on HEAD, as a shell in the next pane does.
    pub(super) fn commit(&self, files: &[(&str, Option<&str>)], message: &str) {
        commit_files(&self.repo, files, message);
    }

    /// Moves HEAD's branch to `revision`, keeping the index and the worktree, as an
    /// amend or a `git reset --soft` in the next pane does.
    pub(super) fn reset_to(&self, revision: &str) {
        let target = self.repo.revparse_single(revision).unwrap();
        self.repo
            .reset(&target, git2::ResetType::Soft, None)
            .unwrap();
    }

    /// Replaces HEAD's commit with one that commits `files` on its parent, as
    /// `git commit --amend` in the next pane does.
    pub(super) fn amend(&self, files: &[(&str, Option<&str>)], message: &str) {
        self.reset_to("HEAD~1");
        self.commit(files, message);
    }

    /// Makes a branch called `name` at HEAD.
    pub(super) fn branch(&self, name: &str) {
        let head = self.repo.head().unwrap().peel_to_commit().unwrap();
        self.repo.branch(name, &head, false).unwrap();
    }

    /// Points `refs/remotes/<remote>/<name>` at HEAD, as a fetch from `remote` does.
    pub(super) fn remote_branch(&self, remote: &str, name: &str) {
        let head = self.repo.head().unwrap().peel_to_commit().unwrap();
        self.repo
            .reference(
                &format!("refs/remotes/{remote}/{name}"),
                head.id(),
                false,
                "fetch",
            )
            .unwrap();
    }

    /// Changes the worktree file `name` and stashes the change as `message`.
    pub(super) fn stash(&mut self, name: &str, message: &str) {
        self.write(name, message);
        self.repo.stash_save(&signature(), message, None).unwrap();
    }

    /// Moves the git directory aside, so the repository will not open.
    pub(super) fn hide_the_repository(&self) {
        let root = self.repo.workdir().unwrap();
        std::fs::rename(root.join(".git"), root.join("hidden.git")).unwrap();
    }

    /// Puts back the git directory [`Self::hide_the_repository`] moved aside.
    pub(super) fn restore_the_repository(&self) {
        let root = self.repo.workdir().unwrap();
        std::fs::rename(root.join("hidden.git"), root.join(".git")).unwrap();
    }

    /// Types `keys` and wakes the loop once for them and for a change the watch saw, as
    /// when both arrive while the loop is busy.
    pub(super) fn press_as_the_repository_changes(&mut self, keys: &str) {
        self.keyboard.type_keys(keys);
        self.wake(vec![Cause::Input, Cause::Watch(Report::Changed)]);
    }

    /// Wakes the loop as the watch does when it sees the repository change.
    pub(super) fn refresh(&mut self) {
        self.wake(vec![Cause::Watch(Report::Changed)]);
    }

    /// Wakes the loop as the watch does when it sees the index change and nothing else.
    pub(super) fn index_changes(&mut self) {
        self.wake(vec![Cause::Watch(Report::IndexChanged)]);
    }

    /// Wakes the loop as the watch does when it could not start, for `reason`.
    pub(super) fn watch_fails(&mut self, reason: &str) {
        let error = WatchError::Open(git2::Error::from_str(reason));
        self.wake(vec![Cause::Watch(Report::Unavailable(error))]);
    }

    /// Wakes the loop as the next minute does, with nothing else to tell it.
    pub(super) fn tick(&mut self) {
        self.wake(Vec::new());
    }

    pub(super) fn wake(&mut self, causes: Vec<Cause>) {
        self.screen
            .wake(&mut self.app, &mut self.shown, causes, NOW)
            .unwrap();
    }

    pub(super) fn rows(&self) -> Vec<String> {
        let buffer = self.screen.backend().buffer();
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect()
            })
            .collect()
    }

    pub(super) fn shows(&self, text: &str) -> bool {
        self.rows().iter().any(|row| row.contains(text))
    }

    /// The line of the screen `text` first shows on.
    pub(super) fn line_of(&self, text: &str) -> Option<usize> {
        self.rows().iter().position(|row| row.contains(text))
    }

    /// The summary of the commit the graph has selected, or `None` on the WIP row.
    pub(super) fn selected_commit(&self) -> Option<String> {
        match self.app.graph.row_at(self.app.graph.row()) {
            Row::Commit(commit) => Some(commit.summary.clone()),
            Row::Wip => None,
        }
    }

    /// The id of the ref the sidebar has selected, such as `refs/heads/main`.
    pub(super) fn selected_ref(&self) -> Option<String> {
        match self.app.sidebar.entries().get(self.app.sidebar.row()) {
            Some(Entry::Ref { id, .. }) => Some(id.clone()),
            _ => None,
        }
    }

    pub(super) fn footer(&self) -> String {
        self.rows().last().cloned().unwrap_or_default()
    }

    /// The screen, for a failed assertion to print.
    pub(super) fn dump(&self) -> String {
        self.rows().iter().fold(String::new(), |mut dump, row| {
            writeln!(dump, "{row}").unwrap();
            dump
        })
    }
}
