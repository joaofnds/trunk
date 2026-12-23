use ratatui::Terminal;
use ratatui::backend::TestBackend;
use trunk_git::commit::{Commit, Signature};
use trunk_git::error::{Code, TrunkError};
use trunk_git::refs::{Head, LocalBranch, Refs};
use trunk_git::types::{GraphCommit, RefLabel, RefType};

use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use trunk_git::diff::Origin;

use super::footer::hints;
use super::{draw, keys, page};
use crate::app::{Action, App, Motion, Notice};
use crate::detail::{
    ChangedFile, Changes, Changeset, Detail, RepoPath, Selection, Status, Uncommitted,
};
use crate::diff::FileDiff;
use crate::fixture::{blank_commit, diff_line, hunk, oid};
use crate::{keymap, theme};

const NOW_MINUTE: i64 = 30_000_000;

/// Each screen row as the symbols of its cells, left to right.
fn cells(app: &mut App, width: u16, height: u16) -> Vec<Vec<String>> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| draw(frame, app, NOW_MINUTE)).unwrap();

    let buffer = terminal.backend().buffer();
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| buffer[(x, y)].symbol().to_owned())
                .collect()
        })
        .collect()
}

fn screen(app: &mut App, width: u16, height: u16) -> Vec<String> {
    cells(app, width, height)
        .into_iter()
        .map(|row| row.concat())
        .collect()
}

fn commit() -> GraphCommit {
    let main = RefLabel {
        name: "refs/heads/main".to_owned(),
        short_name: "main".to_owned(),
        ref_type: RefType::LocalBranch,
        is_head: true,
        color_index: 0,
    };
    GraphCommit {
        oid: "c".to_owned(),
        short_oid: "abc1234".to_owned(),
        summary: "feat: add search".to_owned(),
        body: None,
        author_name: "Ada Lovelace".to_owned(),
        author_email: String::new(),
        author_timestamp: (NOW_MINUTE - 60 * 24 * 95) * 60,
        parent_oids: Vec::new(),
        column: 0,
        color_index: 0,
        edges: Vec::new(),
        refs: vec![main],
        is_head: true,
        is_merge: false,
        is_branch_tip: true,
        is_stash: false,
        in_head_chain: true,
        lane_ref: None,
    }
}

fn app() -> App {
    app_of(commit())
}

fn app_of(commit: GraphCommit) -> App {
    let refs = Refs {
        head: Head::Branch("main".to_owned()),
        local: vec![LocalBranch {
            name: "main".to_owned(),
            is_head: true,
            upstream: None,
            tip: Some("c".to_owned()),
            ahead: 0,
            behind: 0,
            last_commit_timestamp: 0,
        }],
        ..Refs::default()
    };

    let mut app = App::new("trunk".to_owned(), &refs, vec![commit], false);
    // The graph's tests measure its columns across the width the detail pane leaves.
    app.apply(Action::ToggleDetail, 1);
    app
}

fn line_with<'a>(screen: &'a [String], text: &str) -> &'a str {
    screen
        .iter()
        .find(|line| line.contains(text))
        .unwrap_or_else(|| panic!("no line holds {text:?} in\n{}", screen.join("\n")))
}

#[test]
fn the_sidebar_lists_branches_under_a_counted_heading_with_head_marked() {
    let mut app = app();

    let screen = screen(&mut app, 120, 10);

    assert!(line_with(&screen, "LOCAL (1)").contains('▾'));
    assert!(line_with(&screen, "• main").contains("HEAD"));
    assert!(screen[0].contains("main"), "{:?}", screen[0]);
}

#[test]
fn a_page_is_the_rows_the_focused_pane_shows() {
    let area = Rect::new(0, 0, 80, 10);
    let mut app = app();
    app.apply(Action::ToggleDetail, 7);
    let graph = page(area, &app);
    app.apply(Action::PreviousPane, 7);
    let sidebar = page(area, &app);
    app.apply(Action::ToggleDetail, 7);
    app.apply(Action::PreviousPane, 7);

    assert_eq!((graph, sidebar, page(area, &app)), (7, 8, 7));
}

#[test]
fn a_hidden_sidebar_gives_the_graph_the_whole_width() {
    let mut app = app();
    app.apply(Action::ToggleSidebar, 7);

    let screen = screen(&mut app, 120, 10);

    assert!(screen[1].starts_with(" BRANCH/TAG"), "{:?}", screen[1]);
    assert!(!screen.iter().any(|line| line.contains("LOCAL")));
}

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

fn footer(app: &mut App) -> String {
    screen(app, 132, 12)[11].clone()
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

/// Presses `keys` on `app`, as [`crate::keyboard::parse`] reads them.
fn typed(app: &mut App, keys: &str) {
    for key in crate::keyboard::parse(keys) {
        keymap::press(app, key, Rect::new(0, 0, 132, 12));
    }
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
        .draw(|frame| draw(frame, &mut app, NOW_MINUTE))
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

macro_rules! wip_files_footer_cases {
        ($($name:ident: $conflicted:expr, [$($move:expr),*] => $expected:expr,)*) => {$(
            #[test]
            fn $name() {
                let changes = uncommitted($conflicted);
                let mut app = wip_app(changes);
                app.apply(Action::FocusRight, 1);
                $(app.apply($move, 1);)*

                let hints = footer(&mut app);

                assert!(hints.starts_with($expected), "{hints:?}");
            }
        )*};
    }

wip_files_footer_cases! {
    the_footer_on_an_unstaged_file_offers_to_stage_it: Vec::new(), []
        => " ? keys   j/k file   enter diff   s stage   e edit   esc back   h/l pane ",
    the_footer_on_a_staged_file_offers_to_unstage_it:
        Vec::new(), [Action::Move(Motion::Down), Action::Move(Motion::Down)]
        => " ? keys   j/k file   enter diff   u unstage   e edit   esc back   h/l pane ",
    the_footer_on_a_conflicted_file_offers_no_staging:
        vec![changed("c.rs", None, Status::Conflicted)], []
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

/// An app on uncommitted changes with `a.rs` open in the diff from `changeset`, after
/// `moves` among the files.
fn wip_diff_app(moves: &[Action], changeset: Changeset) -> App {
    let mut app = wip_app(uncommitted(Vec::new()));
    app.apply(Action::FocusRight, 1);
    for &action in moves {
        app.apply(action, 1);
    }
    app.apply(Action::Open, 1);
    app.show_diff(changeset, "a.rs".into(), Ok(sample_diff()));

    app
}

macro_rules! wip_diff_footer_cases {
        ($($name:ident: [$($move:expr),*], $changeset:expr => $expected:expr,)*) => {$(
            #[test]
            fn $name() {
                let mut app = wip_diff_app(&[$($move),*], $changeset);

                let hints = footer(&mut app);

                assert!(hints.starts_with($expected), "{hints:?}");
            }
        )*};
    }

wip_diff_footer_cases! {
    the_footer_in_an_unstaged_diff_offers_to_stage_the_hunk_under_the_cursor: [], Changeset::Unstaged
        => " ? keys   j/k move   J/K file   }/{ hunk   s stage hunk   e edit   esc back ",
    the_footer_in_a_staged_diff_offers_to_unstage_the_hunk_under_the_cursor:
        [Action::Move(Motion::Down), Action::Move(Motion::Down)], Changeset::Staged
        => " ? keys   j/k move   J/K file   }/{ hunk   u unstage hunk   e edit   esc back ",
}

macro_rules! hint_key_cases {
        ($($name:ident: $app:expr,)*) => {$(
            #[test]
            fn $name() {
                let app = $app;

                let idle: Vec<String> = hints(&app)
                    .into_iter()
                    .flat_map(|(named, _)| named)
                    .filter(|&&key| keymap::action(key).is_none())
                    .map(|key| keys::spelt(std::slice::from_ref(key)))
                    .collect();

                assert_eq!(idle, Vec::<String>::new());
            }
        )*};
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
    every_key_an_unstaged_diff_hints_does_something: wip_diff_app(&[], Changeset::Unstaged),
    every_key_a_staged_diff_hints_does_something: wip_diff_app(
        &[Action::Move(Motion::Down), Action::Move(Motion::Down)],
        Changeset::Staged,
    ),
}

#[test]
fn the_graph_scrolls_to_keep_the_selection_on_screen() {
    let commits = (0..20)
        .map(|n| GraphCommit {
            oid: format!("c{n}"),
            summary: format!("commit number {n}"),
            refs: Vec::new(),
            ..commit()
        })
        .collect();
    let mut app = App::new("trunk".to_owned(), &Refs::default(), commits, false);
    app.apply(Action::ToggleDetail, 7);
    app.apply(Action::Move(Motion::Bottom), 7);

    let screen = screen(&mut app, 120, 10).join("\n");

    assert!(screen.contains("commit number 19"), "{screen}");
    assert!(!screen.contains("commit number 0 "), "{screen}");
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
    for part in ["Ada", "AL", "ago"] {
        assert!(!row.contains(part), "{part:?} shown in {row:?}");
    }
}

#[test]
fn a_branch_shows_how_far_it_is_ahead_of_and_behind_its_upstream() {
    let refs = Refs {
        local: vec![LocalBranch {
            name: "feature".to_owned(),
            is_head: false,
            upstream: None,
            tip: None,
            ahead: 2,
            behind: 1,
            last_commit_timestamp: 0,
        }],
        ..Refs::default()
    };
    let mut app = App::new("trunk".to_owned(), &refs, Vec::new(), false);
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
            name: "feature/notifications-email-digest".to_owned(),
            is_head: false,
            upstream: None,
            tip: Some("c".to_owned()),
            ahead: 0,
            behind: 0,
            last_commit_timestamp: 0,
        }],
        ..Refs::default()
    };
    let mut app = App::new("trunk".to_owned(), &refs, Vec::new(), false);

    let screen = screen(&mut app, 120, 10);

    assert!(line_with(&screen, "feature/").contains("… │"));
}

#[test]
fn a_commit_row_shows_its_ref_node_message_author_and_age() {
    let mut app = app();

    let screen = screen(&mut app, 132, 10);

    let row = line_with(&screen, "feat: add search");
    for part in ["main", "●", "AL", "Ada Lovelace", "3mo ago"] {
        assert!(row.contains(part), "{part:?} missing from {row:?}");
    }
}

fn label(short_name: &str, ref_type: RefType) -> RefLabel {
    RefLabel {
        name: String::new(),
        short_name: short_name.to_owned(),
        ref_type,
        is_head: false,
        color_index: 0,
    }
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
fn a_row_names_a_tag_before_a_remote_branch_as_the_gui_does() {
    let mut commit = commit();
    commit.refs = vec![
        label("origin/main", RefType::RemoteBranch),
        label("v1", RefType::Tag),
    ];
    let mut app = app_of(commit);

    let screen = screen(&mut app, 120, 10);

    assert!(line_with(&screen, "feat: add search").contains("◇ v1"));
}

/// The style of the cell where `text` starts on the screen.
fn style_of(app: &mut App, text: &str) -> Style {
    let mut terminal = Terminal::new(TestBackend::new(132, 30)).unwrap();
    terminal.draw(|frame| draw(frame, app, NOW_MINUTE)).unwrap();
    let buffer = terminal.backend().buffer();

    let cells = buffer.content();
    let width = usize::from(buffer.area.width);
    let wanted: Vec<String> = text.chars().map(String::from).collect();
    let start = (0..cells.len())
        .find(|&at| {
            at % width + wanted.len() <= width
                && (wanted.iter().enumerate()).all(|(i, c)| cells[at + i].symbol() == c)
        })
        .unwrap_or_else(|| panic!("{text:?} is not on the screen"));

    cells[start].style()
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

/// The cell the date starts in on the row whose message is `summary`.
fn date_cell(summary: &str, width: u16) -> Option<usize> {
    let mut commit = commit();
    commit.summary = summary.to_owned();
    let mut app = app_of(commit);

    let rows = cells(&mut app, width, 10);

    let row = rows.iter().find(|row| row.concat().contains("3mo ago"));
    row.and_then(|row| row.iter().position(|symbol| symbol == "3"))
}

macro_rules! alignment_cases {
        ($($name:ident: $summary:expr, $width:expr,)*) => {$(
            #[test]
            fn $name() {
                let plain = date_cell("fix: plain words", $width);

                assert!(plain.is_some(), "no date on the plain row");
                assert_eq!(date_cell($summary, $width), plain);
            }
        )*};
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

fn detail_commit() -> Commit {
    Commit {
        summary: "feat: add search".to_owned(),
        body: Some("Why it matters.".to_owned()),
        author: Signature {
            name: "Ada Lovelace".to_owned(),
            email: "ada@example.invalid".to_owned(),
            time: 1_796_343_240,
            offset_minutes: 0,
        },
        parents: vec![oid("1111111aaaa"), oid("2222222bbbb")],
        ..blank_commit("1234567890abcdef")
    }
}

fn changed(path: &str, old_path: Option<&str>, status: Status) -> ChangedFile {
    ChangedFile {
        path: path.into(),
        old_path: old_path.map(RepoPath::from),
        status,
    }
}

fn detail_changes() -> Changes {
    Changes {
        files: vec![
            changed("src/app.rs", None, Status::Modified),
            changed("src/new.rs", Some("src/old.rs"), Status::Renamed),
            changed("README.md", None, Status::Added),
        ],
        insertions: 12,
        deletions: 4,
    }
}

/// The app with its detail pane shown, holding `read` for the selected commit `c`.
fn detail_app(read: Result<Detail, TrunkError>) -> App {
    let mut app = app();
    app.apply(Action::ToggleDetail, 1);
    app.show_detail(Selection::Commit("c".to_owned()), read);
    app
}

/// The app on a worktree with uncommitted changes, its detail pane showing `changes`
/// for the selected WIP row.
fn wip_app(changes: Uncommitted) -> App {
    let mut app = App::new("trunk".to_owned(), &Refs::default(), vec![commit()], true);
    app.show_detail(Selection::Wip, Ok(Detail::Uncommitted(changes)));
    app
}

/// The detail pane's columns of the screen, which on a 132-cell screen are its last 40.
fn detail_pane(app: &mut App, height: u16) -> Vec<String> {
    cells(app, 132, height)
        .into_iter()
        .map(|row| row[92..].concat())
        .collect()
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
        files: vec![changed("src/a.rs", Some("lib/a.rs"), Status::Renamed)],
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
        parents: vec![oid("1111111aaaa")],
        ..detail_commit()
    };
    let changes = Changes {
        files: vec![changed("a", None, Status::Modified)],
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
    an_added_file_is_marked_a_as_the_gui_marks_it: Status::Added => "A", theme::SUCCESS,
    a_modified_file_is_marked_m_as_the_gui_marks_it: Status::Modified => "M", theme::WARNING,
    a_deleted_file_is_marked_d_as_the_gui_marks_it: Status::Deleted => "D", theme::DANGER,
    a_renamed_file_is_marked_r_as_the_gui_marks_it: Status::Renamed => "R", theme::INFO,
    a_typechange_is_marked_t_as_the_gui_marks_it: Status::Typechange => "T", theme::lane(3),
    a_conflicted_file_is_marked_c_as_the_gui_marks_it:
        Status::Conflicted => "C", theme::WARNING,
}

/// `a.rs` changed on both sides and `new.rs` untracked, with `conflicted` conflicts.
fn uncommitted(conflicted: Vec<ChangedFile>) -> Uncommitted {
    Uncommitted {
        conflicted,
        unstaged: vec![
            changed("a.rs", None, Status::Modified),
            changed("new.rs", None, Status::Added),
        ],
        staged: vec![changed("a.rs", None, Status::Modified)],
    }
}

#[test]
fn the_wip_row_lists_its_unstaged_files_then_its_staged_files() {
    let mut app = wip_app(uncommitted(Vec::new()));

    let pane = detail_pane(&mut app, 30);

    let shown: Vec<&str> = pane.iter().map(|line| line.trim_end()).collect();
    assert_eq!(
        shown[1..11],
        [
            "│ WIP",
            "│ Uncommitted changes",
            "│",
            "│ Unstaged files  2",
            "│  M  a.rs",
            "│  A  new.rs",
            "│",
            "│ Staged files  1",
            "│  M  a.rs",
            "│",
        ]
    );
}

#[test]
fn the_wip_row_with_nothing_staged_still_lists_the_staged_files() {
    let mut nothing_staged = uncommitted(Vec::new());
    nothing_staged.staged.clear();
    let mut app = wip_app(nothing_staged);

    let pane = detail_pane(&mut app, 30);

    assert!(
        line_with(&pane, "Staged files")
            .trim_end()
            .ends_with("Staged files  0")
    );
}

#[test]
fn the_wip_row_lists_its_conflicts_first() {
    let conflicts = vec![changed("both.rs", None, Status::Conflicted)];
    let mut app = wip_app(uncommitted(conflicts));

    let pane = detail_pane(&mut app, 30);

    let shown: Vec<&str> = pane.iter().map(|line| line.trim_end()).collect();
    assert_eq!(
        shown[4..8],
        [
            "│ Conflicted files  1",
            "│  C  both.rs",
            "│",
            "│ Unstaged files  2"
        ]
    );
}

#[test]
fn the_wip_row_leaves_out_an_empty_unstaged_list_beside_its_conflicts() {
    let conflicts = vec![changed("both.rs", None, Status::Conflicted)];
    let mut beside_conflicts = uncommitted(conflicts);
    beside_conflicts.unstaged.clear();
    let mut app = wip_app(beside_conflicts);

    let pane = detail_pane(&mut app, 30).join("\n");

    assert!(!pane.contains("Unstaged files"), "{pane}");
}

#[test]
fn the_selected_wip_file_is_highlighted_under_its_section() {
    let mut app = wip_app(uncommitted(Vec::new()));
    app.apply(Action::NextPane, 1);

    app.apply(Action::Move(Motion::Down), 1);

    assert_eq!(style_of(&mut app, "new.rs").bg, Some(theme::SELECTED));
}

#[test]
fn the_selected_wip_file_is_highlighted_under_its_section_below_a_conflict() {
    let conflict = changed("both.rs", None, Status::Modified);
    let mut app = wip_app(uncommitted(vec![conflict]));
    app.apply(Action::NextPane, 1);

    app.apply(Action::Move(Motion::Down), 1);
    app.apply(Action::Move(Motion::Down), 1);

    assert_eq!(style_of(&mut app, "new.rs").bg, Some(theme::SELECTED));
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

/// The style `text` starts with in the detail pane, columns 92 on of a 132-cell
/// screen.
fn style_in_the_detail_pane(app: &mut App, text: &str) -> Style {
    let mut terminal = Terminal::new(TestBackend::new(132, 12)).unwrap();
    terminal.draw(|frame| draw(frame, app, NOW_MINUTE)).unwrap();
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
fn a_hidden_detail_pane_leaves_the_graph_its_width() {
    let mut app = app();

    let screen = screen(&mut app, 132, 10);

    assert!(screen[1].trim_end().ends_with("SHA"), "{:?}", screen[1]);
}

#[test]
fn the_graph_stops_a_cell_short_of_the_detail_pane() {
    let mut app = detail_app(Err(TrunkError::new(Code::NotFound, "unread")));

    let screen = cells(&mut app, 160, 10);

    let (sha_end, margin, divider) = (&screen[2][118], &screen[2][119], &screen[2][120]);
    assert_eq!(
        (sha_end.as_str(), margin.as_str(), divider.as_str()),
        ("4", " ", "│")
    );
}

#[test]
fn the_focused_detail_pane_shows_its_title_in_the_accent_colour() {
    let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), detail_changes())));
    let unfocused = style_of(&mut app, "1234567").fg;

    app.apply(Action::NextPane, 1);

    assert_eq!(unfocused, Some(theme::TEXT_STRONG));
    assert_eq!(style_of(&mut app, "1234567").fg, Some(theme::ACCENT));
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

fn sample_diff() -> FileDiff {
    FileDiff {
        binary: false,
        hunks: vec![hunk(
            "@@ -9,3 +9,3 @@ fn main()",
            9,
            vec![
                diff_line(Origin::Context, "let a = 1;", Some(9), Some(9)),
                diff_line(Origin::Delete, "let b = 2;", Some(10), None),
                diff_line(Origin::Add, "let b = 3;", None, Some(10)),
                diff_line(Origin::Context, "\tlet c;", Some(11), Some(11)),
            ],
        )],
    }
}

/// The app with the detail of [`detail_changes`] shown and the diff of its first
/// file, `src/app.rs`, open and focused.
fn diff_app(read: Result<FileDiff, TrunkError>) -> App {
    let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), detail_changes())));
    app.apply(Action::NextPane, 1);
    app.apply(Action::Open, 1);
    app.show_diff(
        Changeset::Commit(detail_commit().oid),
        "src/app.rs".into(),
        read,
    );
    app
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

    assert_eq!(header.bg, Some(theme::mix(theme::INFO, theme::RAISED, 6)));
}

#[test]
fn the_line_under_the_diffs_cursor_is_drawn_selected() {
    let mut app = diff_app(Ok(sample_diff()));

    app.apply(Action::Move(Motion::Down), 1);

    assert_eq!(style_of(&mut app, "let a = 1;").bg, Some(theme::SELECTED));
}

/// The style of the graph pane's last column on the row that shows `text`.
fn style_at_the_graph_panes_edge(app: &mut App, text: &str) -> Style {
    let mut terminal = Terminal::new(TestBackend::new(132, 12)).unwrap();
    terminal.draw(|frame| draw(frame, app, NOW_MINUTE)).unwrap();
    let buffer = terminal.backend().buffer();

    let row = (0..12)
        .find(|&y| {
            let line: String = (0..132).map(|x| buffer[(x, y)].symbol()).collect();
            line.contains(text)
        })
        .unwrap_or_else(|| panic!("{text:?} is not on the screen"));
    buffer[(90, row)].style()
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

    assert_eq!(edge.bg, Some(theme::mix(theme::INFO, theme::RAISED, 6)));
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

/// The graph pane's columns of a 132-cell screen.
fn graph_pane(app: &mut App, height: u16) -> Vec<String> {
    cells(app, 132, height)
        .into_iter()
        .map(|row| row[33..91].concat())
        .collect()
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
                Status::Modified,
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
fn the_key_list_shows_over_the_panes() {
    let mut app = app();
    app.apply(Action::Help, 1);

    let screen = screen(&mut app, 132, 30);

    assert!(line_with(&screen, "J/K").contains("next or previous file"));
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
