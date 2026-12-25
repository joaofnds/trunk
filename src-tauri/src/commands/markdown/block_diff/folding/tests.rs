use super::Window;
use crate::commands::markdown::block_diff::leaf_diff::LeafDiff;
use crate::commands::markdown::block_diff::lines::{ChangedLines, Side, Sides};
use crate::commands::markdown::blocks::{Container, Content, extract_blocks};
use crate::commands::markdown::document::Document;
use crate::repo_path::fixture::REPO;
use trunk_git::blob_reader::RevSpec;

fn list(markdown: &str) -> Container {
    let block = extract_blocks(
        markdown,
        Document {
            repo: &REPO,
            path: "d.md",
            rev: &RevSpec::Head,
        },
    )
    .remove(0);
    match block.content {
        Content::Leaves(container) => container,
        Content::Whole { .. } => panic!("a list has leaves"),
    }
}

/// The after side's leaves that stay when no line counts as changed.
fn kept_with_no_changed_line(before: &str, after: &str) -> Option<Vec<bool>> {
    let (before, after) = (list(before), list(after));
    let nothing = || ChangedLines::from_iter([]);
    let window = Window {
        changed: &Sides {
            before: nothing(),
            after: nothing(),
        },
        context_lines: 0,
    };

    window.leaves_kept(&LeafDiff::new(&before, &after), Side::After)
}

#[test]
fn a_container_with_nothing_to_keep_folds_nothing_rather_than_everything() {
    let list = "- one\n- two\n- three\n";

    assert_eq!(kept_with_no_changed_line(list, list), None);
}

#[test]
fn a_leaf_marked_as_changed_stays_though_no_changed_line_is_near() {
    let kept = kept_with_no_changed_line("- one\n- two\n- three\n", "- one\n- other\n- three\n");

    assert_eq!(kept, Some(vec![false, true, false]));
}
