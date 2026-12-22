//! Whole journeys through the app, pressed key by key against a real repository through
//! the same key map, reads and drawing the terminal's loop runs.

use std::fmt::Write as _;
use std::sync::mpsc;
use std::time::Duration;

use git2::Repository;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use tempfile::TempDir;
use trunk_git::test_repo::fixture;

use crate::app::{App, EditorFailure, Entry, Row};
use crate::event_loop::{Cause, Screen};
use crate::fake_editor::{FakeEditor, Opened};
use crate::fixture::{commit_files, signature};
use crate::keyboard::{self, Keyboard};
use crate::loader;
use crate::watch::{Report, WatchError};

mod edit;
mod refresh;
mod search;
mod staging;

/// The time every wake happens at: half a million hours after the epoch.
const NOW: Duration = Duration::from_hours(500_000);

/// The app open on a repository, woken through the same loop the terminal runs, on a
/// test terminal and a keyboard the test types on.
struct Session {
    _dir: TempDir,
    /// The repository as a shell in the next pane writes it.
    repo: Repository,
    shown: loader::Repo,
    app: App,
    screen: Screen<TestBackend, Keyboard, FakeEditor>,
    keyboard: Keyboard,
    editor: FakeEditor,
}

impl Session {
    fn open(dir: TempDir, width: u16, height: u16) -> Self {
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
    fn press(&mut self, keys: &str) {
        for key in keyboard::parse(keys) {
            self.keyboard.type_key(key);
            self.wake(vec![Cause::Input]);
        }
    }

    /// Types `keys` all at once, as a fast typist or a paste does, and wakes the loop
    /// once.
    fn type_ahead(&mut self, keys: &str) {
        self.keyboard.type_keys(keys);
        self.wake(vec![Cause::Input]);
    }

    /// The worktree file `name`, where the editor opens it.
    fn path_of(&self, name: &str) -> std::path::PathBuf {
        self.repo.workdir().unwrap().join(name)
    }

    /// Makes the next editor opened fail with `failure`.
    fn editor_fails(&self, failure: EditorFailure) {
        self.editor.fail_next(failure);
    }

    /// The files the editor has opened, in turn.
    fn opened(&self) -> Vec<Opened> {
        self.editor.opened()
    }

    /// Writes `contents` to the worktree file `name`, as an editor in the next pane does.
    fn write(&self, name: &str, contents: &str) {
        std::fs::write(self.repo.workdir().unwrap().join(name), contents).unwrap();
    }

    /// Deletes the worktree file `name`, as a shell in the next pane does.
    fn delete(&self, name: &str) {
        std::fs::remove_file(self.path_of(name)).unwrap();
    }

    /// Commits `files` on HEAD, as a shell in the next pane does.
    fn commit(&self, files: &[(&str, Option<&str>)], message: &str) {
        commit_files(&self.repo, files, message);
    }

    /// Moves HEAD's branch to `revision`, keeping the index and the worktree, as an
    /// amend or a `git reset --soft` in the next pane does.
    fn reset_to(&self, revision: &str) {
        let target = self.repo.revparse_single(revision).unwrap();
        self.repo
            .reset(&target, git2::ResetType::Soft, None)
            .unwrap();
    }

    /// Replaces HEAD's commit with one that commits `files` on its parent, as
    /// `git commit --amend` in the next pane does.
    fn amend(&self, files: &[(&str, Option<&str>)], message: &str) {
        self.reset_to("HEAD~1");
        self.commit(files, message);
    }

    /// Makes a branch called `name` at HEAD.
    fn branch(&self, name: &str) {
        let head = self.repo.head().unwrap().peel_to_commit().unwrap();
        self.repo.branch(name, &head, false).unwrap();
    }

    /// Points `refs/remotes/<remote>/<name>` at HEAD, as a fetch from `remote` does.
    fn remote_branch(&self, remote: &str, name: &str) {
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
    fn stash(&mut self, name: &str, message: &str) {
        self.write(name, message);
        self.repo.stash_save(&signature(), message, None).unwrap();
    }

    /// Moves the git directory aside, so the repository will not open.
    fn hide_the_repository(&self) {
        let root = self.repo.workdir().unwrap();
        std::fs::rename(root.join(".git"), root.join("hidden.git")).unwrap();
    }

    /// Puts back the git directory [`Self::hide_the_repository`] moved aside.
    fn restore_the_repository(&self) {
        let root = self.repo.workdir().unwrap();
        std::fs::rename(root.join("hidden.git"), root.join(".git")).unwrap();
    }

    /// Types `keys` and wakes the loop once for them and for a change the watch saw, as
    /// when both arrive while the loop is busy.
    fn press_as_the_repository_changes(&mut self, keys: &str) {
        self.keyboard.type_keys(keys);
        self.wake(vec![Cause::Input, Cause::Watch(Report::Changed)]);
    }

    /// Wakes the loop as the watch does when it sees the repository change.
    fn refresh(&mut self) {
        self.wake(vec![Cause::Watch(Report::Changed)]);
    }

    /// Wakes the loop as the watch does when it sees the index change and nothing else.
    fn index_changes(&mut self) {
        self.wake(vec![Cause::Watch(Report::IndexChanged)]);
    }

    /// Wakes the loop as the watch does when it could not start, for `reason`.
    fn watch_fails(&mut self, reason: &str) {
        let error = WatchError::Open(git2::Error::from_str(reason));
        self.wake(vec![Cause::Watch(Report::Unavailable(error))]);
    }

    /// Wakes the loop as the next minute does, with nothing else to tell it.
    fn tick(&mut self) {
        self.wake(Vec::new());
    }

    fn wake(&mut self, causes: Vec<Cause>) {
        self.screen
            .wake(&mut self.app, &mut self.shown, causes, NOW)
            .unwrap();
    }

    fn rows(&self) -> Vec<String> {
        let buffer = self.screen.backend().buffer();
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect()
            })
            .collect()
    }

    fn shows(&self, text: &str) -> bool {
        self.rows().iter().any(|row| row.contains(text))
    }

    /// The line of the screen `text` first shows on.
    fn line_of(&self, text: &str) -> Option<usize> {
        self.rows().iter().position(|row| row.contains(text))
    }

    /// The summary of the commit the graph has selected, or `None` on the WIP row.
    fn selected_commit(&self) -> Option<String> {
        match self.app.graph.row_at(self.app.graph.row()) {
            Row::Commit(commit) => Some(commit.summary.clone()),
            Row::Wip => None,
        }
    }

    /// The id of the ref the sidebar has selected, such as `refs/heads/main`.
    fn selected_ref(&self) -> Option<String> {
        match self.app.sidebar.entries().get(self.app.sidebar.row()) {
            Some(Entry::Ref { id, .. }) => Some(id.clone()),
            _ => None,
        }
    }

    fn footer(&self) -> String {
        self.rows().last().cloned().unwrap_or_default()
    }

    /// The screen, for a failed assertion to print.
    fn dump(&self) -> String {
        self.rows().iter().fold(String::new(), |mut dump, row| {
            writeln!(dump, "{row}").unwrap();
            dump
        })
    }
}

/// A repository whose last commit changes `a.txt` on lines 2 and 20 of its 30, two
/// hunks apart, and adds a line to `b.txt`.
fn two_files_changed() -> TempDir {
    let (dir, repo) = fixture();
    let lines: Vec<String> = (1..=30).map(|n| format!("line {n}\n")).collect();
    commit_files(
        &repo,
        &[("a.txt", Some(&lines.concat())), ("b.txt", Some("beta\n"))],
        "first",
    );
    let mut edited = lines;
    edited[1] = "LINE TWO\n".to_owned();
    edited[19] = "LINE TWENTY\n".to_owned();
    commit_files(
        &repo,
        &[
            ("a.txt", Some(&edited.concat())),
            ("b.txt", Some("beta\ngamma\n")),
        ],
        "second: edit both files",
    );

    dir
}

fn session() -> Session {
    Session::open(two_files_changed(), 150, 30)
}

#[test]
fn enter_on_a_commit_and_then_on_its_first_file_opens_that_files_diff() {
    let mut session = session();

    session.press("<enter><enter>");

    assert!(
        session.shows(" DIFF") && session.shows("LINE TWO") && session.shows(" 1/2 "),
        "{}",
        session.dump()
    );
}

#[test]
fn a_capital_j_in_the_diff_opens_the_next_files_diff() {
    let mut session = session();

    session.press("<enter><enter>J");

    assert!(
        session.shows("gamma") && session.shows(" 2/2 "),
        "{}",
        session.dump()
    );
}

#[test]
fn esc_backs_out_of_the_diff_to_the_files_and_then_to_the_graph() {
    let mut session = session();
    session.press("<enter><enter>");

    session.press("<esc>");
    let in_files = session.footer();
    session.press("<esc>");

    assert!(
        in_files.starts_with(" ? keys   j/k file   enter diff")
            && session
                .footer()
                .starts_with(" ? keys   j/k move   enter files")
            && !session.shows(" DIFF"),
        "{in_files}\n{}",
        session.dump()
    );
}

#[test]
fn q_backs_out_of_the_diff_and_the_files_and_then_quits() {
    let mut session = session();
    session.press("<enter><enter>");

    session.press("qq");
    let quit_early = session.app.quit;
    session.press("q");

    assert_eq!((quit_early, session.app.quit), (false, true));
}

#[test]
fn the_next_hunk_brings_the_second_change_to_the_top_of_the_diff() {
    let mut session = Session::open(two_files_changed(), 150, 12);
    session.press("<enter><enter>");

    session.press("}");

    assert!(
        session.rows()[2].contains("@@ -17,7 +17,7 @@"),
        "{}",
        session.dump()
    );
}

#[test]
fn ctrl_d_in_the_diff_moves_its_cursor_half_a_page() {
    let mut session = Session::open(two_files_changed(), 150, 12);
    session.press("<enter><enter>");

    session.press("<c-d>e");

    assert_eq!(session.opened()[0].line, Some(3));
}

#[test]
fn h_reaches_the_sidebar_and_esc_returns_to_the_graph() {
    let mut session = session();

    session.press("h");
    let in_sidebar = session.footer();
    session.press("<esc>");

    assert!(
        in_sidebar.starts_with(" ? keys   j/k move   enter show")
            && session
                .footer()
                .starts_with(" ? keys   j/k move   enter files"),
        "{in_sidebar}\n{}",
        session.dump()
    );
}

#[test]
fn l_from_the_graph_reaches_the_files_and_enter_opens_the_selected_one() {
    let mut session = session();

    session.press("lj<enter>");

    assert!(
        session.shows("gamma") && session.shows(" 2/2 "),
        "{}",
        session.dump()
    );
}

#[test]
fn the_key_list_opens_with_a_question_mark_and_the_next_key_only_closes_it() {
    let mut session = session();

    session.press("?");
    let opened = session.shows("Keys");
    session.press("j");

    assert_eq!(
        (opened, session.shows("Keys"), session.app.graph.row()),
        (true, false, 0)
    );
}

#[test]
fn a_key_that_does_nothing_else_still_closes_the_key_list() {
    let mut session = session();
    session.press("?");

    session.press("x");

    assert!(!session.shows("Keys"), "{}", session.dump());
}

#[test]
fn hiding_the_sidebar_from_the_diff_leaves_the_focus_on_the_diff() {
    let mut session = session();
    session.press("<enter><enter>h");

    session.press("[");

    assert!(
        session.footer().starts_with(" ? keys   j/k move"),
        "{}",
        session.dump()
    );
}

#[test]
fn hiding_the_detail_from_the_files_beside_a_diff_returns_to_the_diff() {
    let mut session = session();
    session.press("<enter><enter>l");

    session.press("]");

    assert!(
        session.footer().starts_with(" ? keys   j/k move"),
        "{}",
        session.dump()
    );
}
