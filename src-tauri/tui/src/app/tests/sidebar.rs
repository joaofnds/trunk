use trunk_git::commit_id::CommitId;
use trunk_git::refs::{Head, Refs, RemoteTrackingBranch};
use trunk_git::stash::Stash;

use crate::app::tests::apps::{app, commit, files_app, local, remote, selected, sidebar_app, tag};
use crate::app::{Action, App, Entry, Focus, Motion, Section};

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
            Entry::Remote(remote) => Some(format!("{}:", remote.as_deref().unwrap_or("no remote"))),
            Entry::Ref { label, .. } => Some(label.clone()),
            _ => None,
        })
        .collect()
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
fn opening_a_ref_with_uncommitted_work_counts_the_wip_row() {
    let refs = Refs {
        tags: vec![tag("v1", Some('a'))],
        ..Refs::default()
    };
    let commits = vec![commit('b', &['a']), commit('a', &[])];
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
            oid: CommitId::repeating('5'),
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
fn a_branch_with_no_commit_yet_is_still_the_one_checked_out() {
    let refs = Refs {
        head: Head::Branch("main".parse().unwrap()),
        ..Refs::default()
    };

    let app = App::new("repo".to_owned(), &refs, Vec::new(), true);

    assert_eq!(app.head, "main");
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

#[test]
fn a_branch_whose_name_holds_no_slash_is_listed_under_no_remote() {
    let lines = remote_lines(vec![remote(None, "standalone")]);

    assert_eq!(lines, ["no remote:", "standalone"]);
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
