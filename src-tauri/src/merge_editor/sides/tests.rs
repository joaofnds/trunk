use trunk_git::test_repo::{TestRepository, conflict};

use super::*;
use crate::syntax::MergedSpan;

const PATH: &str = "shortcuts.ts";

fn conflicted_over_a_shortcut() -> TestRepository {
    let repository = TestRepository::new_empty();
    conflict(
        &repository.repo(),
        PATH,
        [
            "const shortcut = 'Ctrl+A';",
            "const shortcut = 'Ctrl+F';",
            "const shortcut = 'Ctrl+K';",
        ],
    );

    repository
}

fn text_of(spans: &[MergedSpan], line: &str, keep: impl Fn(&&MergedSpan) -> bool) -> String {
    let units: Vec<u16> = line.encode_utf16().collect();

    spans
        .iter()
        .filter(keep)
        .map(|span| String::from_utf16(&units[span.start as usize..span.end as usize]).unwrap())
        .collect()
}

#[test]
fn the_editor_gets_the_words_that_changed_between_the_lines_that_pair_up() {
    let repository = conflicted_over_a_shortcut();
    let current = "const shortcut = '🌍 Ctrl+O';";
    let incoming = "const shortcut = '🌍 Ctrl+K';";
    repository.write(
        PATH,
        format!("<<<<<<< HEAD\n// local edit\n{current}\n=======\n{incoming}\n>>>>>>> feature\n"),
    );

    let shown = MergeSides::read(&repository.repo(), PATH, MergeReadPurpose::Editor)
        .unwrap()
        .presentation;

    let emphasized = |span: &&MergedSpan| span.emphasized;
    assert_eq!(shown.conflict_partners[&0], [None, Some(0)]);
    assert_eq!(text_of(&shown.ours_spans[&2], current, emphasized), "O");
    assert_eq!(text_of(&shown.theirs_spans[&1], incoming, emphasized), "K");
}

#[test]
fn the_editor_gets_the_colors_of_every_line() {
    let repository = conflicted_over_a_shortcut();
    let current = "const shortcut = 'Ctrl+F';";

    let shown = MergeSides::read(&repository.repo(), PATH, MergeReadPurpose::Editor)
        .unwrap()
        .presentation;

    let colored = |class: &'static str| move |span: &&MergedSpan| span.syntax_class == class;
    let spans = &shown.ours_spans[&1];
    assert_eq!(text_of(spans, current, colored("syn-keyword")), "const");
    assert_eq!(text_of(spans, current, colored("syn-string")), "Ctrl+F");
    assert_eq!(text_of(spans, current, |_| true), current);
}

#[test]
fn taking_a_side_gets_neither() {
    let repository = conflicted_over_a_shortcut();

    let shown = MergeSides::read(&repository.repo(), PATH, MergeReadPurpose::Resolution)
        .unwrap()
        .presentation;

    assert!(shown.conflict_partners.is_empty());
    assert!(shown.ours_spans.is_empty());
    assert!(shown.theirs_spans.is_empty());
}
