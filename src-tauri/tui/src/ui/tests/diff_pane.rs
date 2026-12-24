use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::{Color, Style};
use trunk_git::diff::Origin;
use trunk_git::status::Change;

use crate::app::{Action, App, Motion};
use crate::clock::Minute;
use crate::detail::{Changes, Detail};
use crate::diff::FileDiff;
use crate::fixture::{diff_line, hunk};
use crate::theme::{self, Mix};
use crate::ui::draw;
use crate::ui::tests::apps::{changed, detail_app, detail_commit, diff_app, sample_diff};
use crate::ui::tests::drawing::{NOW, graph_pane, line_with, screen, style_of};

fn hunk_header_colour() -> Color {
    let mix = Mix {
        color: theme::INFO,
        base: theme::RAISED,
    };

    mix.at(6)
}

/// The style of the graph pane's last column on the row that shows `text`.
fn style_at_the_graph_panes_edge(app: &mut App, text: &str) -> Style {
    let mut terminal = Terminal::new(TestBackend::new(132, 12)).unwrap();
    terminal
        .draw(|frame| draw(frame, app, Minute::of(NOW)))
        .unwrap();
    let buffer = terminal.backend().buffer();

    let row = (0..12)
        .find(|&y| {
            let line: String = (0..132).map(|x| buffer[(x, y)].symbol()).collect();
            line.contains(text)
        })
        .unwrap_or_else(|| panic!("{text:?} is not on the screen"));
    buffer[(90, row)].style()
}

/// A diff of one hunk holding `lines`, each a context line numbered from 1.
fn context_diff(lines: &[&str]) -> FileDiff {
    FileDiff {
        binary: false,
        hunks: vec![hunk(
            "@@ -1 +1 @@",
            1,
            (1..)
                .zip(lines)
                .map(|(number, content)| {
                    diff_line(Origin::Context, content, Some(number), Some(number))
                })
                .collect(),
        )],
    }
}

#[test]
fn an_open_diff_takes_the_graphs_place_with_each_line_numbered_on_its_side() {
    let mut app = diff_app(Ok(sample_diff()));

    let screen = screen(&mut app, 132, 12);

    let graph: Vec<String> = screen
        .iter()
        .map(|row| {
            row.chars()
                .skip(33)
                .take(58)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect();
    assert_eq!(
        graph[1..7],
        [
            " DIFF   M  app.rs src                                 1/3",
            "@@ -9,3 +9,3 @@ fn main()",
            "▎  9  9  let a = 1;",
            "▎ 10     let b = 2;",
            "▎    10  let b = 3;",
            "▎ 11 11      let c;",
        ]
    );
}

#[test]
fn added_and_deleted_lines_are_tinted_as_the_gui_tints_them() {
    let mut app = diff_app(Ok(sample_diff()));

    let added = style_of(&mut app, "let b = 3;");
    let deleted = style_of(&mut app, "let b = 2;");

    assert_eq!(
        (added.bg, deleted.bg),
        (
            Some(theme::over_panel(theme::SUCCESS, 11)),
            Some(theme::over_panel(theme::DANGER, 11))
        )
    );
}

#[test]
fn a_hunk_header_sits_on_the_guis_info_tinted_bar() {
    let mut app = diff_app(Ok(sample_diff()));
    app.apply(Action::Move(Motion::Down), 1);

    let header = style_of(&mut app, "@@ -9,3");

    assert_eq!(header.bg, Some(hunk_header_colour()));
}

#[test]
fn the_line_under_the_diffs_cursor_is_drawn_selected() {
    let mut app = diff_app(Ok(sample_diff()));

    app.apply(Action::Move(Motion::Down), 1);

    assert_eq!(style_of(&mut app, "let a = 1;").bg, Some(theme::SELECTED));
}

#[test]
fn an_added_lines_tint_runs_the_width_of_the_pane() {
    let mut app = diff_app(Ok(sample_diff()));

    let edge = style_at_the_graph_panes_edge(&mut app, "let b = 3;");

    assert_eq!(edge.bg, Some(theme::over_panel(theme::SUCCESS, 11)));
}

#[test]
fn a_hunk_headers_bar_runs_the_width_of_the_pane() {
    let mut app = diff_app(Ok(sample_diff()));
    app.apply(Action::Move(Motion::Down), 1);

    let edge = style_at_the_graph_panes_edge(&mut app, "@@ -9,3");

    assert_eq!(edge.bg, Some(hunk_header_colour()));
}

#[test]
fn the_diff_title_is_accented_while_the_diff_has_the_focus() {
    let mut app = diff_app(Ok(sample_diff()));

    assert_eq!(style_of(&mut app, "DIFF").fg, Some(theme::ACCENT));
}

#[test]
fn a_file_name_too_long_for_the_diff_title_ends_before_its_position() {
    let mut app = detail_app(Ok(Detail::of_commit(
        detail_commit(),
        Changes {
            files: vec![changed(
                &format!("{}/name.rs", "directory".repeat(8)),
                None,
                Change::Modified,
            )],
            insertions: 1,
            deletions: 0,
        },
    )));
    app.apply(Action::NextPane, 1);
    app.apply(Action::Open, 1);

    let pane = graph_pane(&mut app, 12);

    assert!(pane[1].ends_with("… 1/1 "), "{:?}", pane[1]);
}

#[test]
fn a_line_too_long_for_the_pane_ends_at_its_edge() {
    let mut app = diff_app(Ok(context_diff(&[&"x".repeat(100)])));

    let pane = graph_pane(&mut app, 12);

    assert!(pane[3].ends_with("x…"), "{:?}", pane[3]);
}

#[test]
fn tabs_advance_to_the_next_stop_of_four_columns() {
    let mut app = diff_app(Ok(context_diff(&["ab\tc\t\td"])));

    let pane = graph_pane(&mut app, 12);

    assert!(pane[3].contains("  ab  c       d"), "{:?}", pane[3]);
}

#[test]
fn the_missing_newline_note_is_muted_beside_the_files_own_lines() {
    let mut diff = context_diff(&["let a = 1;"]);
    diff.hunks[0].lines.push(diff_line(
        Origin::NoNewline,
        "\\ No newline at end of file",
        None,
        None,
    ));
    let mut app = diff_app(Ok(diff));

    let colours = (
        style_of(&mut app, "No newline").fg,
        style_of(&mut app, "let a = 1;").fg,
    );

    assert_eq!(colours, (Some(theme::TEXT_MUTED), Some(theme::TEXT_STRONG)));
}

#[test]
fn the_next_hunk_puts_its_header_on_the_panes_top_row() {
    let mut diff = sample_diff();
    let mut second = diff.hunks[0].clone();
    second.header = b"@@ -40,3 +40,3 @@ fn second()\n".to_vec();
    second.lines = [second.lines.clone(), second.lines.clone(), second.lines].concat();
    diff.hunks.push(second);
    let mut app = diff_app(Ok(diff));

    app.apply(Action::NextHunk, 1);
    let pane = graph_pane(&mut app, 12);

    assert!(pane[2].starts_with("@@ -40,3"), "{pane:?}");
}

#[test]
fn the_diff_header_counts_which_file_it_shows() {
    let mut app = diff_app(Ok(sample_diff()));
    app.apply(Action::NextFile, 1);

    let pane = graph_pane(&mut app, 12);

    assert!(pane[1].ends_with(" 2/3 "), "{:?}", pane[1]);
}

#[test]
fn a_binary_file_is_named_as_one_in_place_of_its_lines() {
    let mut app = diff_app(Ok(FileDiff {
        binary: true,
        hunks: Vec::new(),
    }));

    let screen = screen(&mut app, 132, 12);

    assert!(line_with(&screen, "Binary file").contains("Binary file"));
}

#[test]
fn an_open_diff_tells_how_to_go_back() {
    let mut app = diff_app(Ok(sample_diff()));

    let screen = screen(&mut app, 132, 12);

    assert!(screen[11].contains("esc back"), "{:?}", screen[11]);
}

#[test]
fn the_cursor_on_the_diffs_last_line_shows_it_at_the_bottom() {
    let mut app = diff_app(Ok(sample_diff()));
    app.apply(Action::Move(Motion::Bottom), 1);

    let screen = screen(&mut app, 132, 6);

    assert!(screen[4].contains("let c;"), "{screen:?}");
}
