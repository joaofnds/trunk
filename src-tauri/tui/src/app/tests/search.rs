use trunk_git::commit_id::CommitId;
use trunk_git::refs::Refs;
use trunk_git::search::Query;
use trunk_git::test_rows::blank_row;
use trunk_git::types::{GraphCommit, RefLabel, RefType};

use crate::app::{Action, App, Motion, Notice};

fn row(digit: char, summary: &str) -> GraphCommit {
    GraphCommit {
        summary: summary.to_owned(),
        author_name: "Ada Lovelace".to_owned(),
        ..blank_row(CommitId::repeating(digit))
    }
}

/// Five commits, top to bottom "feat: draw the graph", "fix: the footer", "docs: the
/// readme", "fix: the scroll" and "feat: first".
fn searched_commits() -> Vec<GraphCommit> {
    vec![
        row('e', "feat: draw the graph"),
        row('d', "fix: the footer"),
        row('c', "docs: the readme"),
        row('b', "fix: the scroll"),
        row('a', "feat: first"),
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
