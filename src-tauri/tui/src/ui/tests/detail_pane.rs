use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::Style;
use trunk_git::commit::Commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::status::Change;

use crate::app::{Action, App, Motion};
use crate::clock::Minute;
use crate::detail::{Changes, Detail};
use crate::theme;
use crate::ui::draw;
use crate::ui::tests::apps::{
    changed, detail_app, detail_changes, detail_commit, detail_pane, diff_app, sample_diff,
};
use crate::ui::tests::drawing::{NOW, line_with, style_of};

/// The style `text` starts with in the detail pane, columns 92 on of a 132-cell
/// screen.
fn style_in_the_detail_pane(app: &mut App, text: &str) -> Style {
    let mut terminal = Terminal::new(TestBackend::new(132, 12)).unwrap();
    terminal
        .draw(|frame| draw(frame, app, Minute::of(NOW)))
        .unwrap();
    let buffer = terminal.backend().buffer();

    let (x, y) = (0..12)
        .find_map(|y| {
            let line: String = (92..132).map(|x| buffer[(x, y)].symbol()).collect();
            line.find(text)
                .map(|at| (92 + line[..at].chars().count(), y))
        })
        .unwrap_or_else(|| panic!("{text:?} is not in the detail pane"));
    buffer[(u16::try_from(x).unwrap(), y)].style()
}

#[test]
fn a_commit_with_no_changed_files_shows_its_detail_from_the_top() {
    let mut commit = detail_commit();
    commit.body = Some("A line of the body.\n".repeat(30));
    let mut app = detail_app(Ok(Detail::of_commit(
        commit,
        Changes {
            files: Vec::new(),
            insertions: 0,
            deletions: 0,
        },
    )));

    let pane = detail_pane(&mut app, 12);

    assert!(line_with(&pane, "feat: add search").contains("feat"));
}

#[test]
fn the_detail_pane_shows_the_commit_message_author_date_and_parents() {
    let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), detail_changes())));

    let pane = detail_pane(&mut app, 30);

    let shown: Vec<&str> = pane.iter().map(|line| line.trim_end()).collect();
    assert_eq!(
        shown[1..13],
        [
            "│ 1234567",
            "│ feat: add search",
            "│",
            "│ Why it matters.",
            "│",
            "│  AL  Ada Lovelace",
            "│      ada@example.invalid",
            "│      Dec 4, 2026, 12:14 AM",
            "│",
            "│ Parents  1111111  2222222",
            "│",
            "│ 3 files changed  +12 −4",
        ]
    );
}

#[test]
fn each_changed_file_shows_its_status_then_its_name_then_its_folder() {
    let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), detail_changes())));

    let pane = detail_pane(&mut app, 30);

    let shown: Vec<&str> = pane.iter().map(|line| line.trim_end()).collect();
    assert_eq!(
        shown[13..16],
        [
            "│  M  app.rs src",
            "│  R  old.rs → new.rs src",
            "│  A  README.md",
        ]
    );
}

#[test]
fn a_file_moved_between_folders_names_both() {
    let changes = Changes {
        files: vec![changed("src/a.rs", Some("lib/a.rs"), Change::Renamed)],
        ..Changes::default()
    };
    let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), changes)));

    let pane = detail_pane(&mut app, 30);

    assert!(
        pane.iter()
            .any(|line| line.trim_end() == "│  R  a.rs lib/ → src/"),
        "{pane:#?}"
    );
}

#[test]
fn a_long_message_wraps_at_word_breaks_within_the_pane() {
    let commit = Commit {
        body: Some("one two three four five six seven eight nine ten eleven".to_owned()),
        ..detail_commit()
    };
    let mut app = detail_app(Ok(Detail::of_commit(commit, Changes::default())));

    let pane = detail_pane(&mut app, 30);

    let shown: Vec<&str> = pane.iter().map(|line| line.trim_end()).collect();
    assert_eq!(
        shown[4..6],
        [
            "│ one two three four five six seven",
            "│ eight nine ten eleven",
        ]
    );
}

#[test]
fn a_word_wider_than_the_pane_is_broken_across_lines() {
    let commit = Commit {
        summary: "x".repeat(50),
        ..detail_commit()
    };
    let mut app = detail_app(Ok(Detail::of_commit(commit, Changes::default())));

    let pane = detail_pane(&mut app, 30);

    assert_eq!(pane[2].trim_end(), format!("│ {}", "x".repeat(37)));
    assert_eq!(pane[3].trim_end(), format!("│ {}", "x".repeat(13)));
}

#[test]
fn a_single_parent_and_a_single_file_are_named_in_the_singular() {
    let commit = Commit {
        parents: vec![CommitId::repeating('1')],
        ..detail_commit()
    };
    let changes = Changes {
        files: vec![changed("a", None, Change::Modified)],
        insertions: 1,
        deletions: 0,
    };
    let mut app = detail_app(Ok(Detail::of_commit(commit, changes)));

    let pane = detail_pane(&mut app, 30);

    let shown: Vec<&str> = pane.iter().map(|line| line.trim_end()).collect();
    assert!(shown.contains(&"│ Parent  1111111"), "{pane:#?}");
    assert!(shown.contains(&"│ 1 file changed  +1"), "{pane:#?}");
}

#[test]
fn the_first_parent_takes_the_accent_tone_and_the_rest_the_neutral_one() {
    let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), detail_changes())));

    let (first, second) = (style_of(&mut app, "1111111"), style_of(&mut app, "2222222"));

    assert_eq!(first.fg, Some(theme::ACCENT));
    assert_eq!(second.fg, Some(theme::TEXT));
}

#[test]
fn line_counts_are_in_the_diff_colours() {
    let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), detail_changes())));

    let colours = (style_of(&mut app, "+12").fg, style_of(&mut app, "−4").fg);

    assert_eq!(colours, (Some(theme::SUCCESS), Some(theme::DANGER)));
}

macro_rules! badge_cases {
        ($($name:ident: $status:expr => $letter:literal, $colour:expr,)*) => {$(
            #[test]
            fn $name() {
                let changes = Changes {
                    files: vec![changed("zzz", None, $status)],
                    ..Changes::default()
                };
                let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), changes)));

                let style = style_of(&mut app, concat!(" ", $letter, "  zzz"));

                assert_eq!(style.fg, Some($colour));
            }
        )*};
    }

badge_cases! {
    an_added_file_is_marked_a_as_the_gui_marks_it: Change::New => "A", theme::SUCCESS,
    a_modified_file_is_marked_m_as_the_gui_marks_it: Change::Modified => "M", theme::WARNING,
    a_deleted_file_is_marked_d_as_the_gui_marks_it: Change::Deleted => "D", theme::DANGER,
    a_renamed_file_is_marked_r_as_the_gui_marks_it: Change::Renamed => "R", theme::INFO,
    a_typechange_is_marked_t_as_the_gui_marks_it: Change::Typechange => "T", theme::lane(3),
    a_conflicted_file_is_marked_c_as_the_gui_marks_it:
        Change::Conflicted => "C", theme::WARNING,
}

#[test]
fn a_detail_that_would_not_read_shows_why() {
    let mut app = detail_app(Err(TrunkError::new(Code::NotFound, "object not found")));

    let pane = detail_pane(&mut app, 30).join("\n");

    assert!(pane.contains("Could not read"), "{pane}");
    assert!(pane.contains("object not found"), "{pane}");
}

#[test]
fn the_selected_file_is_highlighted_while_the_detail_pane_has_the_focus() {
    let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), detail_changes())));
    app.apply(Action::NextPane, 1);

    app.apply(Action::Move(Motion::Down), 1);

    assert_eq!(style_of(&mut app, "new.rs").bg, Some(theme::SELECTED));
}

#[test]
fn the_file_whose_diff_has_the_focus_stays_highlighted_in_the_files() {
    let mut app = diff_app(Ok(sample_diff()));

    assert_eq!(
        style_in_the_detail_pane(&mut app, "app.rs").bg,
        Some(theme::SELECTED)
    );
}

#[test]
fn selecting_the_last_file_scrolls_the_detail_pane_just_far_enough_to_show_it() {
    let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), detail_changes())));
    app.apply(Action::NextPane, 1);
    app.apply(Action::Move(Motion::Bottom), 1);

    let pane = detail_pane(&mut app, 10);

    assert_eq!(pane[8].trim_end(), "│  A  README.md");
    assert_eq!(app.detail.offset, 14 - 7);
}

#[test]
fn the_focused_detail_pane_shows_its_title_in_the_accent_colour() {
    let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), detail_changes())));
    let unfocused = style_of(&mut app, "1234567").fg;

    app.apply(Action::NextPane, 1);

    assert_eq!(unfocused, Some(theme::TEXT_STRONG));
    assert_eq!(style_of(&mut app, "1234567").fg, Some(theme::ACCENT));
}
