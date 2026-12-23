//! A comparison of two commits runs from its base to its target, and neither has to be the
//! other's ancestor.

use trunk_git::diff::DiffRequestOptions;
use trunk_lib::diff_stat::DiffStat;
use trunk_lib::file_diff::{DiffOrigin, DiffStatus};

use crate::common::context::TestContext;
use crate::diff::fixtures::commits::{head_and_parent, head_oid};
use crate::diff::fixtures::divergence::Divergence;

#[test]
fn compare_across_divergent_branches_lists_tree_differences() {
    let Divergence { ctx, main, feature } = Divergence::new();

    let files = ctx.list_compare_files(Some(&main), &feature).unwrap();

    let changes: Vec<_> = files
        .iter()
        .map(|file| (file.path.as_str(), file.status))
        .collect();
    assert_eq!(
        changes,
        [
            ("a.txt", DiffStatus::Modified),
            ("f.txt", DiffStatus::Added)
        ]
    );
}

#[test]
fn compare_file_diff_direction_is_base_to_target() {
    let Divergence { ctx, main, feature } = Divergence::new();

    let files = ctx
        .diff_compare_file(Some(&main), &feature, "a.txt")
        .unwrap();

    let lines: Vec<_> = files[0].hunks[0]
        .lines
        .iter()
        .map(|line| (line.origin, line.content.as_str()))
        .collect();
    assert_eq!(
        lines,
        [(DiffOrigin::Delete, "two\n"), (DiffOrigin::Add, "one\n")]
    );
}

#[test]
fn compare_stat_totals_the_two_tree_diff() {
    let Divergence { ctx, main, feature } = Divergence::new();

    let stat = ctx.compare_stat(Some(&main), &feature).unwrap();

    assert_eq!(
        stat,
        DiffStat {
            files_changed: 2,
            insertions: 2,
            deletions: 1
        }
    );
}

#[test]
fn compare_file_diff_respects_ignore_whitespace() {
    let ctx = TestContext::builder()
        .with_file("indent.rs", "fn main() {\nreturn 0;\n}\n")
        .with_commit("unindented")
        .with_file("indent.rs", "fn main() {\n    return 0;\n}\n")
        .with_commit("indented only")
        .build();
    let (base, tip) = head_and_parent(&ctx);
    let options = DiffRequestOptions {
        ignore_whitespace: true,
        ..Default::default()
    };

    let files = ctx
        .diff_compare_file_with_options(Some(&base), &tip, "indent.rs", &options)
        .unwrap();

    assert!(
        files.iter().all(|file| file.hunks.is_empty()),
        "{files:?} still shows the indentation"
    );
}

/// The oldest commit of a range can be a root commit, which has no parent to compare with.
#[test]
fn compare_with_no_base_diffs_against_the_empty_tree() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\n")
        .with_commit("root")
        .build();

    let files = ctx.list_compare_files(None, &head_oid(&ctx)).unwrap();

    let statuses: Vec<_> = files.iter().map(|file| file.status).collect();
    assert_eq!(statuses, [DiffStatus::Added]);
}
