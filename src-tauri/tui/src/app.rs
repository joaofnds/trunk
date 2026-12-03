//! What the screen shows and which row is selected, and how a key changes that.

use trunk_git::types::GraphCommit;

use crate::rails::{self, Cell};
use crate::rows;
use std::collections::BTreeMap;

use crate::sidebar::{Head, Refs, RemoteBranch};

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
    ToggleSidebar,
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
        label: String,
        is_head: bool,
        /// The commit the ref opens, when it leads to one.
        tip: Option<String>,
        ahead: usize,
        behind: usize,
    },
}

impl Entry {
    const fn plain(section: Section, label: String, tip: Option<String>) -> Self {
        Self::Ref {
            section,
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

/// The repository as read, which never changes after [`App::new`], and the view of it.
pub struct App {
    repo_name: String,
    head: String,
    sidebar: Vec<Entry>,
    commits: Vec<GraphCommit>,
    worktree_dirty: bool,
    /// Drawn from `commits` once, so it holds only while they are never changed.
    rails: Vec<Vec<Cell>>,
    pub focus: Focus,
    sidebar_shown: bool,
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
        worktree_dirty: bool,
    ) -> Self {
        let rails = rails::rasterize(&rows::nodes(&commits, worktree_dirty));
        let head = match &refs.head {
            Head::Branch(name) => name.clone(),
            Head::Detached => "detached HEAD".to_owned(),
        };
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
            sidebar_shown: true,
            graph_row: 0,
            sidebar_row,
            graph_offset: 0,
            sidebar_offset: 0,
            quit: false,
        }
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
        self.sidebar_shown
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
        match action {
            Action::Quit => self.quit = true,
            Action::SwitchFocus => {
                self.focus = match self.focus {
                    Focus::Graph if self.sidebar_shown => Focus::Sidebar,
                    Focus::Sidebar | Focus::Graph => Focus::Graph,
                };
            }
            Action::ToggleSidebar => {
                self.sidebar_shown = !self.sidebar_shown;
                if !self.sidebar_shown {
                    self.focus = Focus::Graph;
                }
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
        let Some(Entry::Ref { tip: Some(tip), .. }) = self.sidebar.get(self.sidebar_row) else {
            return;
        };
        let Some(commit) = self.commits.iter().position(|commit| &commit.oid == tip) else {
            return;
        };

        self.graph_row = commit + usize::from(self.worktree_dirty);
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
        Action::SwitchFocus | Action::ToggleSidebar | Action::Open | Action::Quit => current,
    }
}

/// The sidebar's lines: each section that has refs, under a heading that counts them.
fn entries(refs: &Refs) -> Vec<Entry> {
    let local = refs
        .local
        .iter()
        .map(|branch| Entry::Ref {
            section: Section::Local,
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
        .map(|tag| Entry::plain(Section::Tags, tag.name.clone(), tag.tip.clone()))
        .collect();
    let stashes = refs
        .stashes
        .iter()
        .map(|stash| {
            let label = format!("stash@{{{}}} {}", stash.index, stash.message);
            Entry::plain(Section::Stashes, label, Some(stash.tip.clone()))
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
        lines.extend(
            branches.into_iter().map(|branch| {
                Entry::plain(Section::Remote, branch.name.clone(), branch.tip.clone())
            }),
        );
    }

    lines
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

    use super::{Action, App, Entry, Focus, Section};
    use crate::sidebar::{Branch, Head, Refs, RemoteBranch, Stash, Tag};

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

        App::new("repo".to_owned(), &refs, commits, false)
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
        app.apply(Action::SwitchFocus, 10);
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
        app.apply(Action::SwitchFocus, 10);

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
    fn hiding_the_sidebar_moves_the_focus_to_the_graph_and_keeps_it_there() {
        let mut app = app();
        app.apply(Action::SwitchFocus, 10);

        app.apply(Action::ToggleSidebar, 10);
        let after_hiding = app.focus;
        app.apply(Action::SwitchFocus, 10);

        assert!(!app.sidebar_shown());
        assert_eq!((after_hiding, app.focus), (Focus::Graph, Focus::Graph));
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
}
