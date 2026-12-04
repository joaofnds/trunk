//! Whole journeys through the app, pressed key by key against a real repository through
//! the same key map, reads and drawing the terminal's loop runs.

use std::fmt::Write as _;

use git2::Repository;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use tempfile::TempDir;

use crate::app::App;
use crate::fixture::{commit_files, fixture, signature};
use crate::{keymap, loader, ui};

mod refresh;

const NOW_MINUTE: i64 = 30_000_000;

/// The app open on a repository, drawn on a test terminal after every key, as the
/// terminal's loop draws it.
struct Session {
    _dir: TempDir,
    /// The repository as a shell in the next pane writes it.
    repo: Repository,
    shown: loader::Repo,
    app: App,
    terminal: Terminal<TestBackend>,
}

impl Session {
    fn open(dir: TempDir, width: u16, height: u16) -> Self {
        let (app, shown) = loader::open(dir.path()).unwrap();
        let mut session = Self {
            repo: Repository::open(dir.path()).unwrap(),
            _dir: dir,
            shown,
            app,
            terminal: Terminal::new(TestBackend::new(width, height)).unwrap(),
        };
        session.draw();

        session
    }

    /// Presses `keys` in turn: each character is its key, and `<enter>`, `<esc>` and
    /// `<c-d>` name the others.
    fn press(&mut self, keys: &str) {
        for key in parse(keys) {
            let size = self.terminal.size().unwrap();
            keymap::press(&mut self.app, key, Rect::new(0, 0, size.width, size.height));
            self.draw();
        }
    }

    /// Writes `contents` to the worktree file `name`, as an editor in the next pane does.
    fn write(&self, name: &str, contents: &str) {
        std::fs::write(self.repo.workdir().unwrap().join(name), contents).unwrap();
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

    /// Reads the repository again, as the app does when it sees it change.
    fn refresh(&mut self) {
        self.shown.reload(&mut self.app).unwrap();
        self.draw();
    }

    fn draw(&mut self) {
        self.shown.show_wanted(&mut self.app);
        self.terminal
            .draw(|frame| ui::draw(frame, &mut self.app, NOW_MINUTE))
            .unwrap();
    }

    fn rows(&self) -> Vec<String> {
        let buffer = self.terminal.backend().buffer();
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

fn parse(keys: &str) -> Vec<KeyEvent> {
    let mut events = Vec::new();
    let mut rest = keys;
    while let Some(character) = rest.chars().next() {
        let named = [
            ("<enter>", KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
            ("<esc>", KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
            (
                "<c-d>",
                KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL),
            ),
        ]
        .into_iter()
        .find(|(name, _)| rest.starts_with(name));
        if let Some((name, event)) = named {
            events.push(event);
            rest = &rest[name.len()..];
        } else {
            let modifiers = if character.is_uppercase() {
                KeyModifiers::SHIFT
            } else {
                KeyModifiers::NONE
            };
            events.push(KeyEvent::new(KeyCode::Char(character), modifiers));
            rest = &rest[character.len_utf8()..];
        }
    }

    events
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
fn ctrl_d_in_the_diff_scrolls_it_half_a_page() {
    let mut session = Session::open(two_files_changed(), 150, 12);
    session.press("<enter><enter>");

    session.press("<c-d>");

    assert!(session.rows()[2].contains("line 3"), "{}", session.dump());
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
        (opened, session.shows("Keys"), session.app.graph_row),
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
        session.footer().starts_with(" ? keys   j/k scroll"),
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
        session.footer().starts_with(" ? keys   j/k scroll"),
        "{}",
        session.dump()
    );
}
