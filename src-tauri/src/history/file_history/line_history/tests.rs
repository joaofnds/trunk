use super::*;
use trunk_git::error::Code;

const LEO: &str = "1111111111111111111111111111111111111111";
const MIA: &str = "2222222222222222222222222222222222222222";

fn record(commit: &str, patch: &str) -> String {
    format!(
        "\x1e{commit}\0\0Leo\0leo@example.invalid\x00200\0Ci\0ci@example.invalid\x00300\0Wait\0\n{patch}"
    )
}

fn changes_in(records: &str) -> Result<Vec<LineChange>, TrunkError> {
    let log = LineLog {
        path: &"retry.ts".into(),
        records: records.as_bytes(),
    };

    log.changes()
}

const EDIT: &str = "\ndiff --git a/retry.ts b/retry.ts\nindex 1..2 100644\n--- a/retry.ts\n+++ b/retry.ts\n@@ -2,1 +2,1 @@ fn\n-max\n+MAX\n";

#[test]
fn a_merge_that_changed_the_lines_while_joining_keeps_the_path_read_before_it() {
    let rename = "\ndiff --git a/old.ts b/retry.ts\nindex 1..2 100644\n--- a/old.ts\n+++ b/retry.ts\n@@ -2,1 +2,1 @@\n-max\n+MAX\n";
    let output = record(LEO, rename) + &record(MIA, "");

    let changes = changes_in(&output).unwrap();

    let merge = &changes[1];
    assert_eq!(
        (
            merge.file.path.text.as_str(),
            &merge.file.change,
            &merge.lines
        ),
        ("old.ts", &Change::Edited, &None)
    );
}

#[test]
fn a_version_git_compares_as_binary_holds_no_lines() {
    let binary = "\ndiff --git a/retry.ts b/retry.ts\nindex 1..2 100644\nBinary files a/retry.ts and b/retry.ts differ\n";
    let output = record(LEO, binary);

    let changes = changes_in(&output).unwrap();

    assert_eq!(changes[0].lines, None);
}

#[test]
fn a_hunk_line_git_does_not_print_is_refused() {
    let output = record(LEO, &EDIT.replace("+MAX\n", "+MAX\n?MAX\n"));

    let error = changes_in(&output).unwrap_err();

    assert_eq!(error.code, Code::FileHistoryOutput);
}

#[test]
fn a_hunk_header_that_leaves_out_a_count_of_one_reads_one_line() {
    let output = record(LEO, &EDIT.replace("@@ -2,1 +2,1 @@", "@@ -2 +2 @@"));

    let changes = changes_in(&output).unwrap();

    assert_eq!(
        changes[0].lines,
        Some(FollowedLines {
            number: 2,
            text: "MAX".to_owned(),
            written: 1,
        })
    );
}

#[test]
fn a_hunk_shorter_than_its_header_counts_is_refused() {
    let output = record(LEO, &EDIT.replace("+2,1", "+2,2"));

    let error = changes_in(&output).unwrap_err();

    assert_eq!(error.code, Code::FileHistoryOutput);
}

#[test]
fn a_patch_naming_only_one_side_is_refused() {
    let output = record(LEO, &EDIT.replace("--- a/retry.ts\n", ""));

    let error = changes_in(&output).unwrap_err();

    assert_eq!(error.code, Code::FileHistoryOutput);
}
