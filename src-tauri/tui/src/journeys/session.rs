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

const NOW: Duration = Duration::from_hours(500_000);

pub(super) struct Session {
    _dir: TempDir,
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

    pub(super) fn press(&mut self, keys: &str) {
        for key in keyboard::parse(keys) {
            self.keyboard.type_key(key);
            self.wake(vec![Cause::Input]);
        }
    }

    pub(super) fn type_ahead(&mut self, keys: &str) {
        self.keyboard.type_keys(keys);
        self.wake(vec![Cause::Input]);
    }

    pub(super) fn path_of(&self, name: &str) -> std::path::PathBuf {
        self.repo.workdir().unwrap().join(name)
    }

    pub(super) fn editor_fails(&self, failure: EditorFailure) {
        self.editor.fail_next(failure);
    }

    pub(super) fn opened(&self) -> Vec<Opened> {
        self.editor.opened()
    }

    pub(super) fn write(&self, name: &str, contents: &str) {
        std::fs::write(self.repo.workdir().unwrap().join(name), contents).unwrap();
    }

    pub(super) fn delete(&self, name: &str) {
        std::fs::remove_file(self.path_of(name)).unwrap();
    }

    pub(super) fn commit(&self, files: &[(&str, Option<&str>)], message: &str) {
        commit_files(&self.repo, files, message);
    }

    pub(super) fn reset_to(&self, revision: &str) {
        let target = self.repo.revparse_single(revision).unwrap();
        self.repo
            .reset(&target, git2::ResetType::Soft, None)
            .unwrap();
    }

    pub(super) fn amend(&self, files: &[(&str, Option<&str>)], message: &str) {
        self.reset_to("HEAD~1");
        self.commit(files, message);
    }

    pub(super) fn branch(&self, name: &str) {
        let head = self.repo.head().unwrap().peel_to_commit().unwrap();
        self.repo.branch(name, &head, false).unwrap();
    }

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

    pub(super) fn stash(&mut self, name: &str, message: &str) {
        self.write(name, message);
        self.repo.stash_save(&signature(), message, None).unwrap();
    }

    pub(super) fn hide_the_repository(&self) {
        let root = self.repo.workdir().unwrap();
        std::fs::rename(root.join(".git"), root.join("hidden.git")).unwrap();
    }

    pub(super) fn restore_the_repository(&self) {
        let root = self.repo.workdir().unwrap();
        std::fs::rename(root.join("hidden.git"), root.join(".git")).unwrap();
    }

    pub(super) fn press_as_the_repository_changes(&mut self, keys: &str) {
        self.keyboard.type_keys(keys);
        self.wake(vec![Cause::Input, Cause::Watch(Report::Changed)]);
    }

    pub(super) fn refresh(&mut self) {
        self.wake(vec![Cause::Watch(Report::Changed)]);
    }

    pub(super) fn index_changes(&mut self) {
        self.wake(vec![Cause::Watch(Report::IndexChanged)]);
    }

    pub(super) fn watch_fails(&mut self, reason: &str) {
        let error = WatchError::Open(git2::Error::from_str(reason));
        self.wake(vec![Cause::Watch(Report::Unavailable(error))]);
    }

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

    pub(super) fn line_of(&self, text: &str) -> Option<usize> {
        self.rows().iter().position(|row| row.contains(text))
    }

    pub(super) fn selected_commit(&self) -> Option<String> {
        match self.app.graph.row_at(self.app.graph.row()) {
            Row::Commit(commit) => Some(commit.summary.clone()),
            Row::Wip => None,
        }
    }

    pub(super) fn selected_ref(&self) -> Option<String> {
        match self.app.sidebar.entries().get(self.app.sidebar.row()) {
            Some(Entry::Ref { id, .. }) => Some(id.clone()),
            _ => None,
        }
    }

    pub(super) fn footer(&self) -> String {
        self.rows().last().cloned().unwrap_or_default()
    }

    pub(super) fn dump(&self) -> String {
        self.rows().iter().fold(String::new(), |mut dump, row| {
            writeln!(dump, "{row}").unwrap();
            dump
        })
    }
}
