use trunk_git::diff::DiffRequestOptions;
use trunk_git::file_stat::FileStat;
use trunk_git::status::Change;

use crate::common::context::TestContext;
use crate::diff::fixtures::commits::{head_and_parent, head_oid};
use crate::diff::fixtures::divergence::Divergence;
use crate::diff::fixtures::drawn::drawn;

#[test]
fn compare_across_divergent_branches_lists_tree_differences() {
    let Divergence {
        context,
        main,
        feature,
    } = Divergence::new();

    let files = context.list_compare_files(Some(&main), &feature).unwrap();

    let changes: Vec<_> = files
        .iter()
        .map(|file| (file.path.as_bytes(), file.change))
        .collect();
    assert_eq!(
        changes,
        [
            (b"a.txt".as_slice(), Change::Modified),
            (b"f.txt".as_slice(), Change::New)
        ]
    );
}

#[test]
fn compare_file_diff_direction_is_base_to_target() {
    let Divergence {
        context,
        main,
        feature,
    } = Divergence::new();

    let file = context
        .diff_compare_file(Some(&main), &feature, "a.txt")
        .unwrap();

    assert_eq!(drawn(&file), "-two\n+one\n");
}

#[test]
fn compare_stat_counts_each_file_of_the_two_tree_diff() {
    let Divergence {
        context,
        main,
        feature,
    } = Divergence::new();

    let stat = context.compare_stat(Some(&main), &feature).unwrap();

    assert_eq!(
        stat,
        [
            FileStat {
                path: "a.txt".into(),
                insertions: 1,
                deletions: 1
            },
            FileStat {
                path: "f.txt".into(),
                insertions: 1,
                deletions: 0
            },
        ]
    );
}

#[test]
fn compare_file_diff_respects_ignore_whitespace() {
    let context = TestContext::builder()
        .with_file("indent.rs", "fn main() {\nreturn 0;\n}\n")
        .with_commit("unindented")
        .with_file("indent.rs", "fn main() {\n    return 0;\n}\n")
        .with_commit("indented only")
        .build();
    let (base, tip) = head_and_parent(&context);
    let options = DiffRequestOptions {
        ignore_whitespace: true,
        ..Default::default()
    };

    let file = context
        .diff_compare_file_with_options(Some(&base), &tip, "indent.rs", &options)
        .unwrap();

    assert!(
        file.hunks.is_empty(),
        "{file:?} still shows the indentation"
    );
}

#[test]
fn compare_with_no_base_diffs_against_the_empty_tree() {
    let context = TestContext::builder()
        .with_file("a.txt", "one\n")
        .with_commit("root")
        .build();

    let files = context
        .list_compare_files(None, &head_oid(&context))
        .unwrap();

    let changes: Vec<_> = files.iter().map(|file| file.change).collect();
    assert_eq!(changes, [Change::New]);
}
