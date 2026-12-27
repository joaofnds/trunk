mod action;
mod detail_view;
mod diff_view;
mod graph;
mod motion;
mod notices;
mod offers;
mod panes;
mod search;
mod shown;
mod sidebar;

use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;
use trunk_git::graph_layout::GraphCommit;
use trunk_git::refs::{Head, Refs};

use crate::detail::{Changeset, Detail, Selection};
use crate::diff::FileDiff;
use crate::rails::Glyphs;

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
use search::{Asked, Search};
use shown::ReadAt;
use sidebar::Sidebar;
pub use sidebar::{Entry, Section};

pub struct App {
    repo_name: String,
    head: String,
    pub sidebar: Sidebar,
    pub graph: Graph,
    pub detail: DetailView,
    pub diff: DiffView,
    panes: Panes,
    pub glyphs: Glyphs,
    refreshes: u64,
    help: bool,
    search: Search,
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
            refreshes: 0,
            help: false,
            search: Search::default(),
            notices: Notices::default(),
            quit: false,
        }
    }

    pub fn note(&mut self, notice: Notice) {
        self.notices.note(notice);
    }

    pub fn stop_following(&mut self, reason: String) {
        self.notices.stop_following(reason);
    }

    #[must_use]
    pub const fn not_following(&self) -> bool {
        self.notices.not_following()
    }

    #[must_use]
    pub fn notice(&self) -> Option<&Notice> {
        self.notices.newest()
    }

    pub fn reload(&mut self, refs: &Refs, commits: Vec<GraphCommit>, worktree_dirty: bool) {
        self.head = head_name(refs);
        self.sidebar.reload(refs);
        self.graph.reload(commits, worktree_dirty);
        self.refreshes += 1;
        self.notices.read_succeeded();
    }

    #[must_use]
    pub fn repo_name(&self) -> &str {
        &self.repo_name
    }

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

    #[must_use]
    pub fn prompt(&self) -> Option<&str> {
        self.search.prompt()
    }

    #[must_use]
    pub const fn searched(&self) -> bool {
        self.search.last().is_some()
    }

    #[must_use]
    pub fn detail_wanted(&self) -> Option<Selection> {
        if !self.panes.detail_shown() && !self.panes.diff_shown() {
            return None;
        }

        self.graph
            .selected()
            .filter(|selection| !self.detail.holds(selection, &self.now()))
    }

    pub fn show_detail(&mut self, selection: Selection, read: Result<Detail, TrunkError>) {
        if !self.detail.show(selection, self.now(), read) {
            self.panes.close_diff();
        }
    }

    #[must_use]
    pub fn diff_wanted(&self) -> Option<(Changeset, GitPath)> {
        self.open_change()
            .filter(|change| !self.diff.holds(change, &self.now()))
    }

    pub fn show_diff(
        &mut self,
        changeset: Changeset,
        path: GitPath,
        read: Result<FileDiff, TrunkError>,
    ) {
        self.diff.show((changeset, path), self.now(), read);
    }

    pub const fn dismiss_help(&mut self) {
        self.help = false;
    }

    pub fn apply(&mut self, action: Action, page: usize) -> Option<Job> {
        self.notices.key_pressed();

        if self.help {
            self.help = false;
            self.quit = action == Action::Quit;
            return None;
        }

        if self.search.prompt().is_some() {
            match self.search.apply_to_prompt(action) {
                Some(Asked::FirstMatch) => self.select_match(Direction::Forward),
                Some(Asked::Quit) => self.quit = true,
                None => {}
            }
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
            Action::Find if self.panes.focus() == Focus::Graph => self.search.open_prompt(),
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

    fn select_match(&mut self, direction: Direction) {
        if self.panes.focus() != Focus::Graph {
            return;
        }

        let Some(query) = self.search.last() else {
            return;
        };

        if !self.graph.select_match(query, direction) {
            self.note(Notice::NotFound(query.clone()));
        }
    }

    fn open(&mut self) {
        match self.panes.focus() {
            Focus::Sidebar => self.open_ref(),
            Focus::Graph => self.panes.enter_detail(),
            Focus::Detail if self.detail.selected().is_some() => self.panes.enter_diff(),
            Focus::Detail | Focus::Diff => {}
        }
    }

    fn open_ref(&mut self) {
        let Some(tip) = self.sidebar.selected_tip() else {
            return;
        };

        if self.graph.select_commit(tip) {
            self.panes.enter_graph();
        }
    }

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

    fn now(&self) -> ReadAt {
        ReadAt {
            refresh: self.refreshes,
            parents: self.graph.selected_parents().map(<[_]>::to_vec),
        }
    }

    fn open_diff(&self) -> Option<&FileDiff> {
        self.diff.of(&self.open_change()?)
    }

    fn open_change(&self) -> Option<(Changeset, GitPath)> {
        if !self.panes.diff_shown() {
            return None;
        }

        self.detail.selected_change()
    }
}

fn head_name(refs: &Refs) -> String {
    match &refs.head {
        Head::Branch(name) => name.to_string(),
        Head::Detached(_) | Head::OutsideBranches => "detached HEAD".to_owned(),
    }
}

#[cfg(test)]
mod tests;
