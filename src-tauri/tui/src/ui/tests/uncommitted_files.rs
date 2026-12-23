use trunk_git::status::Change;

use crate::app::{Action, Motion};
use crate::theme;
use crate::ui::tests::apps::{changed, detail_pane, uncommitted, wip_app};
use crate::ui::tests::drawing::{line_with, style_of};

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
    let conflicts = vec![changed("both.rs", None, Change::Conflicted)];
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
    let conflicts = vec![changed("both.rs", None, Change::Conflicted)];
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
    let conflict = changed("both.rs", None, Change::Modified);
    let mut app = wip_app(uncommitted(vec![conflict]));
    app.apply(Action::NextPane, 1);

    app.apply(Action::Move(Motion::Down), 1);
    app.apply(Action::Move(Motion::Down), 1);

    assert_eq!(style_of(&mut app, "new.rs").bg, Some(theme::SELECTED));
}
