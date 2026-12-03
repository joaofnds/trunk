//! What the screen shows and which row is selected, and how a key changes that.

use trunk_git::types::GraphCommit;

use crate::rails::{self, Cell};
use crate::rows;
use crate::sidebar::Refs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    Graph,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Top,
    Bottom,
    PageUp,
    PageDown,
    SwitchFocus,
    Open,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Local,
    Remote,
    Tags,
    Stashes,
}

/// One line of the sidebar: the gap before a section, its heading, or a ref under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Gap,
    Heading {
        section: Section,
        count: usize,
    },
    Ref {
        section: Section,
        label: String,
        is_head: bool,
        tip: String,
    },
}

/// One line of the graph: the WIP row, or a commit.
#[derive(Debug, Clone, Copy)]
pub enum Row<'a> {
    Wip,
    Commit(&'a GraphCommit),
}

pub struct App {
    pub repo_name: String,
    pub head: String,
    pub sidebar: Vec<Entry>,
    pub commits: Vec<GraphCommit>,
    pub worktree_dirty: bool,
    pub rails: Vec<Vec<Cell>>,
    pub focus: Focus,
    pub graph_row: usize,
    pub sidebar_row: usize,
    /// The first row each pane shows, kept between frames so the view scrolls only as
    /// far as the selection needs.
    pub graph_offset: usize,
    pub sidebar_offset: usize,
    pub quit: bool,
}

impl App {
    #[must_use]
    pub fn new(
        repo_name: String,
        refs: &Refs,
        commits: Vec<GraphCommit>,
        lanes: usize,
        worktree_dirty: bool,
    ) -> Self {
        let rails = rails::rasterize(&rows::nodes(&commits, worktree_dirty), lanes);
        let head = refs
            .local
            .iter()
            .find(|branch| branch.is_head)
            .map_or_else(|| "detached HEAD".to_owned(), |branch| branch.name.clone());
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
            graph_row: 0,
            sidebar_row,
            graph_offset: 0,
            sidebar_offset: 0,
            quit: false,
        }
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
        match action {
            Action::Quit => self.quit = true,
            Action::SwitchFocus => {
                self.focus = match self.focus {
                    Focus::Sidebar => Focus::Graph,
                    Focus::Graph => Focus::Sidebar,
                };
            }
            Action::Open => {
                if self.focus == Focus::Sidebar {
                    self.open_sidebar_entry();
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
            },
        }
    }

    /// Selects the sidebar entry's commit in the graph, when the graph holds it.
    fn open_sidebar_entry(&mut self) {
        let Some(Entry::Ref { tip, .. }) = self.sidebar.get(self.sidebar_row) else {
            return;
        };
        let Some(commit) = self.commits.iter().position(|commit| &commit.oid == tip) else {
            return;
        };

        self.graph_row = commit + usize::from(self.worktree_dirty);
        self.focus = Focus::Graph;
    }

    /// Moves among the refs only; a heading is never selected.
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

        self.sidebar_row = refs[moved(current, action, refs.len(), page)];
    }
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
        Action::SwitchFocus | Action::Open | Action::Quit => current,
    }
}

/// The sidebar's lines: each section that has refs, under a heading that counts them.
fn entries(refs: &Refs) -> Vec<Entry> {
    let local = refs
        .local
        .iter()
        .map(|branch| (branch.name.clone(), branch.is_head, branch.tip.clone()));
    let remote = refs
        .remote
        .iter()
        .map(|branch| (branch.name.clone(), false, branch.tip.clone()));
    let tags = refs
        .tags
        .iter()
        .map(|tag| (tag.name.clone(), false, tag.tip.clone()));
    let stashes = refs.stashes.iter().map(|stash| {
        let label = format!("stash@{{{}}} {}", stash.index, stash.message);
        (label, false, stash.tip.clone())
    });

    let mut entries = Vec::new();
    section(&mut entries, Section::Local, local);
    section(&mut entries, Section::Remote, remote);
    section(&mut entries, Section::Tags, tags);
    section(&mut entries, Section::Stashes, stashes);

    entries
}

fn section(
    entries: &mut Vec<Entry>,
    section: Section,
    refs: impl ExactSizeIterator<Item = (String, bool, String)>,
) {
    let count = refs.len();
    if count == 0 {
        return;
    }

    if !entries.is_empty() {
        entries.push(Entry::Gap);
    }
    entries.push(Entry::Heading { section, count });
    entries.extend(refs.map(|(label, is_head, tip)| Entry::Ref {
        section,
        label,
        is_head,
        tip,
    }));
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

    use super::{Action, App, Focus};
    use crate::sidebar::{Branch, Refs, Tag};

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
        let refs = Refs {
            local: vec![Branch {
                name: "main".to_owned(),
                is_head: true,
                tip: "c".to_owned(),
            }],
            tags: vec![Tag {
                name: "v1".to_owned(),
                tip: "a".to_owned(),
            }],
            ..Refs::default()
        };
        let commits = vec![commit("c", &["b"]), commit("b", &["a"]), commit("a", &[])];

        App::new("repo".to_owned(), &refs, commits, 1, false)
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
        app.apply(Action::SwitchFocus, 10);
        app.apply(Action::Down, 10);

        app.apply(Action::Open, 10);

        assert_eq!((app.focus, app.graph_row), (Focus::Graph, 2));
    }

    #[test]
    fn moving_in_the_sidebar_skips_the_gap_and_heading_between_sections() {
        let mut app = app();
        app.apply(Action::SwitchFocus, 10);

        app.apply(Action::Down, 10);

        assert_eq!(app.sidebar_row, 4);
    }
}
