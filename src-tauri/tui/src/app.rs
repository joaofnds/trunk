//! What the screen shows and which row is selected, and how a key changes that.

mod notices;

use trunk_git::refs::{Head, Refs, RemoteTrackingBranch};
use trunk_git::search::{CommitText, Query};
use trunk_git::types::GraphCommit;

use std::collections::BTreeMap;

use crate::detail::{ChangedFile, Changeset, Detail, Listed, RepoPath, Selection};
use crate::diff::FileDiff;
use crate::rails::{self, Cell, Glyphs};
use crate::rows;
use crate::staging::{Part, Staging};

use notices::Notices;
pub use notices::{EditorFailure, NOT_FOLLOWING, Notice};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    Graph,
    Detail,
    /// The diff of a file in the detail pane, shown in the graph's place.
    Diff,
}

/// A move of a pane's selection, which stops at either end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Up,
    Down,
    Top,
    Bottom,
    PageUp,
    PageDown,
}

impl Motion {
    /// Where this move takes the selection at `current` among `len` rows, where a page is
    /// `page` rows.
    fn target(self, current: usize, len: usize, page: usize) -> usize {
        let last = len.saturating_sub(1);

        match self {
            Self::Up => current.saturating_sub(1),
            Self::Down => (current + 1).min(last),
            Self::Top => 0,
            Self::Bottom => last,
            Self::PageUp => current.saturating_sub(page),
            Self::PageDown => (current + page).min(last),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Moves the focused pane's selection.
    Move(Motion),
    HalfPageUp,
    HalfPageDown,
    /// Focuses the next shown pane to the right, wrapping round.
    NextPane,
    /// Focuses the next shown pane to the left, wrapping round.
    PreviousPane,
    /// Focuses the shown pane to the left, staying put at the leftmost.
    FocusLeft,
    /// Focuses the shown pane to the right, staying put at the rightmost.
    FocusRight,
    ToggleSidebar,
    ToggleDetail,
    Open,
    /// Selects the next of the detail's files, whose diff follows when it is open.
    NextFile,
    /// Selects the previous of the detail's files, whose diff follows when it is open.
    PreviousFile,
    /// Scrolls the diff to the next hunk's header.
    NextHunk,
    /// Scrolls the diff to the header of the hunk it is in, or else the one before.
    PreviousHunk,
    /// Backs out one level: closes the diff, else leaves the files or the sidebar for
    /// the centre pane.
    Back,
    /// Backs out as [`Action::Back`] does, and quits from the graph.
    Close,
    /// Asks to open the selected file in the editor.
    Edit,
    /// Asks to stage the selected file, when it is listed among the unstaged files.
    Stage,
    /// Asks to unstage the selected file, when it is listed among the staged files.
    Unstage,
    /// Asks to read the repository again.
    Refresh,
    /// Lists every key until the next key.
    Help,
    /// Opens the prompt for a search of the graph.
    Find,
    /// Types a character into the open prompt.
    Type(char),
    /// Erases the last character of the open prompt, closing it when there is none.
    Erase,
    /// Selects the next row the last search finds, below the selection.
    NextMatch,
    /// Selects the next row the last search finds, above the selection.
    PreviousMatch,
    Quit,
}

/// What the loop does for the reader before it takes their next key, as it needs the
/// terminal or the repository and would change what the next key acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    Edit(Edit),
    Staging(Staging),
    Refresh,
}

/// A file of the working tree to open in the editor, by its path from the root, at a
/// line of it when one is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub path: RepoPath,
    pub line: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Local,
    Remote,
    Tags,
    Stashes,
}

/// One line of the sidebar: the gap before a section, its heading, the remote a group
/// of remote branches tracks, or a ref.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Gap,
    Heading {
        section: Section,
        count: usize,
    },
    Remote(String),
    Ref {
        section: Section,
        /// What names the ref across reloads, where its label does not: its full ref
        /// name, or a stash's commit, since every new stash shifts the others' places.
        id: String,
        label: String,
        is_head: bool,
        /// The commit the ref opens, when it leads to one.
        tip: Option<String>,
        ahead: usize,
        behind: usize,
    },
}

impl Entry {
    fn id(&self) -> Option<&str> {
        match self {
            Self::Ref { id, .. } => Some(id),
            Self::Gap | Self::Heading { .. } | Self::Remote(_) => None,
        }
    }

    const fn plain(section: Section, id: String, label: String, tip: Option<String>) -> Self {
        Self::Ref {
            section,
            id,
            label,
            is_head: false,
            tip,
            ahead: 0,
            behind: 0,
        }
    }
}

/// One line of the graph: the WIP row, or a commit.
#[derive(Debug, Clone, Copy)]
pub enum Row<'a> {
    Wip,
    Commit(&'a GraphCommit),
}

/// A read shown in a pane: what it was read for, the revision of the repository it was
/// read from, and the read, which holds the error to show in its place when it failed.
#[derive(Debug)]
struct Shown<Key, Read> {
    of: Key,
    revision: u64,
    read: Result<Read, String>,
}

/// Which of the panes beside the graph are shown, and whether a diff covers the graph.
#[derive(Debug, Clone, Copy)]
struct Panes {
    sidebar: bool,
    detail: bool,
    diff: bool,
}

/// The repository as last read, and the view of it.
pub struct App {
    repo_name: String,
    head: String,
    sidebar: Vec<Entry>,
    commits: Vec<GraphCommit>,
    worktree_dirty: bool,
    /// Drawn from `commits`, so whatever replaces them draws it again.
    rails: Vec<Vec<Cell>>,
    pub focus: Focus,
    /// The characters the graph is drawn in, which depend on the terminal.
    pub glyphs: Glyphs,
    shown: Panes,
    /// How many times the repository has been read again since the app opened, which
    /// tells a detail or diff read before the latest reload from one read after it.
    revision: u64,
    /// The detail last read, for the row it was read for.
    detail: Option<Shown<Selection, Detail>>,
    /// The diff last read, for the changes and file path it was read for.
    diff: Option<Shown<(Changeset, RepoPath), FileDiff>>,
    pub graph_row: usize,
    pub sidebar_row: usize,
    /// The first row each pane shows, kept between frames so the view scrolls only as
    /// far as the selection needs.
    pub graph_offset: usize,
    pub sidebar_offset: usize,
    /// The first line of the detail pane shown, kept as the others are.
    pub detail_offset: usize,
    /// Which of the detail's files is selected.
    pub detail_file: usize,
    /// The line of the diff the cursor is on.
    pub diff_row: usize,
    /// The first line of the diff shown, kept as the others are. Drawing clamps it so
    /// the last screenful stays full.
    pub diff_offset: usize,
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
        let rails = rails::rasterize(&rows::nodes(&commits, worktree_dirty));
        let head = head_name(refs);
        let sidebar = entries(refs);
        let sidebar_row = first_ref(&sidebar);

        Self {
            repo_name,
            head,
            sidebar,
            commits,
            worktree_dirty,
            rails,
            focus: Focus::Graph,
            glyphs: Glyphs::Box,
            shown: Panes {
                sidebar: true,
                detail: true,
                diff: false,
            },
            help: false,
            prompt: None,
            last_search: None,
            revision: 0,
            detail: None,
            diff: None,
            graph_row: 0,
            sidebar_row,
            graph_offset: 0,
            sidebar_offset: 0,
            detail_offset: 0,
            detail_file: 0,
            diff_row: 0,
            diff_offset: 0,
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
        let selected = self.selection_at(self.graph_row);
        let (graph_row, sidebar_row) = (self.graph_row, self.sidebar_row);
        let place_among_commits = self
            .graph_row
            .saturating_sub(usize::from(self.worktree_dirty));
        let sidebar_ref = self
            .sidebar
            .get(self.sidebar_row)
            .and_then(Entry::id)
            .map(str::to_owned);

        self.head = head_name(refs);
        self.sidebar = entries(refs);
        self.rails = rails::rasterize(&rows::nodes(&commits, worktree_dirty));
        self.commits = commits;
        self.worktree_dirty = worktree_dirty;
        self.revision += 1;
        self.notices.read_succeeded();

        let last_row = self.row_count().saturating_sub(1);
        let same_place = place_among_commits + usize::from(self.worktree_dirty);
        self.graph_row = selected
            .and_then(|selection| self.row_of(&selection))
            .unwrap_or_else(|| same_place.min(last_row));
        self.sidebar_row = sidebar_ref
            .and_then(|id| {
                self.sidebar
                    .iter()
                    .position(|entry| entry.id() == Some(id.as_str()))
            })
            .unwrap_or_else(|| first_ref(&self.sidebar));

        self.graph_offset = kept_offset(self.graph_offset, graph_row, self.graph_row);
        self.sidebar_offset = kept_offset(self.sidebar_offset, sidebar_row, self.sidebar_row);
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
    pub fn sidebar(&self) -> &[Entry] {
        &self.sidebar
    }

    #[must_use]
    pub const fn sidebar_shown(&self) -> bool {
        self.shown.sidebar
    }

    #[must_use]
    pub const fn detail_shown(&self) -> bool {
        self.shown.detail
    }

    /// The row whose detail the pane needs read, when the pane is shown and holds
    /// another row's.
    #[must_use]
    pub fn detail_wanted(&self) -> Option<Selection> {
        if !self.shown.detail || self.graph_row >= self.row_count() {
            return None;
        }
        let selection = self.selection_at(self.graph_row)?;

        match &self.detail {
            Some(shown) if shown.of == selection && shown.revision == self.revision => None,
            _ => Some(selection),
        }
    }

    /// Shows `read` as the detail of `selection`. Another row's detail shows from its
    /// first line, with the diff closed, as the open diff was of a file of the row before.
    /// The same row's, read again, keeps the selected file, by its changes and path, and
    /// the scroll, and closes the diff when that file is no longer among the row's.
    pub fn show_detail(&mut self, selection: Selection, read: Result<Detail, String>) {
        let same_row = self
            .detail
            .as_ref()
            .is_some_and(|shown| shown.of == selection);
        let selected = self.selected_diff();

        self.detail = Some(Shown {
            of: selection,
            revision: self.revision,
            read,
        });

        if !same_row {
            self.detail_offset = 0;
            self.detail_file = 0;
            self.close_diff();
            return;
        }
        let Some((changeset, path)) = selected else {
            return;
        };
        if let Some(index) = self
            .detail_files()
            .iter()
            .position(|listed| listed.changeset == changeset && listed.file.path == path)
        {
            self.detail_file = index;
        } else {
            self.detail_file = self
                .detail_file
                .min(self.detail_files().len().saturating_sub(1));
            self.close_diff();
        }
    }

    /// The detail last shown, which is the selected row's once [`Self::detail_wanted`]
    /// is answered.
    #[must_use]
    pub fn detail(&self) -> Option<&Result<Detail, String>> {
        self.detail.as_ref().map(|shown| &shown.read)
    }

    /// The files the detail shown lists, or none when it holds an error.
    #[must_use]
    pub fn detail_files(&self) -> Vec<Listed<'_>> {
        match self.detail() {
            Some(Ok(detail)) => detail.files(),
            Some(Err(_)) | None => Vec::new(),
        }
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

    #[must_use]
    pub const fn help_shown(&self) -> bool {
        self.help
    }

    /// Closes the key list, if it is open.
    pub const fn dismiss_help(&mut self) {
        self.help = false;
    }

    #[must_use]
    pub const fn diff_shown(&self) -> bool {
        self.shown.diff
    }

    /// The selected file, which is the one whose diff is shown.
    #[must_use]
    pub fn diff_file(&self) -> Option<&ChangedFile> {
        self.selected_file().map(|listed| listed.file)
    }

    /// The selected file, with the changes its diff shows.
    #[must_use]
    pub fn selected_file(&self) -> Option<Listed<'_>> {
        self.detail_files().into_iter().nth(self.detail_file)
    }

    /// The changes and file path whose diff needs read, when the diff is shown and holds
    /// another file's.
    #[must_use]
    pub fn diff_wanted(&self) -> Option<(Changeset, RepoPath)> {
        if !self.shown.diff {
            return None;
        }
        let wanted = self.selected_diff()?;

        match &self.diff {
            Some(shown) if shown.of == wanted && shown.revision == self.revision => None,
            _ => Some(wanted),
        }
    }

    /// Shows `read` as the diff of `path` in `changeset`. Another file's diff shows from
    /// its first line; the same file's, read again, keeps the cursor and the scroll, the
    /// cursor on its last line should the diff have grown shorter.
    pub fn show_diff(
        &mut self,
        changeset: Changeset,
        path: RepoPath,
        read: Result<FileDiff, String>,
    ) {
        let of = (changeset, path);
        if self.diff.as_ref().is_none_or(|shown| shown.of != of) {
            self.diff_row = 0;
            self.diff_offset = 0;
        }
        let rows = read.as_ref().map_or(0, FileDiff::rows);
        self.diff_row = self.diff_row.min(rows.saturating_sub(1));

        self.diff = Some(Shown {
            of,
            revision: self.revision,
            read,
        });
    }

    /// The diff last shown, which is the selected file's once [`Self::diff_wanted`] is
    /// answered.
    #[must_use]
    pub fn diff(&self) -> Option<&Result<FileDiff, String>> {
        self.diff.as_ref().map(|shown| &shown.read)
    }

    /// The selected file to open in the editor, at the line under the diff's cursor when
    /// the diff is open, while the files or the diff have the focus.
    fn edit(&self) -> Option<Edit> {
        match self.focus {
            Focus::Detail | Focus::Diff => self.diff_file().map(|file| Edit {
                path: file.path.clone(),
                line: self.line_under_the_cursor(),
            }),
            Focus::Sidebar | Focus::Graph => None,
        }
    }

    /// What staging offers where the focus is: the selected file while the files have it,
    /// the hunk under the cursor while the diff has it. A commit's file or a conflicted
    /// one is offered nothing.
    #[must_use]
    pub fn staging_offered(&self) -> Option<Staging> {
        let listed = self.selected_file()?;
        let path = listed.file.path.clone();
        let part = match self.focus {
            Focus::Detail => Part::File(path),
            Focus::Diff => Part::Hunk(path, self.open_diff()?.hunk_at(self.diff_row)?.clone()),
            Focus::Sidebar | Focus::Graph => return None,
        };

        match listed.changeset {
            Changeset::Unstaged => Some(Staging::Stage(part)),
            Changeset::Staged => Some(Staging::Unstage(part)),
            Changeset::Commit(_) | Changeset::Conflicted => None,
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

    /// The changes and file path of the selected file's diff.
    fn selected_diff(&self) -> Option<(Changeset, RepoPath)> {
        let listed = self.selected_file()?;

        Some((listed.changeset, listed.file.path.clone()))
    }

    /// The line of the file under the open diff's cursor.
    fn line_under_the_cursor(&self) -> Option<u32> {
        self.open_diff()?.new_line_at(self.diff_row)
    }

    /// The diff open on the selected file, once it is read.
    fn open_diff(&self) -> Option<&FileDiff> {
        if !self.shown.diff {
            return None;
        }
        let selected = self.selected_diff()?;
        let shown = self.diff.as_ref().filter(|shown| shown.of == selected)?;

        shown.read.as_ref().ok()
    }

    #[must_use]
    pub const fn commit_count(&self) -> usize {
        self.commits.len()
    }

    /// The cells the rails take across every row.
    #[must_use]
    pub fn rails_width(&self) -> usize {
        self.rails.first().map_or(0, Vec::len)
    }

    /// The rail cells of row `index`.
    #[must_use]
    pub fn rails(&self, index: usize) -> &[Cell] {
        &self.rails[index]
    }

    #[must_use]
    pub fn row_count(&self) -> usize {
        self.commits.len() + usize::from(self.worktree_dirty)
    }

    #[must_use]
    pub fn row(&self, index: usize) -> Row<'_> {
        if self.worktree_dirty {
            index
                .checked_sub(1)
                .map_or(Row::Wip, |commit| Row::Commit(&self.commits[commit]))
        } else {
            Row::Commit(&self.commits[index])
        }
    }

    /// Applies `action`, where a page is `page` rows of the focused pane, and returns the
    /// job it asks of the loop, if it asks one.
    #[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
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
            Action::Find if self.focus == Focus::Graph => self.prompt = Some(String::new()),
            Action::NextMatch if self.focus == Focus::Graph => {
                self.select_match(Direction::Forward);
            }
            Action::PreviousMatch if self.focus == Focus::Graph => {
                self.select_match(Direction::Backward);
            }
            Action::Find
            | Action::NextMatch
            | Action::PreviousMatch
            | Action::Type(_)
            | Action::Erase => {}
            Action::Quit => self.quit = true,
            Action::NextPane => self.focus = self.next_pane(Direction::Forward),
            Action::PreviousPane => self.focus = self.next_pane(Direction::Backward),
            Action::FocusLeft => self.focus = self.pane_beside(Direction::Backward),
            Action::FocusRight => self.focus = self.pane_beside(Direction::Forward),
            Action::ToggleSidebar => {
                self.shown.sidebar = !self.shown.sidebar;
                if !self.shown.sidebar && self.focus == Focus::Sidebar {
                    self.focus = self.centre();
                }
            }
            Action::ToggleDetail => {
                self.shown.detail = !self.shown.detail;
                if !self.shown.detail && self.focus == Focus::Detail {
                    self.focus = self.centre();
                }
            }
            Action::Open => match self.focus {
                Focus::Sidebar => self.open_sidebar_entry(),
                Focus::Graph => {
                    self.shown.detail = true;
                    self.focus = Focus::Detail;
                }
                Focus::Detail if self.diff_file().is_some() => {
                    self.shown.diff = true;
                    self.focus = Focus::Diff;
                }
                Focus::Detail | Focus::Diff => {}
            },
            Action::Move(motion) => self.move_selection(motion, page),
            Action::HalfPageUp => self.move_selection(Motion::PageUp, half(page)),
            Action::HalfPageDown => self.move_selection(Motion::PageDown, half(page)),
            Action::NextFile => self.move_among_files(Motion::Down, page),
            Action::PreviousFile => self.move_among_files(Motion::Up, page),
            Action::NextHunk => {
                if let Some(start) = self.next_hunk_start() {
                    self.select_hunk(start);
                }
            }
            Action::PreviousHunk => {
                if let Some(start) = self.previous_hunk_start() {
                    self.select_hunk(start);
                }
            }
            Action::Back => {
                self.back();
            }
            Action::Close => {
                if !self.back() {
                    self.quit = true;
                }
            }
        }

        None
    }

    /// Moves the focused pane's selection by `motion`, where a page is `page` rows.
    fn move_selection(&mut self, motion: Motion, page: usize) {
        match self.focus {
            Focus::Graph => self.graph_row = motion.target(self.graph_row, self.row_count(), page),
            Focus::Sidebar => self.move_in_sidebar(motion, page),
            Focus::Detail => self.move_among_files(motion, page),
            Focus::Diff => {
                let rows = self.open_diff().map_or(0, FileDiff::rows);
                self.diff_row = motion.target(self.diff_row, rows, page);
            }
        }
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

    /// Selects the next row the last search finds in `direction` from the selection.
    fn select_match(&mut self, direction: Direction) {
        let Some(query) = &self.last_search else {
            return;
        };

        match self.next_match(query, direction) {
            Some(row) => self.graph_row = row,
            None => self.note(Notice::NotFound(query.clone())),
        }
    }

    /// The first row `query` matches in `direction` from the selection, wrapping round at
    /// either end of the graph and ending at the selection itself.
    fn next_match(&self, query: &Query, direction: Direction) -> Option<usize> {
        let rows = self.row_count();

        (1..=rows)
            .map(|steps| direction.wrapping(self.graph_row, steps, rows))
            .find(|&row| {
                matches!(self.row(row), Row::Commit(commit)
                    if !query.matches(&CommitText::from(commit)).is_empty())
            })
    }

    /// The shown pane beside the focused one in `direction`, wrapping round.
    fn next_pane(&self, direction: Direction) -> Focus {
        let panes = self.shown_panes();
        let current = self.focused_index(&panes);

        panes[direction.wrapping(current, 1, panes.len())]
    }

    /// The shown pane beside the focused one in `direction`, staying put at either edge.
    fn pane_beside(&self, direction: Direction) -> Focus {
        let panes = self.shown_panes();
        let current = self.focused_index(&panes);

        panes[direction.stopping(current, panes.len())]
    }

    /// The panes on screen, left to right.
    fn shown_panes(&self) -> Vec<Focus> {
        [
            (Focus::Sidebar, self.shown.sidebar),
            (self.centre(), true),
            (Focus::Detail, self.shown.detail),
        ]
        .into_iter()
        .filter(|&(_, is_shown)| is_shown)
        .map(|(pane, _)| pane)
        .collect()
    }

    fn focused_index(&self, panes: &[Focus]) -> usize {
        panes
            .iter()
            .position(|&pane| pane == self.focus)
            .unwrap_or(0)
    }

    /// Where the open diff's first hunk below the cursor starts.
    fn next_hunk_start(&self) -> Option<usize> {
        let starts = self.open_diff()?.hunk_starts();

        starts.into_iter().find(|&start| start > self.diff_row)
    }

    /// Where the open diff's last hunk above the cursor starts, which is the cursor's own
    /// hunk when the cursor is inside it.
    fn previous_hunk_start(&self) -> Option<usize> {
        let starts = self.open_diff()?.hunk_starts();

        starts.into_iter().rfind(|&start| start < self.diff_row)
    }

    /// Puts the cursor on the header of the hunk starting at `start`, scrolled to the top
    /// of the view.
    const fn select_hunk(&mut self, start: usize) {
        self.diff_row = start;
        self.diff_offset = start;
    }

    fn move_among_files(&mut self, motion: Motion, page: usize) {
        let files = self.detail_files().len();
        self.detail_file = motion.target(self.detail_file, files, page);
        if self.detail_file == 0 {
            self.detail_offset = 0;
        }
    }

    /// Backs out one level, and says whether there was one to back out of.
    const fn back(&mut self) -> bool {
        match self.focus {
            Focus::Graph => false,
            Focus::Sidebar => {
                self.focus = self.centre();
                true
            }
            Focus::Diff => {
                self.shown.diff = false;
                self.focus = Focus::Detail;
                true
            }
            Focus::Detail if self.shown.diff => {
                self.shown.diff = false;
                true
            }
            Focus::Detail => {
                self.focus = Focus::Graph;
                true
            }
        }
    }

    /// What graph row `row` stands for, when there is one.
    fn selection_at(&self, row: usize) -> Option<Selection> {
        if row >= self.row_count() {
            return None;
        }

        Some(match self.row(row) {
            Row::Wip => Selection::Wip,
            Row::Commit(commit) => Selection::Commit(commit.oid.clone()),
        })
    }

    /// The graph row standing for `selection`, when the history holds it.
    fn row_of(&self, selection: &Selection) -> Option<usize> {
        let first_commit = usize::from(self.worktree_dirty);

        match selection {
            Selection::Wip => self.worktree_dirty.then_some(0),
            Selection::Commit(oid) => self
                .commits
                .iter()
                .position(|commit| &commit.oid == oid)
                .map(|index| index + first_commit),
        }
    }

    /// Closes the diff, moving the focus to the files when the diff had it.
    const fn close_diff(&mut self) {
        self.shown.diff = false;
        if matches!(self.focus, Focus::Diff) {
            self.focus = Focus::Detail;
        }
    }

    /// The pane in the centre: the diff when one is open, else the graph.
    const fn centre(&self) -> Focus {
        if self.shown.diff {
            Focus::Diff
        } else {
            Focus::Graph
        }
    }

    /// Selects the sidebar entry's commit in the graph, when the graph holds it.
    fn open_sidebar_entry(&mut self) {
        let Some(Entry::Ref { tip: Some(tip), .. }) = self.sidebar.get(self.sidebar_row) else {
            return;
        };
        let Some(commit) = self.commits.iter().position(|commit| &commit.oid == tip) else {
            return;
        };

        self.graph_row = commit + usize::from(self.worktree_dirty);
        self.shown.diff = false;
        self.focus = Focus::Graph;
    }

    /// Moves among the refs only; a heading is never selected. A page is `page` lines,
    /// so it lands on the farthest ref the page reaches, or the next one when it reaches
    /// none.
    fn move_in_sidebar(&mut self, motion: Motion, page: usize) {
        let refs: Vec<usize> = self
            .sidebar
            .iter()
            .enumerate()
            .filter(|(_, entry)| matches!(entry, Entry::Ref { .. }))
            .map(|(index, _)| index)
            .collect();
        let Some(current) = refs.iter().position(|&index| index == self.sidebar_row) else {
            return;
        };

        let target = match motion {
            Motion::PageDown => {
                let line = self.sidebar_row + page;
                refs.iter()
                    .rposition(|&index| index <= line)
                    .filter(|&reached| reached > current)
                    .unwrap_or_else(|| Motion::Down.target(current, refs.len(), page))
            }
            Motion::PageUp => {
                let line = self.sidebar_row.saturating_sub(page);
                refs.iter()
                    .position(|&index| index >= line)
                    .filter(|&reached| reached < current)
                    .unwrap_or_else(|| Motion::Up.target(current, refs.len(), page))
            }
            Motion::Up | Motion::Down | Motion::Top | Motion::Bottom => {
                motion.target(current, refs.len(), page)
            }
        };
        self.sidebar_row = refs[target];
    }
}

/// A way through rows or panes: forward is down the graph and right across the panes.
#[derive(Clone, Copy)]
enum Direction {
    Forward,
    Backward,
}

impl Direction {
    /// The position `steps` from `from` this way among `len`, wrapping round at either end.
    const fn wrapping(self, from: usize, steps: usize, len: usize) -> usize {
        match self {
            Self::Forward => (from + steps) % len,
            Self::Backward => (from + len - steps) % len,
        }
    }

    /// The position one step from `from` this way among `len`, staying put at either end.
    fn stopping(self, from: usize, len: usize) -> usize {
        match self {
            Self::Forward => (from + 1).min(len - 1),
            Self::Backward => from.saturating_sub(1),
        }
    }
}

/// Half of `page`, and at least one row.
const fn half(page: usize) -> usize {
    if page > 1 { page / 2 } else { 1 }
}

/// Where a view that started at `offset` starts once a reload moved its selection from
/// row `before` to row `after`. A view at its top stays there, so what arrives above
/// shows; a scrolled one keeps the selection on its line.
const fn kept_offset(offset: usize, before: usize, after: usize) -> usize {
    if offset == 0 {
        return 0;
    }

    after.saturating_sub(before.saturating_sub(offset))
}

/// The sidebar's lines: each section that has refs, under a heading that counts them.
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn entries(refs: &Refs) -> Vec<Entry> {
    let local = refs
        .local
        .iter()
        .map(|branch| Entry::Ref {
            section: Section::Local,
            id: format!("refs/heads/{}", branch.name),
            label: branch.name.clone(),
            is_head: branch.is_head,
            tip: branch.tip.clone(),
            ahead: branch.ahead,
            behind: branch.behind,
        })
        .collect();
    let tags = refs
        .tags
        .iter()
        .map(|tag| {
            Entry::plain(
                Section::Tags,
                tag.name.clone(),
                tag.short_name.clone(),
                tag.tip.clone(),
            )
        })
        .collect();
    let stashes = refs
        .stashes
        .iter()
        .map(|stash| {
            let label = format!("stash@{{{}}} {}", stash.index, stash.message);
            Entry::plain(
                Section::Stashes,
                stash.oid.clone(),
                label,
                Some(stash.oid.clone()),
            )
        })
        .collect();

    let sections: [(Section, usize, Vec<Entry>); 4] = [
        (Section::Local, refs.local.len(), local),
        (
            Section::Remote,
            refs.remote.len(),
            remote_entries(&refs.remote),
        ),
        (Section::Tags, refs.tags.len(), tags),
        (Section::Stashes, refs.stashes.len(), stashes),
    ];
    let mut entries = Vec::new();
    for (section, count, lines) in sections {
        if count == 0 {
            continue;
        }
        if !entries.is_empty() {
            entries.push(Entry::Gap);
        }
        entries.push(Entry::Heading { section, count });
        entries.extend(lines);
    }

    entries
}

/// Remote branches under the remote each tracks, the remotes in name order.
fn remote_entries(branches: &[RemoteTrackingBranch]) -> Vec<Entry> {
    let mut by_remote: BTreeMap<&str, Vec<(&str, &RemoteTrackingBranch)>> = BTreeMap::new();
    for branch in branches {
        let (remote, label) = remote_and_label(branch);
        by_remote.entry(remote).or_default().push((label, branch));
    }

    let mut lines = Vec::new();
    for (remote, branches) in by_remote {
        lines.push(Entry::Remote(remote.to_owned()));
        lines.extend(branches.into_iter().map(|(label, branch)| {
            Entry::plain(
                Section::Remote,
                format!("refs/remotes/{}", branch.name),
                label.to_owned(),
                branch.tip.clone(),
            )
        }));
    }

    lines
}

/// The remote a branch is listed under, and its name there. The remote is the one
/// whose fetch writes the branch, which may hold a "/", and otherwise the name up to
/// its first "/", as for a fetch into a namespace no remote is named after.
fn remote_and_label(branch: &RemoteTrackingBranch) -> (&str, &str) {
    if let Some(remote) = branch.remote.as_deref()
        && let Some(label) = branch
            .name
            .strip_prefix(remote)
            .and_then(|rest| rest.strip_prefix('/'))
    {
        return (remote, label);
    }

    branch.name.split_once('/').unwrap_or(("", &branch.name))
}

/// The checked-out branch's name, or "detached HEAD".
fn head_name(refs: &Refs) -> String {
    match &refs.head {
        Head::Branch(name) => name.clone(),
        Head::Detached => "detached HEAD".to_owned(),
    }
}

fn first_ref(entries: &[Entry]) -> usize {
    entries
        .iter()
        .position(|entry| matches!(entry, Entry::Ref { .. }))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
