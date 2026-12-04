//! What the screen shows and which row is selected, and how a key changes that.

use trunk_git::types::GraphCommit;

use std::collections::BTreeMap;
use std::process::ExitStatus;
use std::{fmt, mem};

use crate::detail::{ChangedFile, Changeset, Detail, Listed, RepoPath, Selection};
use crate::diff::FileDiff;
use crate::rails::{self, Cell, Glyphs};
use crate::rows;
use crate::search::Pattern;
use crate::staging::{Part, Refusal, Staging};

use crate::sidebar::{Head, Refs, RemoteBranch};

/// What the footer says in place of the keys, until what caused it is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// The repository would not read again, so the app shows it as it last read.
    ReadFailed(String),
    /// Changes on disk will not be followed.
    NotFollowing(String),
    /// The path asked to edit is not a file in the working tree, as a deleted file's is
    /// not, so no editor opened.
    NotAFile(RepoPath),
    EditorFailed(EditorFailure),
    /// The changes asked to move stayed where they were.
    NotStaged(Staging, Refusal),
    /// No commit in the graph holds what the search looked for.
    NotFound(Pattern),
}

impl fmt::Display for Notice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadFailed(reason) => {
                write!(formatter, "could not read the repository: {reason}")
            }
            Self::NotFollowing(reason) => write!(formatter, "not following changes: {reason}"),
            Self::NotAFile(path) => write!(formatter, "{path} is not a file in the working tree"),
            Self::EditorFailed(EditorFailure::Start(reason)) => {
                write!(formatter, "could not start the editor: {reason}")
            }
            Self::EditorFailed(EditorFailure::Exit(status)) => {
                write!(formatter, "the editor ended with {status}")
            }
            Self::NotStaged(staging, refusal) => {
                write!(formatter, "could not {staging}: {refusal}")
            }
            Self::NotFound(pattern) => write!(formatter, "no commit matches \"{pattern}\""),
        }
    }
}

impl Notice {
    /// Whether the notice tells of something the last key did, so the next key ends it,
    /// where the others hold for as long as what caused them does.
    const fn ends_with_the_next_key(&self) -> bool {
        match self {
            Self::NotAFile(_) | Self::EditorFailed(_) | Self::NotStaged(..) | Self::NotFound(_) => {
                true
            }
            Self::ReadFailed(_) | Self::NotFollowing(_) => false,
        }
    }
}

/// How an editor the terminal was handed to failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorFailure {
    /// It would not start, for the reason given.
    Start(String),
    /// It ended with this status, other than success.
    Exit(ExitStatus),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    Graph,
    Detail,
    /// The diff of a file in the detail pane, shown in the graph's place.
    Diff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Top,
    Bottom,
    PageUp,
    PageDown,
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

/// What the reader asked of the loop that the app cannot do itself, each kept until the
/// loop takes it.
#[derive(Debug, Default)]
struct Asked {
    /// The job to run before the next key.
    job: Option<Job>,
    /// Whether to read the repository again.
    refresh: bool,
}

/// What the loop does for the reader before it takes their next key, as it needs the
/// terminal or the repository and would change what the next key acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    Edit(Edit),
    Staging(Staging),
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
    pattern: Option<Pattern>,
    /// Every notice still in force, oldest first. The footer shows the newest.
    notices: Vec<Notice>,
    asked: Asked,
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
            pattern: None,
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
            notices: Vec::new(),
            asked: Asked::default(),
            quit: false,
        }
    }

    /// Notes `notice` over the others, in place of one of its kind.
    pub fn note(&mut self, notice: Notice) {
        self.notices
            .retain(|noted| mem::discriminant(noted) != mem::discriminant(&notice));

        self.notices.push(notice);
    }

    /// The newest notice in force.
    #[must_use]
    pub fn notice(&self) -> Option<&Notice> {
        self.notices.last()
    }

    /// Takes the job the reader asked the loop for, if they asked for one.
    pub const fn take_job(&mut self) -> Option<Job> {
        self.asked.job.take()
    }

    /// Takes whether the reader asked to read the repository again.
    pub const fn take_refresh(&mut self) -> bool {
        mem::replace(&mut self.asked.refresh, false)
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
        self.notices
            .retain(|notice| !matches!(notice, Notice::ReadFailed(_)));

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
        self.pattern.is_some()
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

    /// Applies `action`, where a page is `page` rows of the focused pane.
    pub fn apply(&mut self, action: Action, page: usize) {
        self.notices
            .retain(|notice| !notice.ends_with_the_next_key());

        if self.help {
            self.help = false;
            self.quit = action == Action::Quit;
            return;
        }
        if let Some(query) = self.prompt.take() {
            self.apply_to_prompt(query, action);
            return;
        }
        match action {
            Action::Help => self.help = true,
            Action::Find if self.focus == Focus::Graph => self.prompt = Some(String::new()),
            Action::NextMatch if self.focus == Focus::Graph => self.select_match(true),
            Action::PreviousMatch if self.focus == Focus::Graph => self.select_match(false),
            Action::Find
            | Action::NextMatch
            | Action::PreviousMatch
            | Action::Type(_)
            | Action::Erase => {}
            Action::Quit => self.quit = true,
            Action::Refresh => self.asked.refresh = true,
            Action::Edit => self.asked.job = self.edit().map(Job::Edit),
            Action::Stage | Action::Unstage => self.asked.job = self.staging_asked(action),
            Action::NextPane => self.focus = self.next_pane(true),
            Action::PreviousPane => self.focus = self.next_pane(false),
            Action::FocusLeft => self.focus = self.pane_beside(false),
            Action::FocusRight => self.focus = self.pane_beside(true),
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
            Action::HalfPageUp => self.apply(Action::PageUp, half(page)),
            Action::HalfPageDown => self.apply(Action::PageDown, half(page)),
            Action::NextFile => self.move_among_files(Action::Down, page),
            Action::PreviousFile => self.move_among_files(Action::Up, page),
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
            Action::Up
            | Action::Down
            | Action::Top
            | Action::Bottom
            | Action::PageUp
            | Action::PageDown => match self.focus {
                Focus::Graph => {
                    self.graph_row = moved(self.graph_row, action, self.row_count(), page);
                }
                Focus::Sidebar => self.move_in_sidebar(action, page),
                Focus::Detail => self.move_among_files(action, page),
                Focus::Diff => {
                    let rows = self.open_diff().map_or(0, FileDiff::rows);
                    self.diff_row = moved(self.diff_row, action, rows, page);
                }
            },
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
        let Some(pattern) = Pattern::new(query) else {
            return;
        };

        self.pattern = Some(pattern);
        self.select_match(true);
    }

    /// Selects the next row the last search finds, below the selection or else above it.
    fn select_match(&mut self, downward: bool) {
        let Some(pattern) = &self.pattern else {
            return;
        };

        match self.next_match(pattern, downward) {
            Some(row) => self.graph_row = row,
            None => self.note(Notice::NotFound(pattern.clone())),
        }
    }

    /// The first row `pattern` finds below the selection, or else above it, wrapping round
    /// at the end of the graph and ending at the selection itself.
    fn next_match(&self, pattern: &Pattern, downward: bool) -> Option<usize> {
        let rows = self.row_count();
        let row_at = |step| {
            if downward {
                (self.graph_row + step) % rows
            } else {
                (self.graph_row + rows - step) % rows
            }
        };

        (1..=rows)
            .map(row_at)
            .find(|&row| matches!(self.row(row), Row::Commit(commit) if pattern.finds(commit)))
    }

    /// The shown pane beside the focused one, to the right or else to the left, wrapping
    /// round.
    fn next_pane(&self, rightward: bool) -> Focus {
        let panes = self.shown_panes();
        let current = self.focused_index(&panes);
        let steps = if rightward { 1 } else { panes.len() - 1 };

        panes[(current + steps) % panes.len()]
    }

    /// The shown pane beside the focused one, to the right or else to the left, staying
    /// put at either edge.
    fn pane_beside(&self, rightward: bool) -> Focus {
        let panes = self.shown_panes();
        let current = self.focused_index(&panes);
        let beside = if rightward {
            (current + 1).min(panes.len() - 1)
        } else {
            current.saturating_sub(1)
        };

        panes[beside]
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

    fn move_among_files(&mut self, action: Action, page: usize) {
        let files = self.detail_files().len();
        self.detail_file = moved(self.detail_file, action, files, page);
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
    fn move_in_sidebar(&mut self, action: Action, page: usize) {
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

        let target = match action {
            Action::PageDown => {
                let line = self.sidebar_row + page;
                refs.iter()
                    .rposition(|&index| index <= line)
                    .filter(|&reached| reached > current)
                    .unwrap_or_else(|| moved(current, Action::Down, refs.len(), page))
            }
            Action::PageUp => {
                let line = self.sidebar_row.saturating_sub(page);
                refs.iter()
                    .position(|&index| index >= line)
                    .filter(|&reached| reached < current)
                    .unwrap_or_else(|| moved(current, Action::Up, refs.len(), page))
            }
            _ => moved(current, action, refs.len(), page),
        };
        self.sidebar_row = refs[target];
    }
}

/// Half of `page`, and at least one row.
const fn half(page: usize) -> usize {
    if page > 1 { page / 2 } else { 1 }
}

/// `current` moved by `action` within `0..len`, stopping at either end.
fn moved(current: usize, action: Action, len: usize, page: usize) -> usize {
    let last = len.saturating_sub(1);
    match action {
        Action::Up => current.saturating_sub(1),
        Action::Down => (current + 1).min(last),
        Action::Top => 0,
        Action::Bottom => last,
        Action::PageUp => current.saturating_sub(page),
        Action::PageDown => (current + page).min(last),
        Action::NextPane
        | Action::PreviousPane
        | Action::FocusLeft
        | Action::FocusRight
        | Action::ToggleSidebar
        | Action::ToggleDetail
        | Action::Open
        | Action::HalfPageUp
        | Action::HalfPageDown
        | Action::NextFile
        | Action::PreviousFile
        | Action::NextHunk
        | Action::PreviousHunk
        | Action::Back
        | Action::Close
        | Action::Edit
        | Action::Stage
        | Action::Unstage
        | Action::Refresh
        | Action::Help
        | Action::Find
        | Action::Type(_)
        | Action::Erase
        | Action::NextMatch
        | Action::PreviousMatch
        | Action::Quit => current,
    }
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
                format!("refs/tags/{}", tag.name),
                tag.name.clone(),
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
                stash.tip.clone(),
                label,
                Some(stash.tip.clone()),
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
fn remote_entries(branches: &[RemoteBranch]) -> Vec<Entry> {
    let mut by_remote: BTreeMap<&str, Vec<&RemoteBranch>> = BTreeMap::new();
    for branch in branches {
        by_remote.entry(&branch.remote).or_default().push(branch);
    }

    let mut lines = Vec::new();
    for (remote, branches) in by_remote {
        lines.push(Entry::Remote(remote.to_owned()));
        lines.extend(branches.into_iter().map(|branch| {
            Entry::plain(
                Section::Remote,
                format!("refs/remotes/{remote}/{}", branch.name),
                branch.name.clone(),
                branch.tip.clone(),
            )
        }));
    }

    lines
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
mod tests {
    use trunk_git::types::GraphCommit;

    use super::{Action, App, Edit, EditorFailure, Entry, Focus, Job, Notice, Section};
    use crate::detail::{
        ChangedFile, Changes, Changeset, Commit, Detail, RepoPath, Selection, Status, Uncommitted,
    };
    use crate::diff::{DiffLine, FileDiff, Hunk, Origin};
    use crate::fake_editor::exited_with;
    use crate::fixture::graph_commit;
    use crate::search::Pattern;
    use crate::sidebar::{Branch, Head, Refs, RemoteBranch, Stash, Tag};
    use crate::staging::{Part, Staging};

    fn commit(oid: &str, parents: &[&str]) -> GraphCommit {
        GraphCommit {
            oid: oid.to_owned(),
            short_oid: oid.to_owned(),
            summary: format!("commit {oid}"),
            body: None,
            author_name: "Ada Lovelace".to_owned(),
            author_email: String::new(),
            author_timestamp: 1,
            parent_oids: parents.iter().map(|&p| p.to_owned()).collect(),
            column: 0,
            color_index: 0,
            edges: Vec::new(),
            refs: Vec::new(),
            is_head: false,
            is_merge: false,
            is_branch_tip: false,
            is_stash: false,
            in_head_chain: true,
            lane_ref: None,
        }
    }

    fn app() -> App {
        let (refs, commits) = main_at_c();

        App::new("repo".to_owned(), &refs, commits, false)
    }

    /// [`app`] with uncommitted changes in its worktree, so the WIP row above `c` is
    /// selected.
    fn wip_app() -> App {
        let (refs, commits) = main_at_c();

        App::new("repo".to_owned(), &refs, commits, true)
    }

    /// `main` at `c`, on `b`, on `a`, which `v1` tags.
    fn main_at_c() -> (Refs, Vec<GraphCommit>) {
        let refs = Refs {
            head: Head::Branch("main".to_owned()),
            local: vec![Branch {
                name: "main".to_owned(),
                is_head: true,
                tip: Some("c".to_owned()),
                ahead: 0,
                behind: 0,
            }],
            tags: vec![Tag {
                name: "v1".to_owned(),
                tip: Some("a".to_owned()),
            }],
            ..Refs::default()
        };
        let commits = vec![commit("c", &["b"]), commit("b", &["a"]), commit("a", &[])];

        (refs, commits)
    }

    /// The app on five commits, top to bottom "feat: draw the graph", "fix: the footer",
    /// "docs: the readme", "fix: the scroll" and "feat: first".
    fn search_app() -> App {
        let commits = vec![
            graph_commit("e0", "feat: draw the graph"),
            graph_commit("d0", "fix: the footer"),
            graph_commit("c0", "docs: the readme"),
            graph_commit("b0", "fix: the scroll"),
            graph_commit("a0", "feat: first"),
        ];

        App::new("repo".to_owned(), &Refs::default(), commits, false)
    }

    /// Opens the search prompt, types `query` and confirms it, as `/`, the query and
    /// enter do.
    fn search(app: &mut App, query: &str) {
        app.apply(Action::Find, 10);
        query
            .chars()
            .for_each(|character| app.apply(Action::Type(character), 10));
        app.apply(Action::Open, 10);
    }

    macro_rules! search_cases {
        ($($name:ident: [$($before:expr),*], $query:expr, [$($after:expr),*] => $row:expr,)*) => {$(
            #[test]
            fn $name() {
                let mut app = search_app();
                $(app.apply($before, 10);)*

                search(&mut app, $query);
                $(app.apply($after, 10);)*

                assert_eq!(app.graph_row, $row);
            }
        )*};
    }

    search_cases! {
        a_search_selects_the_first_match_below_the_selection: [], "fix", [] => 1,
        a_search_starts_below_the_selected_row: [Action::Down], "fix", [] => 3,
        a_search_from_the_last_match_wraps_round_to_the_first: [Action::Bottom], "fix", [] => 1,
        a_search_with_no_match_keeps_the_selection: [Action::Down, Action::Down], "nothing", [] => 2,
        n_selects_the_next_match_below: [], "fix", [Action::NextMatch] => 3,
        n_from_the_last_match_wraps_round_to_the_first: [], "fix", [Action::NextMatch, Action::NextMatch] => 1,
        capital_n_selects_the_previous_match_above: [], "fix", [Action::NextMatch, Action::PreviousMatch] => 1,
        capital_n_from_the_first_match_wraps_round_to_the_last: [], "fix", [Action::PreviousMatch] => 3,
        capital_n_steps_up_one_match_rather_than_down: [], "the", [Action::PreviousMatch] => 0,
    }

    #[test]
    fn a_search_finds_the_selected_row_when_no_other_matches() {
        let mut app = search_app();
        app.apply(Action::Down, 10);

        search(&mut app, "footer");

        assert_eq!((app.graph_row, app.notice()), (1, None));
    }

    #[test]
    fn n_before_any_search_keeps_the_selection() {
        let mut app = search_app();

        app.apply(Action::NextMatch, 10);

        assert_eq!(app.graph_row, 0);
    }

    #[test]
    fn esc_closes_the_prompt_and_leaves_n_to_find_the_last_search() {
        let mut app = search_app();
        search(&mut app, "fix");
        app.apply(Action::Find, 10);
        app.apply(Action::Type('x'), 10);

        app.apply(Action::Back, 10);
        app.apply(Action::NextMatch, 10);

        assert_eq!((app.prompt(), app.graph_row), (None, 3));
    }

    macro_rules! prompt_cases {
        ($($name:ident: [$($action:expr),*] => $prompt:expr,)*) => {$(
            #[test]
            fn $name() {
                let mut app = search_app();

                $(app.apply($action, 10);)*

                assert_eq!(app.prompt(), $prompt);
            }
        )*};
    }

    prompt_cases! {
        erasing_takes_the_last_character_off_the_query:
            [Action::Find, Action::Type('a'), Action::Type('b'), Action::Erase] => Some("a"),
        erasing_an_empty_query_closes_the_prompt: [Action::Find, Action::Erase] => None,
        a_slash_outside_the_graph_opens_no_prompt: [Action::FocusRight, Action::Find] => None,
        moving_while_the_prompt_is_open_keeps_it_open: [Action::Find, Action::Down] => Some(""),
    }

    #[test]
    fn quitting_while_the_prompt_is_open_quits() {
        let mut app = search_app();
        app.apply(Action::Find, 10);

        app.apply(Action::Quit, 10);

        assert!(app.quit);
    }

    #[test]
    fn a_search_with_no_match_says_so_until_the_next_key() {
        let mut app = search_app();

        search(&mut app, "Nothing");
        let said = app.notice().cloned();
        app.apply(Action::Down, 10);

        assert_eq!(
            (said, app.notice()),
            (
                Some(Notice::NotFound(Pattern::new("Nothing").unwrap())),
                None
            )
        );
    }

    macro_rules! outside_the_graph_cases {
        ($($name:ident: $action:expr,)*) => {$(
            #[test]
            fn $name() {
                let mut app = search_app();
                search(&mut app, "fix");
                app.apply(Action::FocusRight, 10);

                app.apply($action, 10);

                assert_eq!(app.graph_row, 1);
            }
        )*};
    }

    outside_the_graph_cases! {
        n_outside_the_graph_keeps_the_selection: Action::NextMatch,
        capital_n_outside_the_graph_keeps_the_selection: Action::PreviousMatch,
    }

    #[test]
    fn typing_after_a_slash_builds_the_query() {
        let mut app = search_app();
        app.apply(Action::Find, 10);

        app.apply(Action::Type('f'), 10);
        app.apply(Action::Type('i'), 10);

        assert_eq!(app.prompt(), Some("fi"));
    }

    #[test]
    fn moving_down_stops_at_the_last_row() {
        let mut app = app();

        for _ in 0..5 {
            app.apply(Action::Down, 10);
        }

        assert_eq!(app.graph_row, 2);
    }

    #[test]
    fn a_page_up_moves_by_a_page_and_stops_at_the_top() {
        let mut app = app();
        app.apply(Action::Bottom, 10);

        app.apply(Action::PageUp, 1);
        let one_page_up = app.graph_row;
        app.apply(Action::PageUp, 10);

        assert_eq!((one_page_up, app.graph_row), (1, 0));
    }

    #[test]
    fn opening_a_tag_selects_its_commit_in_the_graph() {
        let mut app = app();
        app.apply(Action::PreviousPane, 10);
        app.apply(Action::Down, 10);

        app.apply(Action::Open, 10);

        assert_eq!((app.focus, app.graph_row), (Focus::Graph, 2));
    }

    #[test]
    fn moving_in_the_sidebar_skips_the_gap_and_heading_between_sections() {
        let mut app = app();
        app.apply(Action::PreviousPane, 10);

        app.apply(Action::Down, 10);

        assert!(
            matches!(&app.sidebar[app.sidebar_row], Entry::Ref { label, .. } if label == "v1"),
            "{:?}",
            app.sidebar[app.sidebar_row]
        );
    }

    /// The sidebar `0 LOCAL, 1 a, 2 b, 3 gap, 4 TAGS, 5 t1 .. 9 t5`, focused on `a`.
    fn sidebar_app() -> App {
        let branch = |name: &str| Branch {
            name: name.to_owned(),
            is_head: false,
            tip: None,
            ahead: 0,
            behind: 0,
        };
        let tag = |name: String| Tag { name, tip: None };
        let refs = Refs {
            local: vec![branch("a"), branch("b")],
            tags: (1..=5).map(|n| tag(format!("t{n}"))).collect(),
            ..Refs::default()
        };
        let mut app = App::new("repo".to_owned(), &refs, Vec::new(), false);
        app.apply(Action::PreviousPane, 10);
        app
    }

    fn selected(app: &App) -> &str {
        match &app.sidebar[app.sidebar_row] {
            Entry::Ref { label, .. } => label,
            other => panic!("a non-ref is selected: {other:?}"),
        }
    }

    #[test]
    fn a_sidebar_page_down_moves_a_screen_of_lines_not_of_refs() {
        let mut app = sidebar_app();

        app.apply(Action::PageDown, 4);

        assert_eq!(selected(&app), "t1");
    }

    #[test]
    fn a_sidebar_page_up_moves_a_screen_of_lines_not_of_refs() {
        let mut app = sidebar_app();
        app.apply(Action::Bottom, 10);

        app.apply(Action::PageUp, 5);

        assert_eq!(selected(&app), "t1");
    }

    #[test]
    fn a_sidebar_page_that_lands_between_refs_still_moves() {
        let mut app = sidebar_app();
        app.apply(Action::Down, 10);

        app.apply(Action::PageDown, 1);

        assert_eq!(selected(&app), "t1");
    }

    #[test]
    fn half_a_page_moves_half_the_rows_a_page_holds_and_at_least_one() {
        let mut app = app();

        app.apply(Action::HalfPageDown, 4);
        let down = app.graph_row;
        app.apply(Action::HalfPageUp, 1);

        assert_eq!((down, app.graph_row), (2, 1));
    }

    #[test]
    fn the_key_list_closes_on_the_next_key_which_does_nothing_else() {
        let mut app = app();

        app.apply(Action::Help, 10);
        let opened = app.help_shown();
        app.apply(Action::Down, 10);

        assert_eq!((opened, app.help_shown(), app.graph_row), (true, false, 0));
    }

    #[test]
    fn quitting_from_the_key_list_quits() {
        let mut app = app();
        app.apply(Action::Help, 10);

        app.apply(Action::Quit, 10);

        assert!(app.quit);
    }

    #[test]
    fn moving_up_stops_at_the_first_row_and_top_returns_to_it() {
        let mut app = app();
        app.apply(Action::Up, 10);
        let after_up = app.graph_row;
        app.apply(Action::Bottom, 10);

        app.apply(Action::Top, 10);

        assert_eq!((after_up, app.graph_row), (0, 0));
    }

    #[test]
    fn a_page_down_moves_by_a_page_and_stops_at_the_bottom() {
        let mut app = app();

        app.apply(Action::PageDown, 1);
        let one_page_down = app.graph_row;
        app.apply(Action::PageDown, 10);

        assert_eq!((one_page_down, app.graph_row), (1, 2));
    }

    #[test]
    fn opening_a_ref_with_uncommitted_work_counts_the_wip_row() {
        let refs = Refs {
            tags: vec![Tag {
                name: "v1".to_owned(),
                tip: Some("a".to_owned()),
            }],
            ..Refs::default()
        };
        let commits = vec![commit("b", &["a"]), commit("a", &[])];
        let mut app = App::new("repo".to_owned(), &refs, commits, true);
        app.apply(Action::PreviousPane, 10);

        app.apply(Action::Open, 10);

        assert_eq!(app.graph_row, 2);
    }

    #[test]
    fn a_detached_head_is_named_as_such() {
        let app = App::new("repo".to_owned(), &Refs::default(), Vec::new(), false);

        assert_eq!(app.head(), "detached HEAD");
    }

    #[test]
    fn the_sections_run_local_remote_tags_stashes_with_a_stash_named_by_its_index() {
        let refs = Refs {
            local: vec![Branch {
                name: "main".to_owned(),
                is_head: false,
                tip: None,
                ahead: 0,
                behind: 0,
            }],
            remote: vec![RemoteBranch {
                remote: "origin".to_owned(),
                name: "main".to_owned(),
                tip: None,
            }],
            tags: vec![Tag {
                name: "v1".to_owned(),
                tip: None,
            }],
            stashes: vec![Stash {
                index: 0,
                message: "On main: wip".to_owned(),
                tip: "s".to_owned(),
            }],
            ..Refs::default()
        };

        let app = App::new("repo".to_owned(), &refs, Vec::new(), false);

        let shown: Vec<String> = app
            .sidebar()
            .iter()
            .filter_map(|entry| match entry {
                Entry::Heading { section, .. } => Some(format!("{section:?}")),
                Entry::Ref {
                    section: Section::Stashes,
                    label,
                    ..
                } => Some(label.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            shown,
            [
                "Local",
                "Remote",
                "Tags",
                "Stashes",
                "stash@{0} On main: wip"
            ]
        );
    }

    #[test]
    fn hiding_the_sidebar_moves_the_focus_to_the_graph_and_takes_it_out_of_the_cycle() {
        let mut app = app();
        app.apply(Action::PreviousPane, 10);

        app.apply(Action::ToggleSidebar, 10);
        let after_hiding = app.focus;
        app.apply(Action::PreviousPane, 10);

        assert!(!app.sidebar_shown());
        assert_eq!((after_hiding, app.focus), (Focus::Graph, Focus::Detail));
    }

    #[test]
    fn the_sidebar_shows_again_on_a_second_toggle() {
        let mut app = app();

        app.apply(Action::ToggleSidebar, 10);
        app.apply(Action::ToggleSidebar, 10);

        assert!(app.sidebar_shown());
    }

    #[test]
    fn a_branch_with_no_commit_yet_is_still_the_one_checked_out() {
        let refs = Refs {
            head: Head::Branch("main".to_owned()),
            ..Refs::default()
        };

        let app = App::new("repo".to_owned(), &refs, Vec::new(), true);

        assert_eq!(app.head, "main");
    }

    #[test]
    fn remote_branches_are_listed_under_the_remote_they_track() {
        let branch = |remote: &str, name: &str| RemoteBranch {
            remote: remote.to_owned(),
            name: name.to_owned(),
            tip: None,
        };
        let refs = Refs {
            remote: vec![
                branch("upstream", "main"),
                branch("origin", "main"),
                branch("origin", "dev"),
            ],
            ..Refs::default()
        };

        let app = App::new("repo".to_owned(), &refs, Vec::new(), false);

        let lines: Vec<String> = app
            .sidebar
            .iter()
            .map(|entry| match entry {
                Entry::Remote(remote) => format!("{remote}:"),
                Entry::Ref { label, .. } => label.clone(),
                other => format!("{other:?}"),
            })
            .collect();
        assert_eq!(
            lines,
            [
                "Heading { section: Remote, count: 3 }",
                "origin:",
                "main",
                "dev",
                "upstream:",
                "main"
            ]
        );
    }

    fn focus_after(app: &mut App, action: Action, times: usize) -> Vec<Focus> {
        (0..times)
            .map(|_| {
                app.apply(action, 10);
                app.focus
            })
            .collect()
    }

    #[test]
    fn tab_visits_the_panes_left_to_right_and_wraps() {
        let mut app = app();

        let visited = focus_after(&mut app, Action::NextPane, 3);

        assert_eq!(visited, [Focus::Detail, Focus::Sidebar, Focus::Graph]);
    }

    #[test]
    fn focusing_right_stops_at_the_rightmost_pane() {
        let mut app = app();

        assert_eq!(
            focus_after(&mut app, Action::FocusRight, 2),
            [Focus::Detail, Focus::Detail]
        );
    }

    #[test]
    fn focusing_left_stops_at_the_leftmost_pane() {
        let mut app = app();

        assert_eq!(
            focus_after(&mut app, Action::FocusLeft, 2),
            [Focus::Sidebar, Focus::Sidebar]
        );
    }

    #[test]
    fn back_tab_visits_the_panes_right_to_left_and_wraps() {
        let mut app = app();

        let visited = focus_after(&mut app, Action::PreviousPane, 3);

        assert_eq!(visited, [Focus::Sidebar, Focus::Detail, Focus::Graph]);
    }

    #[test]
    fn hiding_the_detail_pane_moves_the_focus_to_the_graph_and_takes_it_out_of_the_cycle() {
        let mut app = app();
        app.apply(Action::NextPane, 10);

        app.apply(Action::ToggleDetail, 10);
        let after_hiding = app.focus;
        let visited = focus_after(&mut app, Action::NextPane, 2);

        assert!(!app.detail_shown());
        assert_eq!(after_hiding, Focus::Graph);
        assert_eq!(visited, [Focus::Sidebar, Focus::Graph]);
    }

    #[test]
    fn the_detail_pane_shows_again_on_a_second_toggle() {
        let mut app = app();

        app.apply(Action::ToggleDetail, 10);
        app.apply(Action::ToggleDetail, 10);

        assert!(app.detail_shown());
    }

    #[test]
    fn with_both_side_panes_hidden_tab_stays_on_the_graph() {
        let mut app = app();
        app.apply(Action::ToggleSidebar, 10);
        app.apply(Action::ToggleDetail, 10);

        let visited = focus_after(&mut app, Action::NextPane, 1);

        assert_eq!(visited, [Focus::Graph]);
    }

    #[test]
    fn the_selected_commit_wants_its_detail_until_it_is_shown() {
        let mut app = app();

        let wanted = app.detail_wanted();
        app.show_detail(Selection::Commit("c".to_owned()), Err("unread".to_owned()));
        let after_showing = app.detail_wanted();
        app.apply(Action::Down, 10);

        assert_eq!(wanted, Some(Selection::Commit("c".to_owned())));
        assert_eq!(after_showing, None);
        assert_eq!(app.detail_wanted(), Some(Selection::Commit("b".to_owned())));
    }

    #[test]
    fn the_wip_row_wants_the_uncommitted_changes() {
        let commits = vec![commit("a", &[])];
        let app = App::new("repo".to_owned(), &Refs::default(), commits, true);

        assert_eq!(app.detail_wanted(), Some(Selection::Wip));
    }

    #[test]
    fn a_hidden_detail_pane_wants_nothing_read() {
        let mut app = app();

        app.apply(Action::ToggleDetail, 10);

        assert_eq!(app.detail_wanted(), None);
    }

    #[test]
    fn an_empty_history_wants_nothing_read() {
        let app = App::new("repo".to_owned(), &Refs::default(), Vec::new(), false);

        assert_eq!(app.detail_wanted(), None);
    }

    #[test]
    fn the_detail_shown_is_the_one_read_for_the_selection() {
        let mut app = app();
        let read = Ok(commit_c(vec![file("one")]));

        app.show_detail(Selection::Commit("c".to_owned()), read.clone());

        assert_eq!(app.detail(), Some(&read));
    }

    fn file(path: &str) -> ChangedFile {
        ChangedFile {
            path: path.into(),
            old_path: None,
            status: Status::Modified,
        }
    }

    /// The WIP row's detail, with `unstaged` and `staged` files.
    fn wip(unstaged: &[&str], staged: &[&str]) -> Detail {
        Detail::Uncommitted(Uncommitted {
            conflicted: Vec::new(),
            unstaged: unstaged.iter().map(|path| file(path)).collect(),
            staged: staged.iter().map(|path| file(path)).collect(),
        })
    }

    fn selected_file_of(app: &App) -> Option<(Changeset, RepoPath)> {
        app.selected_file()
            .map(|listed| (listed.changeset, listed.file.path.clone()))
    }

    #[test]
    fn the_wip_read_again_keeps_the_selected_file_on_its_side() {
        let mut app = wip_app();
        app.show_detail(Selection::Wip, Ok(wip(&["a"], &["a"])));
        app.apply(Action::NextPane, 10);
        app.apply(Action::Down, 10);

        app.show_detail(Selection::Wip, Ok(wip(&["b", "a"], &["a"])));

        assert_eq!(
            selected_file_of(&app),
            Some((Changeset::Staged, "a".into()))
        );
    }

    #[test]
    fn the_wip_read_again_closes_the_diff_of_a_file_no_longer_on_its_side() {
        let mut app = wip_app();
        app.show_detail(Selection::Wip, Ok(wip(&["a"], &[])));
        app.apply(Action::NextPane, 10);
        app.apply(Action::Open, 10);

        app.show_detail(Selection::Wip, Ok(wip(&[], &["a"])));

        assert!(!app.diff_shown());
    }

    /// Commit `c`, which changed `files`.
    fn commit_c(files: Vec<ChangedFile>) -> Detail {
        let commit = Commit {
            oid: "c".to_owned(),
            summary: String::new(),
            body: None,
            author_name: String::new(),
            author_email: String::new(),
            author_time: 0,
            author_offset_minutes: 0,
            parents: Vec::new(),
        };

        Detail::Commit(
            commit,
            Changes {
                files,
                ..Changes::default()
            },
        )
    }

    /// The app with commit `c`'s detail shown, its files `one`, `two` and `three`, and
    /// the detail pane focused.
    fn files_app() -> App {
        let mut app = app();
        app.show_detail(
            Selection::Commit("c".to_owned()),
            Ok(commit_c(vec![file("one"), file("two"), file("three")])),
        );
        app.apply(Action::NextPane, 10);
        app
    }

    /// The app on the WIP row's files, `a` unstaged above `b` staged, the cursor on `a`.
    fn wip_files_app() -> App {
        let mut app = wip_app();
        app.show_detail(Selection::Wip, Ok(wip(&["a"], &["b"])));
        app.apply(Action::NextPane, 10);
        app
    }

    /// The app on the WIP row's files, the one listed being `c`, which has a conflict.
    fn conflicted_files_app() -> App {
        let mut app = wip_app();
        let conflicted = Uncommitted {
            conflicted: vec![file("c")],
            ..Uncommitted::default()
        };
        app.show_detail(Selection::Wip, Ok(Detail::Uncommitted(conflicted)));
        app.apply(Action::NextPane, 10);
        app
    }

    macro_rules! staging_cases {
        ($($name:ident: $app:expr, [$($move:expr),*], $action:expr => $job:expr,)*) => {$(
            #[test]
            fn $name() {
                let mut app = $app;
                $(app.apply($move, 10);)*

                app.apply($action, 10);

                assert_eq!(app.take_job(), $job);
            }
        )*};
    }

    staging_cases! {
        s_on_an_unstaged_file_asks_to_stage_it:
            wip_files_app(), [], Action::Stage => Some(Job::Staging(Staging::Stage(Part::File("a".into())))),
        s_on_a_staged_file_asks_for_nothing: wip_files_app(), [Action::Down], Action::Stage => None,
        u_on_a_staged_file_asks_to_unstage_it: wip_files_app(), [Action::Down], Action::Unstage
            => Some(Job::Staging(Staging::Unstage(Part::File("b".into())))),
        u_on_an_unstaged_file_asks_for_nothing: wip_files_app(), [], Action::Unstage => None,
        s_on_a_conflicted_file_asks_for_nothing: conflicted_files_app(), [], Action::Stage => None,
        u_on_a_conflicted_file_asks_for_nothing:
            conflicted_files_app(), [], Action::Unstage => None,
        s_on_a_commits_file_asks_for_nothing: files_app(), [], Action::Stage => None,
        u_on_a_commits_file_asks_for_nothing: files_app(), [], Action::Unstage => None,
        s_on_the_graph_asks_for_nothing: wip_files_app(), [Action::Back], Action::Stage => None,
        s_in_an_unstaged_diff_asks_to_stage_the_hunk_under_the_cursor: unstaged_diff_app(), [], Action::Stage
            => Some(Job::Staging(Staging::Stage(Part::Hunk("a".into(), shown_hunk(0))))),
        s_on_a_line_inside_a_hunk_asks_to_stage_that_hunk:
            unstaged_diff_app(), [Action::Down, Action::Down], Action::Stage
            => Some(Job::Staging(Staging::Stage(Part::Hunk("a".into(), shown_hunk(0))))),
        s_on_the_last_line_of_a_hunk_asks_to_stage_that_hunk:
            unstaged_diff_app(), [Action::Down, Action::Down, Action::Down], Action::Stage
            => Some(Job::Staging(Staging::Stage(Part::Hunk("a".into(), shown_hunk(0))))),
        s_after_the_next_hunk_asks_to_stage_that_hunk:
            unstaged_diff_app(), [Action::NextHunk], Action::Stage
            => Some(Job::Staging(Staging::Stage(Part::Hunk("a".into(), shown_hunk(1))))),
        u_in_a_staged_diff_asks_to_unstage_the_hunk_under_the_cursor: staged_diff_app(), [], Action::Unstage
            => Some(Job::Staging(Staging::Unstage(Part::Hunk("b".into(), shown_hunk(0))))),
        u_in_an_unstaged_diff_asks_for_nothing: unstaged_diff_app(), [], Action::Unstage => None,
        s_in_a_staged_diff_asks_for_nothing: staged_diff_app(), [], Action::Stage => None,
        s_in_a_commits_diff_asks_for_nothing: two_hunks_app(), [], Action::Stage => None,
        s_in_a_diff_still_showing_the_file_before_asks_for_nothing:
            unstaged_diff_app(), [Action::NextFile], Action::Stage => None,
    }

    /// The app on the WIP row's files with the diff of `a`, unstaged, open on its two
    /// hunks.
    fn unstaged_diff_app() -> App {
        let mut app = wip_files_app();
        app.apply(Action::Open, 10);
        app.show_diff(Changeset::Unstaged, "a".into(), Ok(two_hunks()));
        app
    }

    /// The app on the WIP row's files with the diff of `b`, staged, open on its two hunks.
    fn staged_diff_app() -> App {
        let mut app = wip_files_app();
        app.apply(Action::Down, 10);
        app.apply(Action::Open, 10);
        app.show_diff(Changeset::Staged, "b".into(), Ok(two_hunks()));
        app
    }

    fn shown_hunk(position: usize) -> Hunk {
        two_hunks().hunks.swap_remove(position)
    }

    fn wanted_diff(oid: &str, path: &str) -> (Changeset, RepoPath) {
        (Changeset::Commit(oid.to_owned()), path.into())
    }

    #[test]
    fn edit_in_the_files_asks_for_the_selected_file_with_no_line() {
        let mut app = files_app();
        app.apply(Action::Down, 10);

        app.apply(Action::Edit, 10);

        assert_eq!(
            app.take_job(),
            Some(Job::Edit(Edit {
                path: "two".into(),
                line: None
            }))
        );
    }

    #[test]
    fn edit_on_the_graph_asks_for_no_file() {
        let mut app = files_app();
        app.apply(Action::Back, 10);

        app.apply(Action::Edit, 10);

        assert_eq!((app.focus, app.take_job()), (Focus::Graph, None));
    }

    macro_rules! edit_notice_cases {
        ($($name:ident: $notice:expr,)*) => {$(
            #[test]
            fn $name() {
                let not_following = Notice::NotFollowing("too many open files".to_owned());
                let mut app = app();
                app.note(not_following.clone());
                app.note($notice);

                app.apply(Action::Down, 10);

                assert_eq!(app.notice(), Some(&not_following));
            }
        )*};
    }

    edit_notice_cases! {
        the_next_action_takes_away_the_notice_that_a_path_is_not_a_file:
            Notice::NotAFile("gone.txt".into()),
        the_next_action_takes_away_the_notice_that_the_editor_failed:
            Notice::EditorFailed(EditorFailure::Exit(exited_with(1))),
    }

    #[test]
    fn keys_in_the_focused_detail_pane_move_among_its_files_and_leave_the_selection() {
        let mut app = files_app();

        app.apply(Action::PageDown, 4);
        let paged = app.detail_file;
        app.apply(Action::Up, 4);

        assert_eq!((paged, app.detail_file, app.graph_row), (2, 1, 0));
    }

    #[test]
    fn a_new_detail_starts_at_its_top_and_its_first_file() {
        let mut app = files_app();
        app.detail_offset = 3;
        app.apply(Action::Down, 4);

        app.show_detail(Selection::Commit("b".to_owned()), Err("unread".to_owned()));

        assert_eq!((app.detail_offset, app.detail_file), (0, 0));
    }

    #[test]
    fn returning_to_the_first_file_scrolls_the_detail_back_to_its_top() {
        let mut app = files_app();
        app.apply(Action::Down, 4);
        app.detail_offset = 3;

        app.apply(Action::Up, 4);

        assert_eq!(app.detail_offset, 0);
    }

    #[test]
    fn opening_a_file_shows_its_diff_in_the_graphs_place_and_focuses_it() {
        let mut app = files_app();
        app.apply(Action::Down, 10);

        app.apply(Action::Open, 10);

        assert!(app.diff_shown());
        assert_eq!(app.focus, Focus::Diff);
        assert_eq!(app.diff_wanted(), Some(wanted_diff("c", "two")));
    }

    #[test]
    fn a_detail_with_no_files_opens_no_diff() {
        let mut app = app();
        app.show_detail(
            Selection::Commit("c".to_owned()),
            Ok(Detail::Uncommitted(Uncommitted::default())),
        );
        app.apply(Action::NextPane, 10);

        app.apply(Action::Open, 10);

        assert!(!app.diff_shown());
        assert_eq!(app.focus, Focus::Detail);
    }

    #[test]
    fn the_file_wants_its_diff_until_it_is_shown() {
        let mut app = files_app();
        app.apply(Action::Open, 10);

        app.show_diff(
            Changeset::Commit("c".to_owned()),
            "one".into(),
            Ok(FileDiff::default()),
        );

        assert_eq!(app.diff_wanted(), None);
        assert_eq!(app.diff(), Some(&Ok(FileDiff::default())));
    }

    #[test]
    fn going_back_closes_the_diff_and_returns_to_the_detail_pane() {
        let mut app = files_app();
        app.apply(Action::Open, 10);

        app.apply(Action::Back, 10);

        assert!(!app.diff_shown());
        assert_eq!(app.focus, Focus::Detail);
        assert_eq!(app.diff_wanted(), None);
    }

    #[test]
    fn moving_among_the_files_with_the_diff_open_wants_the_next_files_diff() {
        let mut app = files_app();
        app.apply(Action::Open, 10);
        app.show_diff(
            Changeset::Commit("c".to_owned()),
            "one".into(),
            Ok(FileDiff::default()),
        );
        app.apply(Action::NextPane, 10);

        app.apply(Action::Down, 10);

        assert_eq!(app.diff_wanted(), Some(wanted_diff("c", "two")));
    }

    #[test]
    fn with_the_diff_open_tab_visits_it_in_the_graphs_place() {
        let mut app = files_app();
        app.apply(Action::Open, 10);

        let visited = focus_after(&mut app, Action::NextPane, 3);

        assert_eq!(visited, [Focus::Detail, Focus::Sidebar, Focus::Diff]);
    }

    #[test]
    fn keys_in_the_focused_diff_move_its_cursor_and_a_new_diff_starts_with_it_on_top() {
        let mut app = two_hunks_app();

        app.apply(Action::PageDown, 4);
        app.apply(Action::Down, 4);
        let moved = app.diff_row;
        app.show_diff(
            Changeset::Commit("c".to_owned()),
            "two".into(),
            Ok(two_hunks()),
        );

        assert_eq!((moved, app.diff_row), (5, 0));
    }

    #[test]
    fn the_diffs_cursor_stops_on_its_last_line() {
        let mut app = two_hunks_app();

        app.apply(Action::PageDown, 100);

        assert_eq!(app.diff_row, 6);
    }

    #[test]
    fn the_same_diff_read_again_shorter_keeps_the_cursor_on_its_last_line() {
        let mut app = two_hunks_app();
        app.apply(Action::Bottom, 10);
        let mut shorter = two_hunks();
        shorter.hunks.pop();

        app.show_diff(Changeset::Commit("c".to_owned()), "one".into(), Ok(shorter));

        assert_eq!(app.diff_row, 3);
    }

    #[test]
    fn opening_a_commit_focuses_its_files_showing_the_detail_pane_if_hidden() {
        let mut app = app();
        app.apply(Action::ToggleDetail, 10);

        app.apply(Action::Open, 10);

        assert_eq!((app.focus, app.detail_shown()), (Focus::Detail, true));
    }

    #[test]
    fn going_back_from_the_files_returns_to_the_graph() {
        let mut app = files_app();

        app.apply(Action::Back, 10);

        assert_eq!(app.focus, Focus::Graph);
    }

    #[test]
    fn going_back_from_the_sidebar_returns_to_the_diff_it_left() {
        let mut app = files_app();
        app.apply(Action::Open, 10);
        app.apply(Action::PreviousPane, 10);

        app.apply(Action::Back, 10);

        assert_eq!((app.focus, app.diff_shown()), (Focus::Diff, true));
    }

    #[test]
    fn going_back_from_the_files_with_the_diff_open_closes_the_diff_first() {
        let mut app = files_app();
        app.apply(Action::Open, 10);
        app.apply(Action::NextPane, 10);

        app.apply(Action::Back, 10);

        assert_eq!((app.focus, app.diff_shown()), (Focus::Detail, false));
    }

    #[test]
    fn going_back_on_the_graph_leaves_the_app_running() {
        let mut app = app();

        app.apply(Action::Back, 10);

        assert_eq!((app.focus, app.quit), (Focus::Graph, false));
    }

    #[test]
    fn closing_backs_out_of_the_diff_and_the_files_before_it_quits() {
        let mut app = files_app();
        app.apply(Action::Open, 10);

        let mut steps = Vec::new();
        for _ in 0..3 {
            app.apply(Action::Close, 10);
            steps.push((app.focus, app.quit));
        }

        assert_eq!(
            steps,
            [
                (Focus::Detail, false),
                (Focus::Graph, false),
                (Focus::Graph, true)
            ]
        );
    }

    #[test]
    fn the_next_file_opens_in_the_diff_without_leaving_it() {
        let mut app = files_app();
        app.apply(Action::Open, 10);

        app.apply(Action::NextFile, 10);

        assert_eq!(
            (app.focus, app.diff_wanted()),
            (Focus::Diff, Some(wanted_diff("c", "two")))
        );
    }

    #[test]
    fn the_previous_file_stops_at_the_first() {
        let mut app = files_app();
        app.apply(Action::Open, 10);
        app.apply(Action::NextFile, 10);

        app.apply(Action::PreviousFile, 10);
        app.apply(Action::PreviousFile, 10);

        assert_eq!(app.detail_file, 0);
    }

    #[test]
    fn the_next_file_stops_at_the_last() {
        let mut app = files_app();

        for _ in 0..5 {
            app.apply(Action::NextFile, 10);
        }

        assert_eq!(app.detail_file, 2);
    }

    /// A diff of two hunks, whose headers are its lines 0 and 4 as drawn, keeping lines
    /// 1 to 3 and 9 to 10 of the file.
    fn two_hunks() -> FileDiff {
        let hunk = |header: &str, lines: std::ops::RangeInclusive<u32>| Hunk {
            header: header.to_owned(),
            old_start: *lines.start(),
            lines: lines
                .map(|line| DiffLine {
                    origin: Origin::Context,
                    content: b"\n".to_vec(),
                    old_line: Some(line),
                    new_line: Some(line),
                })
                .collect(),
        };
        FileDiff {
            binary: false,
            hunks: vec![
                hunk("@@ -1,3 +1,3 @@", 1..=3),
                hunk("@@ -9,2 +9,2 @@", 9..=10),
            ],
        }
    }

    fn two_hunks_app() -> App {
        let mut app = files_app();
        app.apply(Action::Open, 10);
        app.show_diff(
            Changeset::Commit("c".to_owned()),
            "one".into(),
            Ok(two_hunks()),
        );
        app
    }

    #[test]
    fn edit_in_the_diff_asks_for_its_file_at_the_line_under_the_cursor() {
        let mut app = two_hunks_app();
        app.apply(Action::NextHunk, 10);

        app.apply(Action::Edit, 10);

        assert_eq!(
            app.take_job(),
            Some(Job::Edit(Edit {
                path: "one".into(),
                line: Some(9)
            }))
        );
    }

    #[test]
    fn edit_after_closing_the_diff_asks_for_its_file_with_no_line() {
        let mut app = two_hunks_app();
        app.apply(Action::NextHunk, 10);
        app.apply(Action::Back, 10);

        app.apply(Action::Edit, 10);

        assert_eq!(
            app.take_job(),
            Some(Job::Edit(Edit {
                path: "one".into(),
                line: None
            }))
        );
    }

    #[test]
    fn edit_before_the_next_files_diff_is_read_asks_for_that_file_with_no_line() {
        let mut app = two_hunks_app();
        app.apply(Action::NextHunk, 10);
        app.apply(Action::NextFile, 10);

        app.apply(Action::Edit, 10);

        assert_eq!(
            app.take_job(),
            Some(Job::Edit(Edit {
                path: "two".into(),
                line: None
            }))
        );
    }

    #[test]
    fn the_next_hunk_scrolls_its_header_to_the_top_and_the_last_stays() {
        let mut app = two_hunks_app();

        let mut offsets = Vec::new();
        for _ in 0..2 {
            app.apply(Action::NextHunk, 10);
            offsets.push(app.diff_offset);
        }

        assert_eq!(offsets, [4, 4]);
    }

    #[test]
    fn the_previous_hunk_from_inside_one_returns_to_its_header() {
        let mut app = two_hunks_app();
        app.apply(Action::Down, 10);
        app.apply(Action::Down, 10);

        app.apply(Action::PreviousHunk, 10);

        assert_eq!(app.diff_offset, 0);
    }

    #[test]
    fn the_previous_hunk_from_inside_a_later_hunk_returns_to_its_header() {
        let mut app = two_hunks_app();
        app.apply(Action::NextHunk, 10);
        app.apply(Action::Down, 10);

        app.apply(Action::PreviousHunk, 10);

        assert_eq!(app.diff_row, 4);
    }

    #[test]
    fn the_previous_hunk_from_a_hunks_header_goes_to_the_hunk_before() {
        let mut app = two_hunks_app();
        app.apply(Action::NextHunk, 10);

        app.apply(Action::PreviousHunk, 10);

        assert_eq!(app.diff_offset, 0);
    }

    #[test]
    fn hiding_the_sidebar_leaves_the_focus_on_another_pane_where_it_was() {
        let mut app = files_app();
        app.apply(Action::FocusRight, 10);

        app.apply(Action::ToggleSidebar, 10);

        assert_eq!(app.focus, Focus::Detail);
    }

    #[test]
    fn opening_a_ref_in_the_sidebar_closes_the_diff_to_show_its_commit() {
        let mut app = files_app();
        app.apply(Action::Open, 10);
        app.apply(Action::PreviousPane, 10);

        app.apply(Action::Open, 10);

        assert!(!app.diff_shown());
        assert_eq!(app.focus, Focus::Graph);
    }
}
