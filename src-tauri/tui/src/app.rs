//! What the screen shows and which row is selected, and how a key changes that.

mod action;
mod detail_view;
mod diff_view;
mod graph;
mod motion;
mod notices;
mod panes;
mod shown;
mod sidebar;

use trunk_git::error::TrunkError;
use trunk_git::refs::{Head, Refs};
use trunk_git::search::Query;
use trunk_git::types::GraphCommit;

use crate::detail::{Changeset, Detail, RepoPath, Selection};
use crate::diff::FileDiff;
use crate::rails::Glyphs;
use crate::staging::{Part, Staging};

pub use action::{Action, Edit, Job};
use detail_view::DetailView;
use diff_view::DiffView;
use graph::Graph;
pub use graph::Row;
pub use motion::Motion;
use motion::{Direction, half};
use notices::Notices;
pub use notices::{EditorFailure, NOT_FOLLOWING, Notice};
pub use panes::Focus;
use panes::Panes;
use sidebar::Sidebar;
pub use sidebar::{Entry, Section};

/// The repository as last read, and the view of it.
pub struct App {
    repo_name: String,
    head: String,
    pub sidebar: Sidebar,
    pub graph: Graph,
    pub detail: DetailView,
    pub diff: DiffView,
    panes: Panes,
    /// The characters the graph is drawn in, which depend on the terminal.
    pub glyphs: Glyphs,
    /// How many times the repository has been read again since the app opened, which
    /// tells a detail or diff read before the latest reload from one read after it.
    revision: u64,
    /// Whether the list of every key is open over the panes.
    help: bool,
    /// The query typed after `/`, while its prompt is open.
    prompt: Option<String>,
    /// What the last search looked for.
    last_search: Option<Query>,
    notices: Notices,
    pub quit: bool,
}

impl App {
    #[must_use]
    pub fn new(
        repo_name: String,
        refs: &Refs,
        commits: Vec<GraphCommit>,
        worktree_dirty: bool,
    ) -> Self {
        Self {
            repo_name,
            head: head_name(refs),
            sidebar: Sidebar::of(refs),
            graph: Graph::of(commits, worktree_dirty),
            detail: DetailView::default(),
            diff: DiffView::default(),
            panes: Panes::on_the_graph(),
            glyphs: Glyphs::Box,
            revision: 0,
            help: false,
            prompt: None,
            last_search: None,
            notices: Notices::default(),
            quit: false,
        }
    }

    /// Notes `notice` over the others, in place of one of its kind.
    pub fn note(&mut self, notice: Notice) {
        self.notices.note(notice);
    }

    /// Notes that changes on disk are no longer followed, for `reason`.
    pub fn stop_following(&mut self, reason: String) {
        self.notices.stop_following(reason);
    }

    #[must_use]
    pub const fn not_following(&self) -> bool {
        self.notices.not_following()
    }

    /// The newest notice in force.
    #[must_use]
    pub fn notice(&self) -> Option<&Notice> {
        self.notices.newest()
    }

    /// Takes the repository's refs and history as they are now, keeping the reader's
    /// place, and reads the shown detail and diff again.
    pub fn reload(&mut self, refs: &Refs, commits: Vec<GraphCommit>, worktree_dirty: bool) {
        self.head = head_name(refs);
        self.sidebar.reload(refs);
        self.graph.reload(commits, worktree_dirty);
        self.revision += 1;
        self.notices.read_succeeded();
    }

    #[must_use]
    pub fn repo_name(&self) -> &str {
        &self.repo_name
    }

    /// The checked-out branch's name, or "detached HEAD".
    #[must_use]
    pub fn head(&self) -> &str {
        &self.head
    }

    #[must_use]
    pub const fn focus(&self) -> Focus {
        self.panes.focus()
    }

    #[must_use]
    pub const fn sidebar_shown(&self) -> bool {
        self.panes.sidebar_shown()
    }

    #[must_use]
    pub const fn detail_shown(&self) -> bool {
        self.panes.detail_shown()
    }

    #[must_use]
    pub const fn diff_shown(&self) -> bool {
        self.panes.diff_shown()
    }

    #[must_use]
    pub const fn help_shown(&self) -> bool {
        self.help
    }

    /// The query typed so far, while the search prompt is open.
    #[must_use]
    pub fn prompt(&self) -> Option<&str> {
        self.prompt.as_deref()
    }

    /// Whether a search has run, so `n` and `N` have something to find.
    #[must_use]
    pub const fn searched(&self) -> bool {
        self.last_search.is_some()
    }

    /// The row whose detail the pane needs read, when the pane is shown and holds
    /// another row's.
    #[must_use]
    pub fn detail_wanted(&self) -> Option<Selection> {
        if !self.panes.detail_shown() {
            return None;
        }

        self.graph
            .selected()
            .filter(|selection| !self.detail.holds(selection, self.revision))
    }

    /// Shows `read` as the detail of `selection`, and closes the diff when the file it is
    /// of is no longer the selected one.
    pub fn show_detail(&mut self, selection: Selection, read: Result<Detail, TrunkError>) {
        if !self.detail.show(selection, self.revision, read) {
            self.panes.close_diff();
        }
    }

    /// The changes and file path whose diff needs read, when the diff is shown and holds
    /// another file's.
    #[must_use]
    pub fn diff_wanted(&self) -> Option<(Changeset, RepoPath)> {
        self.open_change()
            .filter(|change| !self.diff.holds(change, self.revision))
    }

    /// Shows `read` as the diff of `path` in `changeset`.
    pub fn show_diff(
        &mut self,
        changeset: Changeset,
        path: RepoPath,
        read: Result<FileDiff, TrunkError>,
    ) {
        self.diff.show((changeset, path), self.revision, read);
    }

    /// What staging offers where the focus is: the selected file while the files have it,
    /// the hunk under the cursor while the diff has it. A commit's file or a conflicted
    /// one is offered nothing.
    #[must_use]
    pub fn staging_offered(&self) -> Option<Staging> {
        let listed = self.detail.selected()?;
        let path = listed.file.path.clone();
        let part = match self.panes.focus() {
            Focus::Detail => Part::File(path),
            Focus::Diff => Part::Hunk(path, self.open_diff()?.hunk_at(self.diff.row())?.clone()),
            Focus::Sidebar | Focus::Graph => return None,
        };

        match listed.changeset {
            Changeset::Unstaged => Some(Staging::Stage(part)),
            Changeset::Staged => Some(Staging::Unstage(part)),
            Changeset::Commit(_) | Changeset::Conflicted => None,
        }
    }

    /// Closes the key list, if it is open.
    pub const fn dismiss_help(&mut self) {
        self.help = false;
    }

    /// Applies `action`, where a page is `page` rows of the focused pane, and returns the
    /// job it asks of the loop, if it asks one.
    pub fn apply(&mut self, action: Action, page: usize) -> Option<Job> {
        self.notices.key_pressed();

        if self.help {
            self.help = false;
            self.quit = action == Action::Quit;
            return None;
        }
        if let Some(query) = self.prompt.take() {
            self.apply_to_prompt(query, action);
            return None;
        }

        match action {
            Action::Refresh => return Some(Job::Refresh),
            Action::Edit => return self.edit().map(Job::Edit),
            Action::Stage | Action::Unstage => return self.staging_asked(action),
            Action::Help => self.help = true,
            Action::Quit => self.quit = true,
            Action::Back => {
                self.panes.back();
            }
            Action::Close => self.quit = !self.panes.back(),
            Action::Find if self.panes.focus() == Focus::Graph => self.prompt = Some(String::new()),
            Action::NextMatch => self.select_match(Direction::Forward),
            Action::PreviousMatch => self.select_match(Direction::Backward),
            Action::Find | Action::Type(_) | Action::Erase => {}
            Action::NextPane => self.panes.focus_next(Direction::Forward),
            Action::PreviousPane => self.panes.focus_next(Direction::Backward),
            Action::FocusLeft => self.panes.focus_beside(Direction::Backward),
            Action::FocusRight => self.panes.focus_beside(Direction::Forward),
            Action::ToggleSidebar => self.panes.toggle_sidebar(),
            Action::ToggleDetail => self.panes.toggle_detail(),
            Action::Open => self.open(),
            Action::Move(motion) => self.move_selection(motion, page),
            Action::HalfPageUp => self.move_selection(Motion::PageUp, half(page)),
            Action::HalfPageDown => self.move_selection(Motion::PageDown, half(page)),
            Action::NextFile => self.detail.move_by(Motion::Down, page),
            Action::PreviousFile => self.detail.move_by(Motion::Up, page),
            Action::NextHunk => self.select_hunk(Direction::Forward),
            Action::PreviousHunk => self.select_hunk(Direction::Backward),
        }

        None
    }

    /// Applies `action` to the open prompt, which holds `query`.
    fn apply_to_prompt(&mut self, mut query: String, action: Action) {
        match action {
            Action::Type(character) => {
                query.push(character);
                self.prompt = Some(query);
            }
            Action::Erase => {
                if query.pop().is_some() {
                    self.prompt = Some(query);
                }
            }
            Action::Open => self.search(&query),
            Action::Quit => self.quit = true,
            Action::Back => {}
            _ => self.prompt = Some(query),
        }
    }

    /// Looks for `query` in the graph, from the row below the selection round to the
    /// selection itself.
    fn search(&mut self, query: &str) {
        let Some(query) = Query::new(query) else {
            return;
        };

        self.last_search = Some(query);
        self.select_match(Direction::Forward);
    }

    /// Selects the next row the last search finds in `direction` from the selection, while
    /// the graph has the focus.
    fn select_match(&mut self, direction: Direction) {
        if self.panes.focus() != Focus::Graph {
            return;
        }
        let Some(query) = &self.last_search else {
            return;
        };

        if !self.graph.select_match(query, direction) {
            self.note(Notice::NotFound(query.clone()));
        }
    }

    /// The selected file to open in the editor, at the line under the diff's cursor when
    /// the diff is open, while the files or the diff have the focus.
    fn edit(&self) -> Option<Edit> {
        match self.panes.focus() {
            Focus::Detail | Focus::Diff => self.detail.selected().map(|listed| Edit {
                path: listed.file.path.clone(),
                line: self
                    .open_diff()
                    .and_then(|diff| diff.new_line_at(self.diff.row())),
            }),
            Focus::Sidebar | Focus::Graph => None,
        }
    }

    /// The staging `action` asks for, when it is the one offered.
    fn staging_asked(&self, action: Action) -> Option<Job> {
        let staging = self.staging_offered()?;
        let offered = match staging {
            Staging::Stage(_) => Action::Stage,
            Staging::Unstage(_) => Action::Unstage,
        };

        (offered == action).then_some(Job::Staging(staging))
    }

    /// Goes one level in: from a ref to its commit, from a commit to its files, and from a
    /// file to its diff.
    fn open(&mut self) {
        match self.panes.focus() {
            Focus::Sidebar => self.open_ref(),
            Focus::Graph => self.panes.enter_detail(),
            Focus::Detail if self.detail.selected().is_some() => self.panes.enter_diff(),
            Focus::Detail | Focus::Diff => {}
        }
    }

    /// Selects the sidebar ref's commit in the graph, when the graph holds it.
    fn open_ref(&mut self) {
        let Some(tip) = self.sidebar.selected_tip() else {
            return;
        };

        if self.graph.select_commit(tip) {
            self.panes.enter_graph();
        }
    }

    /// Moves the focused pane's selection by `motion`, where a page is `page` rows.
    fn move_selection(&mut self, motion: Motion, page: usize) {
        match self.panes.focus() {
            Focus::Graph => self.graph.move_by(motion, page),
            Focus::Sidebar => self.sidebar.move_by(motion, page),
            Focus::Detail => self.detail.move_by(motion, page),
            Focus::Diff => {
                if let Some(change) = self.open_change() {
                    self.diff.move_by(&change, motion, page);
                }
            }
        }
    }

    fn select_hunk(&mut self, direction: Direction) {
        if let Some(change) = self.open_change() {
            self.diff.select_hunk(&change, direction);
        }
    }

    /// The diff open on the selected file, once it is read.
    fn open_diff(&self) -> Option<&FileDiff> {
        self.diff.of(&self.open_change()?)
    }

    /// The changes and path of the file whose diff is open.
    fn open_change(&self) -> Option<(Changeset, RepoPath)> {
        if !self.panes.diff_shown() {
            return None;
        }

        self.detail.selected_change()
    }
}

/// The checked-out branch's name, or "detached HEAD".
fn head_name(refs: &Refs) -> String {
    match &refs.head {
        Head::Branch(name) => name.clone(),
        Head::Detached => "detached HEAD".to_owned(),
    }
}

#[cfg(test)]
mod tests;
