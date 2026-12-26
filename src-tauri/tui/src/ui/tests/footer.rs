mod footer_cases;
mod footers;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Position;
use trunk_git::status::Change;

use crate::app::{Action, Motion, Notice};
use crate::clock::Minute;
use crate::detail::{Changeset, Detail, Group};
use crate::keymap;
use crate::ui::footer::hints;
use crate::ui::tests::apps::{
    app, changed, detail_app, detail_changes, detail_commit, diff_app, sample_diff, uncommitted,
    wip_app,
};
use crate::ui::tests::drawing::{NOW, screen, typed};
use crate::ui::{draw, keys};
use footer_cases::{hint_key_cases, wip_diff_footer_cases, wip_files_footer_cases};
use footers::{footer, wip_diff_app};

#[test]
fn a_single_commit_is_counted_in_the_singular() {
    let mut app = app();

    let screen = screen(&mut app, 120, 10);

    assert!(
        screen[9].trim_end().ends_with(" 1 commit"),
        "{:?}",
        screen[9]
    );
}

#[test]
fn a_narrow_footer_drops_the_hints_that_would_run_into_the_count() {
    let footer = |width| screen(&mut app(), width, 10)[9].trim_end().to_owned();

    assert_eq!(
        (footer(52), footer(51)),
        (
            " ? keys   j/k move   enter files   / find  1 commit".to_owned(),
            " ? keys   j/k move   enter files          1 commit".to_owned()
        )
    );
}

#[test]
fn the_footer_on_the_graph_offers_the_files_finding_and_quitting() {
    let hints = footer(&mut app());

    assert!(
        hints.starts_with(
            " ? keys   j/k move   enter files   / find   h/l pane   [/] hide   q quit "
        ),
        "{hints:?}"
    );
}

#[test]
fn the_footer_on_the_graph_offers_the_next_match_once_a_search_ran() {
    let mut app = app();
    typed(&mut app, "/add<enter>");

    let hints = footer(&mut app);

    assert!(
        hints.starts_with(" ? keys   j/k move   enter files   / find   n/N next   h/l pane "),
        "{hints:?}"
    );
}

#[test]
fn the_footer_shows_the_query_typed_after_a_slash() {
    let mut app = app();
    typed(&mut app, "/fix");

    let footer = footer(&mut app);

    assert!(footer.starts_with(" /fix   "), "{footer:?}");
}

#[test]
fn a_search_that_finds_nothing_says_so_in_the_footer() {
    let mut app = app();
    typed(&mut app, "/zzz<enter>");

    let footer = footer(&mut app);

    assert!(
        footer.starts_with(" no commit matches \"zzz\"  "),
        "{footer:?}"
    );
}

#[test]
fn the_cursor_sits_after_the_query_typed() {
    let mut app = app();
    typed(&mut app, "/fix");
    let mut terminal = Terminal::new(TestBackend::new(132, 12)).unwrap();

    terminal
        .draw(|frame| draw(frame, &mut app, Minute::of(NOW)))
        .unwrap();

    assert_eq!(
        terminal.get_cursor_position().unwrap(),
        Position::new(5, 11)
    );
}

#[test]
fn a_query_too_long_for_the_footer_shows_its_end() {
    let mut app = app();
    typed(&mut app, &format!("/{}end", "x".repeat(200)));

    let footer = footer(&mut app);

    assert_eq!(footer, format!(" /{}end  1 commit ", "x".repeat(116)));
}

#[test]
fn a_notice_takes_the_place_of_the_keys_in_the_footer() {
    let mut app = app();
    app.note(Notice::NotFollowing("too many open files".to_owned()));

    let footer = footer(&mut app);

    assert!(
        footer.starts_with(" not following changes: too many open files  "),
        "{footer:?}"
    );
}

#[test]
fn the_footer_in_the_sidebar_offers_showing_the_refs_commit() {
    let mut app = app();
    app.apply(Action::FocusLeft, 1);

    let hints = footer(&mut app);

    assert!(
        hints.starts_with(" ? keys   j/k move   enter show   esc back   h/l pane "),
        "{hints:?}"
    );
}

#[test]
fn the_footer_in_the_files_offers_the_diff_and_the_editor() {
    let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), detail_changes())));
    app.apply(Action::FocusRight, 1);

    let hints = footer(&mut app);

    assert!(
        hints.starts_with(" ? keys   j/k file   enter diff   e edit   esc back   h/l pane "),
        "{hints:?}"
    );
}

wip_files_footer_cases! {
    the_footer_on_an_unstaged_file_offers_to_stage_it: Vec::new(), []
        => " ? keys   j/k file   enter diff   s stage   e edit   esc back   h/l pane ",
    the_footer_on_a_staged_file_offers_to_unstage_it:
        Vec::new(), [Action::Move(Motion::Down), Action::Move(Motion::Down)]
        => " ? keys   j/k file   enter diff   u unstage   e edit   esc back   h/l pane ",
    the_footer_on_a_conflicted_file_offers_no_staging:
        vec![changed("c.rs", None, Change::Conflicted)], []
        => " ? keys   j/k file   enter diff   e edit   esc back   h/l pane ",
}

#[test]
fn the_footer_in_the_diff_offers_the_files_the_hunks_and_the_editor() {
    let hints = footer(&mut diff_app(Ok(sample_diff())));

    assert!(
        hints.starts_with(" ? keys   j/k move   J/K file   }/{ hunk   e edit   esc back "),
        "{hints:?}"
    );
}

wip_diff_footer_cases! {
    the_footer_in_an_unstaged_diff_offers_to_stage_the_hunk_under_the_cursor: [], Changeset::Uncommitted(Group::Unstaged)
        => " ? keys   j/k move   J/K file   }/{ hunk   s stage hunk   e edit   esc back ",
    the_footer_in_a_staged_diff_offers_to_unstage_the_hunk_under_the_cursor:
        [Action::Move(Motion::Down), Action::Move(Motion::Down)], Changeset::Uncommitted(Group::Staged)
        => " ? keys   j/k move   J/K file   }/{ hunk   u unstage hunk   e edit   esc back ",
}

hint_key_cases! {
    every_key_the_graph_hints_does_something: app(),
    every_key_the_graph_hints_after_a_search_does_something: {
        let mut app = app();
        typed(&mut app, "/add<enter>");
        app
    },
    every_key_the_sidebar_hints_does_something: {
        let mut app = app();
        app.apply(Action::FocusLeft, 1);
        app
    },
    every_key_an_unstaged_file_hints_does_something: {
        let mut app = wip_app(uncommitted(Vec::new()));
        app.apply(Action::FocusRight, 1);
        app
    },
    every_key_a_staged_file_hints_does_something: {
        let mut app = wip_app(uncommitted(Vec::new()));
        app.apply(Action::FocusRight, 1);
        app.apply(Action::Move(Motion::Down), 1);
        app.apply(Action::Move(Motion::Down), 1);
        app
    },
    every_key_an_unstaged_diff_hints_does_something: wip_diff_app(&[], Changeset::Uncommitted(Group::Unstaged)),
    every_key_a_staged_diff_hints_does_something: wip_diff_app(
        &[Action::Move(Motion::Down), Action::Move(Motion::Down)],
        Changeset::Uncommitted(Group::Staged),
    ),
}
