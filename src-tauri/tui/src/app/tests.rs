use trunk_git::error::{Code, TrunkError};
use trunk_git::refs::{Head, LocalBranch, Refs, RemoteTrackingBranch, Tag};
use trunk_git::stash::Stash;
use trunk_git::types::{GraphCommit, RefLabel, RefType};

use super::{Action, App, Edit, EditorFailure, Entry, Focus, Job, Motion, Notice, Section};
use crate::detail::{
    ChangedFile, Changes, Changeset, Detail, RepoPath, Selection, Status, Uncommitted,
};
use trunk_git::diff::{Hunk, Origin};
use trunk_git::search::Query;

use crate::diff::FileDiff;
use crate::fake_editor::exited_with;
use crate::fixture::{blank_commit, diff_line, graph_commit, hunk, oid};
use crate::staging::{Part, Staging};

fn unread() -> TrunkError {
    TrunkError::new(Code::NotFound, "unread")
}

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

fn local(name: &str, is_head: bool, tip: Option<&str>) -> LocalBranch {
    LocalBranch {
        name: name.to_owned(),
        is_head,
        upstream: None,
        tip: tip.map(str::to_owned),
        ahead: 0,
        behind: 0,
        last_commit_timestamp: 0,
    }
}

fn tag(short_name: &str, tip: Option<&str>) -> Tag {
    Tag {
        name: format!("refs/tags/{short_name}"),
        short_name: short_name.to_owned(),
        tip: tip.map(str::to_owned),
    }
}

fn remote(remote: Option<&str>, name: &str) -> RemoteTrackingBranch {
    RemoteTrackingBranch {
        name: name.to_owned(),
        remote: remote.map(str::to_owned),
        tip: None,
    }
}

/// `main` at `c`, on `b`, on `a`, which `v1` tags.
fn main_at_c() -> (Refs, Vec<GraphCommit>) {
    let refs = Refs {
        head: Head::Branch("main".to_owned()),
        local: vec![local("main", true, Some("c"))],
        tags: vec![tag("v1", Some("a"))],
        ..Refs::default()
    };
    let commits = vec![commit("c", &["b"]), commit("b", &["a"]), commit("a", &[])];

    (refs, commits)
}

/// Five commits, top to bottom "feat: draw the graph", "fix: the footer", "docs: the
/// readme", "fix: the scroll" and "feat: first".
fn searched_commits() -> Vec<GraphCommit> {
    vec![
        graph_commit("e0", "feat: draw the graph"),
        graph_commit("d0", "fix: the footer"),
        graph_commit("c0", "docs: the readme"),
        graph_commit("b0", "fix: the scroll"),
        graph_commit("a0", "feat: first"),
    ]
}

/// The app on [`searched_commits`].
fn search_app() -> App {
    App::new(
        "repo".to_owned(),
        &Refs::default(),
        searched_commits(),
        false,
    )
}

/// Opens the search prompt, types `query` and confirms it, as `/`, the query and
/// enter do.
fn search(app: &mut App, query: &str) {
    app.apply(Action::Find, 10);
    for character in query.chars() {
        app.apply(Action::Type(character), 10);
    }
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

                assert_eq!(app.graph.row(), $row);
            }
        )*};
    }

search_cases! {
    a_search_selects_the_first_match_below_the_selection: [], "fix", [] => 1,
    a_search_starts_below_the_selected_row: [Action::Move(Motion::Down)], "fix", [] => 3,
    a_search_from_the_last_match_wraps_round_to_the_first: [Action::Move(Motion::Bottom)], "fix", [] => 1,
    a_search_with_no_match_keeps_the_selection: [Action::Move(Motion::Down), Action::Move(Motion::Down)], "nothing", [] => 2,
    n_selects_the_next_match_below: [], "fix", [Action::NextMatch] => 3,
    n_from_the_last_match_wraps_round_to_the_first: [], "fix", [Action::NextMatch, Action::NextMatch] => 1,
    capital_n_selects_the_previous_match_above: [], "fix", [Action::NextMatch, Action::PreviousMatch] => 1,
    capital_n_from_the_first_match_wraps_round_to_the_last: [], "fix", [Action::PreviousMatch] => 3,
    capital_n_steps_up_one_match_rather_than_down: [], "the", [Action::PreviousMatch] => 0,
}

#[test]
fn a_search_finds_a_row_by_the_name_of_a_branch_on_it() {
    let mut commits = searched_commits();
    commits[3].refs.push(RefLabel {
        name: "refs/heads/scrolling".to_owned(),
        short_name: "scrolling".to_owned(),
        ref_type: RefType::LocalBranch,
        is_head: false,
        color_index: 0,
    });
    let mut app = App::new("repo".to_owned(), &Refs::default(), commits, false);

    search(&mut app, "scrolling");

    assert_eq!(app.graph.row(), 3);
}

#[test]
fn a_search_finds_the_selected_row_when_no_other_matches() {
    let mut app = search_app();
    app.apply(Action::Move(Motion::Down), 10);

    search(&mut app, "footer");

    assert_eq!((app.graph.row(), app.notice()), (1, None));
}

#[test]
fn n_before_any_search_keeps_the_selection() {
    let mut app = search_app();

    app.apply(Action::NextMatch, 10);

    assert_eq!(app.graph.row(), 0);
}

#[test]
fn esc_closes_the_prompt_and_leaves_n_to_find_the_last_search() {
    let mut app = search_app();
    search(&mut app, "fix");
    app.apply(Action::Find, 10);
    app.apply(Action::Type('x'), 10);

    app.apply(Action::Back, 10);
    app.apply(Action::NextMatch, 10);

    assert_eq!((app.prompt(), app.graph.row()), (None, 3));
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
    moving_while_the_prompt_is_open_keeps_it_open: [Action::Find, Action::Move(Motion::Down)] => Some(""),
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
    app.apply(Action::Move(Motion::Down), 10);

    assert_eq!(
        (said, app.notice()),
        (Some(Notice::NotFound(Query::new("Nothing").unwrap())), None)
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

                assert_eq!(app.graph.row(), 1);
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
        app.apply(Action::Move(Motion::Down), 10);
    }

    assert_eq!(app.graph.row(), 2);
}

#[test]
fn a_page_up_moves_by_a_page_and_stops_at_the_top() {
    let mut app = app();
    app.apply(Action::Move(Motion::Bottom), 10);

    app.apply(Action::Move(Motion::PageUp), 1);
    let one_page_up = app.graph.row();
    app.apply(Action::Move(Motion::PageUp), 10);

    assert_eq!((one_page_up, app.graph.row()), (1, 0));
}

#[test]
fn opening_a_tag_selects_its_commit_in_the_graph() {
    let mut app = app();
    app.apply(Action::PreviousPane, 10);
    app.apply(Action::Move(Motion::Down), 10);

    app.apply(Action::Open, 10);

    assert_eq!((app.focus(), app.graph.row()), (Focus::Graph, 2));
}

#[test]
fn moving_in_the_sidebar_skips_the_gap_and_heading_between_sections() {
    let mut app = app();
    app.apply(Action::PreviousPane, 10);

    app.apply(Action::Move(Motion::Down), 10);

    assert!(
        matches!(&app.sidebar.entries()[app.sidebar.row()], Entry::Ref { label, .. } if label == "v1"),
        "{:?}",
        app.sidebar.entries()[app.sidebar.row()]
    );
}

/// The sidebar `0 LOCAL, 1 a, 2 b, 3 gap, 4 TAGS, 5 t1 .. 9 t5`, focused on `a`.
fn sidebar_app() -> App {
    let refs = Refs {
        local: vec![local("a", false, None), local("b", false, None)],
        tags: (1..=5).map(|n| tag(&format!("t{n}"), None)).collect(),
        ..Refs::default()
    };
    let mut app = App::new("repo".to_owned(), &refs, Vec::new(), false);
    app.apply(Action::PreviousPane, 10);
    app
}

fn selected(app: &App) -> &str {
    match &app.sidebar.entries()[app.sidebar.row()] {
        Entry::Ref { label, .. } => label,
        other => panic!("a non-ref is selected: {other:?}"),
    }
}

#[test]
fn a_sidebar_page_down_moves_a_screen_of_lines_not_of_refs() {
    let mut app = sidebar_app();

    app.apply(Action::Move(Motion::PageDown), 4);

    assert_eq!(selected(&app), "t1");
}

#[test]
fn a_sidebar_page_up_moves_a_screen_of_lines_not_of_refs() {
    let mut app = sidebar_app();
    app.apply(Action::Move(Motion::Bottom), 10);

    app.apply(Action::Move(Motion::PageUp), 5);

    assert_eq!(selected(&app), "t1");
}

#[test]
fn a_sidebar_page_that_lands_between_refs_still_moves() {
    let mut app = sidebar_app();
    app.apply(Action::Move(Motion::Down), 10);

    app.apply(Action::Move(Motion::PageDown), 1);

    assert_eq!(selected(&app), "t1");
}

#[test]
fn half_a_page_moves_half_the_rows_a_page_holds_and_at_least_one() {
    let mut app = app();

    app.apply(Action::HalfPageDown, 4);
    let down = app.graph.row();
    app.apply(Action::HalfPageUp, 1);

    assert_eq!((down, app.graph.row()), (2, 1));
}

#[test]
fn the_key_list_closes_on_the_next_key_which_does_nothing_else() {
    let mut app = app();

    app.apply(Action::Help, 10);
    let opened = app.help_shown();
    app.apply(Action::Move(Motion::Down), 10);

    assert_eq!(
        (opened, app.help_shown(), app.graph.row()),
        (true, false, 0)
    );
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
    app.apply(Action::Move(Motion::Up), 10);
    let after_up = app.graph.row();
    app.apply(Action::Move(Motion::Bottom), 10);

    app.apply(Action::Move(Motion::Top), 10);

    assert_eq!((after_up, app.graph.row()), (0, 0));
}

#[test]
fn a_page_down_moves_by_a_page_and_stops_at_the_bottom() {
    let mut app = app();

    app.apply(Action::Move(Motion::PageDown), 1);
    let one_page_down = app.graph.row();
    app.apply(Action::Move(Motion::PageDown), 10);

    assert_eq!((one_page_down, app.graph.row()), (1, 2));
}

#[test]
fn opening_a_ref_with_uncommitted_work_counts_the_wip_row() {
    let refs = Refs {
        tags: vec![tag("v1", Some("a"))],
        ..Refs::default()
    };
    let commits = vec![commit("b", &["a"]), commit("a", &[])];
    let mut app = App::new("repo".to_owned(), &refs, commits, true);
    app.apply(Action::PreviousPane, 10);

    app.apply(Action::Open, 10);

    assert_eq!(app.graph.row(), 2);
}

#[test]
fn a_detached_head_is_named_as_such() {
    let app = App::new("repo".to_owned(), &Refs::default(), Vec::new(), false);

    assert_eq!(app.head(), "detached HEAD");
}

#[test]
fn the_sections_run_local_remote_tags_stashes_with_a_stash_named_by_its_index() {
    let refs = Refs {
        local: vec![local("main", false, None)],
        remote: vec![remote(Some("origin"), "origin/main")],
        tags: vec![tag("v1", None)],
        stashes: vec![Stash {
            index: 0,
            message: "On main: wip".to_owned(),
            oid: "5".repeat(40).parse().unwrap(),
            parent_oid: None,
        }],
        ..Refs::default()
    };

    let app = App::new("repo".to_owned(), &refs, Vec::new(), false);

    let shown: Vec<String> = app
        .sidebar
        .entries()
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
    let after_hiding = app.focus();
    app.apply(Action::PreviousPane, 10);

    assert!(!app.sidebar_shown());
    assert_eq!((after_hiding, app.focus()), (Focus::Graph, Focus::Detail));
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

fn remote_lines(branches: Vec<RemoteTrackingBranch>) -> Vec<String> {
    let refs = Refs {
        remote: branches,
        ..Refs::default()
    };
    let app = App::new("repo".to_owned(), &refs, Vec::new(), false);

    app.sidebar
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            Entry::Remote(remote) => Some(format!("{remote}:")),
            Entry::Ref { label, .. } => Some(label.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn remote_branches_are_listed_under_the_remote_they_track() {
    let lines = remote_lines(vec![
        remote(Some("upstream"), "upstream/main"),
        remote(Some("origin"), "origin/main"),
        remote(Some("origin"), "origin/dev"),
    ]);

    assert_eq!(lines, ["origin:", "main", "dev", "upstream:", "main"]);
}

#[test]
fn a_remote_whose_name_holds_a_slash_lists_its_branches_under_the_whole_name() {
    let lines = remote_lines(vec![remote(Some("team/a"), "team/a/main")]);

    assert_eq!(lines, ["team/a:", "main"]);
}

#[test]
fn a_branch_no_remote_fetches_is_listed_under_its_name_up_to_the_first_slash() {
    let lines = remote_lines(vec![remote(None, "mirror/feature/x")]);

    assert_eq!(lines, ["mirror:", "feature/x"]);
}

fn focus_after(app: &mut App, action: Action, times: usize) -> Vec<Focus> {
    (0..times)
        .map(|_| {
            app.apply(action, 10);
            app.focus()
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
    let after_hiding = app.focus();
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
    app.show_detail(Selection::Commit("c".to_owned()), Err(unread()));
    let after_showing = app.detail_wanted();
    app.apply(Action::Move(Motion::Down), 10);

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

    assert_eq!(app.detail.read(), Some(&read));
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
    app.detail
        .selected()
        .map(|listed| (listed.changeset, listed.file.path.clone()))
}

#[test]
fn the_wip_read_again_keeps_the_selected_file_on_its_side() {
    let mut app = wip_app();
    app.show_detail(Selection::Wip, Ok(wip(&["a"], &["a"])));
    app.apply(Action::NextPane, 10);
    app.apply(Action::Move(Motion::Down), 10);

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
    Detail::of_commit(
        blank_commit("c"),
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

                let job = app.apply($action, 10);

                assert_eq!(job, $job);
            }
        )*};
    }

staging_cases! {
    s_on_an_unstaged_file_asks_to_stage_it:
        wip_files_app(), [], Action::Stage => Some(Job::Staging(Staging::Stage(Part::File("a".into())))),
    s_on_a_staged_file_asks_for_nothing: wip_files_app(), [Action::Move(Motion::Down)], Action::Stage => None,
    u_on_a_staged_file_asks_to_unstage_it: wip_files_app(), [Action::Move(Motion::Down)], Action::Unstage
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
        unstaged_diff_app(), [Action::Move(Motion::Down), Action::Move(Motion::Down)], Action::Stage
        => Some(Job::Staging(Staging::Stage(Part::Hunk("a".into(), shown_hunk(0))))),
    s_on_the_last_line_of_a_hunk_asks_to_stage_that_hunk:
        unstaged_diff_app(), [Action::Move(Motion::Down), Action::Move(Motion::Down), Action::Move(Motion::Down)], Action::Stage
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
    app.apply(Action::Move(Motion::Down), 10);
    app.apply(Action::Open, 10);
    app.show_diff(Changeset::Staged, "b".into(), Ok(two_hunks()));
    app
}

fn shown_hunk(position: usize) -> Hunk {
    two_hunks().hunks.swap_remove(position)
}

fn wanted_diff(hex: &str, path: &str) -> (Changeset, RepoPath) {
    (Changeset::Commit(oid(hex)), path.into())
}

#[test]
fn edit_in_the_files_asks_for_the_selected_file_with_no_line() {
    let mut app = files_app();
    app.apply(Action::Move(Motion::Down), 10);

    let job = app.apply(Action::Edit, 10);

    assert_eq!(
        job,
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

    let job = app.apply(Action::Edit, 10);

    assert_eq!((app.focus(), job), (Focus::Graph, None));
}

macro_rules! edit_notice_cases {
        ($($name:ident: $notice:expr,)*) => {$(
            #[test]
            fn $name() {
                let read_failed = Notice::ReadFailed("locked".to_owned());
                let mut app = app();
                app.note(read_failed.clone());
                app.note($notice);

                app.apply(Action::Move(Motion::Down), 10);

                assert_eq!(app.notice(), Some(&read_failed));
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

    app.apply(Action::Move(Motion::PageDown), 4);
    let paged = app.detail.file();
    app.apply(Action::Move(Motion::Up), 4);

    assert_eq!((paged, app.detail.file(), app.graph.row()), (2, 1, 0));
}

#[test]
fn a_new_detail_starts_at_its_top_and_its_first_file() {
    let mut app = files_app();
    app.detail.offset = 3;
    app.apply(Action::Move(Motion::Down), 4);

    app.show_detail(Selection::Commit("b".to_owned()), Err(unread()));

    assert_eq!((app.detail.offset, app.detail.file()), (0, 0));
}

#[test]
fn returning_to_the_first_file_scrolls_the_detail_back_to_its_top() {
    let mut app = files_app();
    app.apply(Action::Move(Motion::Down), 4);
    app.detail.offset = 3;

    app.apply(Action::Move(Motion::Up), 4);

    assert_eq!(app.detail.offset, 0);
}

#[test]
fn opening_a_file_shows_its_diff_in_the_graphs_place_and_focuses_it() {
    let mut app = files_app();
    app.apply(Action::Move(Motion::Down), 10);

    app.apply(Action::Open, 10);

    assert!(app.diff_shown());
    assert_eq!(app.focus(), Focus::Diff);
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
    assert_eq!(app.focus(), Focus::Detail);
}

#[test]
fn the_file_wants_its_diff_until_it_is_shown() {
    let mut app = files_app();
    app.apply(Action::Open, 10);

    app.show_diff(
        Changeset::Commit(oid("c")),
        "one".into(),
        Ok(FileDiff::default()),
    );

    assert_eq!(app.diff_wanted(), None);
    assert_eq!(app.diff.read(), Some(&Ok(FileDiff::default())));
}

#[test]
fn going_back_closes_the_diff_and_returns_to_the_detail_pane() {
    let mut app = files_app();
    app.apply(Action::Open, 10);

    app.apply(Action::Back, 10);

    assert!(!app.diff_shown());
    assert_eq!(app.focus(), Focus::Detail);
    assert_eq!(app.diff_wanted(), None);
}

#[test]
fn moving_among_the_files_with_the_diff_open_wants_the_next_files_diff() {
    let mut app = files_app();
    app.apply(Action::Open, 10);
    app.show_diff(
        Changeset::Commit(oid("c")),
        "one".into(),
        Ok(FileDiff::default()),
    );
    app.apply(Action::NextPane, 10);

    app.apply(Action::Move(Motion::Down), 10);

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

    app.apply(Action::Move(Motion::PageDown), 4);
    app.apply(Action::Move(Motion::Down), 4);
    let moved = app.diff.row();
    app.show_diff(Changeset::Commit(oid("c")), "two".into(), Ok(two_hunks()));

    assert_eq!((moved, app.diff.row()), (5, 0));
}

#[test]
fn the_diffs_cursor_stops_on_its_last_line() {
    let mut app = two_hunks_app();

    app.apply(Action::Move(Motion::PageDown), 100);

    assert_eq!(app.diff.row(), 6);
}

#[test]
fn the_same_diff_read_again_shorter_keeps_the_cursor_on_its_last_line() {
    let mut app = two_hunks_app();
    app.apply(Action::Move(Motion::Bottom), 10);
    let mut shorter = two_hunks();
    shorter.hunks.pop();

    app.show_diff(Changeset::Commit(oid("c")), "one".into(), Ok(shorter));

    assert_eq!(app.diff.row(), 3);
}

#[test]
fn going_back_from_the_diff_with_the_files_hidden_returns_to_the_graph() {
    let mut app = files_app();
    app.apply(Action::Open, 10);
    app.apply(Action::ToggleDetail, 10);

    app.apply(Action::Back, 10);

    assert_eq!((app.focus(), app.diff_shown()), (Focus::Graph, false));
}

#[test]
fn opening_a_commit_focuses_its_files_showing_the_detail_pane_if_hidden() {
    let mut app = app();
    app.apply(Action::ToggleDetail, 10);

    app.apply(Action::Open, 10);

    assert_eq!((app.focus(), app.detail_shown()), (Focus::Detail, true));
}

#[test]
fn going_back_from_the_files_returns_to_the_graph() {
    let mut app = files_app();

    app.apply(Action::Back, 10);

    assert_eq!(app.focus(), Focus::Graph);
}

#[test]
fn going_back_from_the_sidebar_returns_to_the_diff_it_left() {
    let mut app = files_app();
    app.apply(Action::Open, 10);
    app.apply(Action::PreviousPane, 10);

    app.apply(Action::Back, 10);

    assert_eq!((app.focus(), app.diff_shown()), (Focus::Diff, true));
}

#[test]
fn going_back_from_the_files_with_the_diff_open_closes_the_diff_first() {
    let mut app = files_app();
    app.apply(Action::Open, 10);
    app.apply(Action::NextPane, 10);

    app.apply(Action::Back, 10);

    assert_eq!((app.focus(), app.diff_shown()), (Focus::Detail, false));
}

#[test]
fn going_back_on_the_graph_leaves_the_app_running() {
    let mut app = app();

    app.apply(Action::Back, 10);

    assert_eq!((app.focus(), app.quit), (Focus::Graph, false));
}

#[test]
fn closing_backs_out_of_the_diff_and_the_files_before_it_quits() {
    let mut app = files_app();
    app.apply(Action::Open, 10);

    let mut steps = Vec::new();
    for _ in 0..3 {
        app.apply(Action::Close, 10);
        steps.push((app.focus(), app.quit));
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
        (app.focus(), app.diff_wanted()),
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

    assert_eq!(app.detail.file(), 0);
}

#[test]
fn the_next_file_stops_at_the_last() {
    let mut app = files_app();

    for _ in 0..5 {
        app.apply(Action::NextFile, 10);
    }

    assert_eq!(app.detail.file(), 2);
}

/// A diff of two hunks, whose headers are its lines 0 and 4 as drawn, keeping lines
/// 1 to 3 and 9 to 10 of the file.
fn two_hunks() -> FileDiff {
    let kept = |header: &str, lines: std::ops::RangeInclusive<u32>| {
        let start = *lines.start();
        let lines = lines
            .map(|line| diff_line(Origin::Context, "", Some(line), Some(line)))
            .collect();

        hunk(header, start, lines)
    };
    FileDiff {
        binary: false,
        hunks: vec![
            kept("@@ -1,3 +1,3 @@", 1..=3),
            kept("@@ -9,2 +9,2 @@", 9..=10),
        ],
    }
}

fn two_hunks_app() -> App {
    let mut app = files_app();
    app.apply(Action::Open, 10);
    app.show_diff(Changeset::Commit(oid("c")), "one".into(), Ok(two_hunks()));
    app
}

#[test]
fn edit_in_the_diff_asks_for_its_file_at_the_line_under_the_cursor() {
    let mut app = two_hunks_app();
    app.apply(Action::NextHunk, 10);

    let job = app.apply(Action::Edit, 10);

    assert_eq!(
        job,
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

    let job = app.apply(Action::Edit, 10);

    assert_eq!(
        job,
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

    let job = app.apply(Action::Edit, 10);

    assert_eq!(
        job,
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
        offsets.push(app.diff.offset);
    }

    assert_eq!(offsets, [4, 4]);
}

#[test]
fn the_previous_hunk_from_inside_one_returns_to_its_header() {
    let mut app = two_hunks_app();
    app.apply(Action::Move(Motion::Down), 10);
    app.apply(Action::Move(Motion::Down), 10);

    app.apply(Action::PreviousHunk, 10);

    assert_eq!(app.diff.offset, 0);
}

#[test]
fn the_previous_hunk_from_inside_a_later_hunk_returns_to_its_header() {
    let mut app = two_hunks_app();
    app.apply(Action::NextHunk, 10);
    app.apply(Action::Move(Motion::Down), 10);

    app.apply(Action::PreviousHunk, 10);

    assert_eq!(app.diff.row(), 4);
}

#[test]
fn the_previous_hunk_from_a_hunks_header_goes_to_the_hunk_before() {
    let mut app = two_hunks_app();
    app.apply(Action::NextHunk, 10);

    app.apply(Action::PreviousHunk, 10);

    assert_eq!(app.diff.offset, 0);
}

#[test]
fn hiding_the_sidebar_leaves_the_focus_on_another_pane_where_it_was() {
    let mut app = files_app();
    app.apply(Action::FocusRight, 10);

    app.apply(Action::ToggleSidebar, 10);

    assert_eq!(app.focus(), Focus::Detail);
}

#[test]
fn opening_a_ref_in_the_sidebar_closes_the_diff_to_show_its_commit() {
    let mut app = files_app();
    app.apply(Action::Open, 10);
    app.apply(Action::PreviousPane, 10);

    app.apply(Action::Open, 10);

    assert!(!app.diff_shown());
    assert_eq!(app.focus(), Focus::Graph);
}
