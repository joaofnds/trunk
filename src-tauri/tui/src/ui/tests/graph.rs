mod date_cells;
mod ref_labels;

use trunk_git::commit_id::CommitId;
use trunk_git::graph_layout::{GraphCommit, RefLabel, RefType};
use trunk_git::refs::{LocalBranch, Refs};

use crate::app::{Action, App, History, Motion};
use crate::gui_cases::assert_each;
use crate::theme;
use crate::ui::tests::apps::{app, app_of, commit};
use crate::ui::tests::drawing::{line_with, screen, style_of};
use date_cells::{alignment_cases, date_cell};
use ref_labels::{RefOrderCase, label};

#[test]
fn the_graph_scrolls_to_keep_the_selection_on_screen() {
    let commits = (0..20)
        .map(|number| GraphCommit {
            oid: format!("{number:040x}").parse().unwrap(),
            summary: format!("commit number {number}"),
            refs: Vec::new(),
            ..commit()
        })
        .collect();
    let history = History {
        commits,
        ..History::default()
    };
    let mut app = App::new("trunk".to_owned(), history);
    app.apply(Action::ToggleDetail, 7);
    app.apply(Action::Move(Motion::Bottom), 7);

    let screen = screen(&mut app, 120, 10).join("\n");

    assert!(screen.contains("commit number 19"), "{screen}");
    assert!(!screen.contains("commit number 0 "), "{screen}");
}

#[test]
fn a_row_names_the_ref_the_gui_orders_first() {
    let cases: Vec<RefOrderCase> = serde_json::from_str(include_str!(
        "../../../../../src/lib/graph/ref-order-cases.json"
    ))
    .unwrap();

    assert_each(&cases, |case| {
        let mut commit = commit();
        commit.refs = case
            .refs
            .iter()
            .map(|shown| RefLabel {
                is_head: shown.is_head,
                ..label(&shown.name, shown.r#type.clone())
            })
            .collect();
        let screen = screen(&mut app_of(commit), 120, 10);
        let row = line_with(&screen, "add search");
        let named = case
            .refs
            .iter()
            .find(|shown| row.contains(&format!(" {} +", shown.name)));

        (
            named.map(|shown| shown.name.clone()),
            case.order.first().cloned(),
        )
    });
}

#[test]
fn a_stash_row_carries_no_ref_pill() {
    let mut commit = commit();
    let stash_label = RefLabel {
        name: "refs/stash".to_owned(),
        short_name: "stash".to_owned(),
        ref_type: RefType::Stash,
        is_head: false,
        color_index: 1,
    };
    commit.is_stash = true;
    commit.refs = vec![stash_label];
    commit.summary = "On main: experiment".to_owned();
    let mut app = app_of(commit);

    let screen = screen(&mut app, 120, 10);

    assert!(!line_with(&screen, "On main: experiment").contains("stash"));
}

#[test]
fn a_stash_row_shows_neither_author_nor_date() {
    let mut commit = commit();
    commit.is_stash = true;
    commit.refs = Vec::new();
    commit.summary = "On main: experiment".to_owned();
    let mut app = app_of(commit);

    let screen = screen(&mut app, 120, 10);

    let row = line_with(&screen, "On main: experiment");
    let shown: Vec<&str> = ["Ada", "AL", "ago"]
        .into_iter()
        .filter(|part| row.contains(part))
        .collect();
    assert_eq!(shown, Vec::<&str>::new(), "{row}");
}

#[test]
fn a_branch_shows_how_far_it_is_ahead_of_and_behind_its_upstream() {
    let refs = Refs {
        local: vec![LocalBranch {
            name: "feature".parse().unwrap(),
            is_head: false,
            upstream: None,
            tip: None,
            ahead: 2,
            behind: 1,
            last_commit_timestamp: 0,
        }],
        ..Refs::default()
    };
    let history = History {
        refs,
        ..History::default()
    };
    let mut app = App::new("trunk".to_owned(), history);
    app.apply(Action::ToggleDetail, 7);

    let screen = screen(&mut app, 120, 10);

    assert!(
        line_with(&screen, "feature")
            .trim_end()
            .ends_with("↑2 ↓1 │")
    );
}

#[test]
fn a_long_branch_name_stops_short_of_the_divider() {
    let refs = Refs {
        local: vec![LocalBranch {
            name: "feature/notifications-email-digest".parse().unwrap(),
            is_head: false,
            upstream: None,
            tip: Some(CommitId::repeating('c')),
            ahead: 0,
            behind: 0,
            last_commit_timestamp: 0,
        }],
        ..Refs::default()
    };
    let history = History {
        refs,
        ..History::default()
    };
    let mut app = App::new("trunk".to_owned(), history);

    let screen = screen(&mut app, 120, 10);

    assert!(line_with(&screen, "feature/").contains("… │"));
}

#[test]
fn a_commit_row_shows_its_ref_node_message_author_and_age() {
    let mut app = app();

    let screen = screen(&mut app, 132, 10);

    let row = line_with(&screen, "feat: add search");
    let missing: Vec<&str> = ["main", "●", "AL", "Ada Lovelace", "3mo ago"]
        .into_iter()
        .filter(|part| !row.contains(part))
        .collect();
    assert_eq!(missing, Vec::<&str>::new(), "{row}");
}

#[test]
fn a_row_names_the_checked_out_branch_before_another_branch() {
    let mut commit = commit();
    let mut main = label("main", RefType::LocalBranch);
    main.is_head = true;
    commit.refs = vec![label("feature", RefType::LocalBranch), main];
    let mut app = app_of(commit);

    let screen = screen(&mut app, 120, 10);

    assert!(!line_with(&screen, "feat: add search").contains("feature"));
}

#[test]
fn the_colon_after_a_conventional_type_is_muted_as_in_the_gui() {
    let mut app = app();

    assert_eq!(style_of(&mut app, ": add").fg, Some(theme::TEXT_MUTED));
}

#[test]
fn the_author_and_date_are_muted_as_in_the_gui() {
    let mut app = app();

    let colours = (
        style_of(&mut app, "Ada Lovelace").fg,
        style_of(&mut app, "3mo ago").fg,
    );

    assert_eq!(colours, (Some(theme::TEXT_MUTED), Some(theme::TEXT_MUTED)));
}

#[test]
fn the_initials_badge_is_strong_text_on_a_chip_as_the_gui_avatar_is() {
    let mut app = app();

    let style = style_of(&mut app, " AL ");

    assert_eq!(
        (style.fg, style.bg),
        (Some(theme::TEXT_STRONG), Some(theme::CHIP))
    );
}

#[test]
fn a_commit_row_ends_with_its_short_sha_as_in_the_gui() {
    let mut app = app();

    let screen = screen(&mut app, 120, 10);

    assert!(screen[1].contains("SHA"), "{:?}", screen[1]);
    let row = line_with(&screen, "feat: add search").trim_end();
    assert!(row.ends_with("3mo ago  abc1234"), "{row:?}");
}

#[test]
fn a_ref_name_of_emoji_presentation_sequences_is_cut_to_its_column() {
    let mut commit = commit();
    commit.refs[0].short_name = "\u{2764}\u{fe0f}".repeat(20);
    let mut app = app_of(commit);

    let screen = screen(&mut app, 120, 10);

    assert!(line_with(&screen, "feat: add search").contains('…'));
}

alignment_cases! {
    a_character_that_joins_the_next_into_one_cluster_keeps_the_row_aligned:
        "fix: \u{600}<b> \u{600}&x", 120,
    a_control_character_in_a_message_keeps_the_row_aligned: "fix: a\tthing", 120,
    a_cut_header_ending_before_a_wide_character_keeps_the_row_aligned:
        &format!("feat({}): x", "\u{65e5}".repeat(16)), 100,
}

#[test]
fn the_author_name_takes_the_room_the_message_leaves() {
    let mut app = app();

    let screen = screen(&mut app, 120, 10);

    let row = line_with(&screen, "feat: add search");
    assert!(row.contains(" AL  Ada Love… "), "{row:?}");
}

#[test]
fn a_narrow_terminal_drops_the_sha_before_the_author_name() {
    let mut app = app();

    let screen = screen(&mut app, 100, 10);

    let row = line_with(&screen, "feat: add search");
    assert!(row.contains("Ada L…") && row.contains("3mo ago"), "{row:?}");
    assert!(!row.contains("abc1234"), "{row:?}");
}

#[test]
fn a_narrower_terminal_drops_the_date_and_the_name_before_the_message() {
    let mut app = app();

    let screen = screen(&mut app, 80, 10);

    let row = line_with(&screen, "feat: add search");
    assert!(row.contains("AL") && !row.contains("Ada"), "{row:?}");
    assert!(!row.contains("ago"), "{row:?}");
}

#[test]
fn with_branch_glyphs_a_ref_rule_runs_into_its_node() {
    let mut app = app();
    app.glyphs = crate::rails::Glyphs::Branch;

    let screen = screen(&mut app, 132, 10);

    assert!(
        line_with(&screen, "main ─").contains("─\u{F5F2}"),
        "{screen:#?}"
    );
}
