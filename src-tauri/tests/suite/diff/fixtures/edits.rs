use trunk_git::diff::DiffRequestOptions;
use trunk_git::widen;
use trunk_lib::file_diff::DiffLine;

use crate::common::context::TestContext;

pub(crate) fn uncommitted_edit(file: &str, before: &str, after: &str) -> TestContext {
    let context = TestContext::builder()
        .with_file(file, before)
        .with_commit("Initial commit")
        .build();
    context.write(file, after);

    context
}

/// Git stores the file with LF and checks it out with CRLF, and `after` is written so.
pub(crate) fn uncommitted_crlf_edit(file: &str, before: &str, after: &str) -> TestContext {
    let context = TestContext::builder()
        .with_file(".gitattributes", "* text eol=crlf\n")
        .with_file(file, before)
        .with_commit("Initial commit")
        .build();
    context.write(file, after.replace('\n', "\r\n"));

    context
}

pub(crate) fn committed_edit(file: &str, before: &str, after: &str) -> TestContext {
    TestContext::builder()
        .with_file(file, before)
        .with_commit("Initial commit")
        .with_file(file, after)
        .with_commit("Edit")
        .build()
}

pub(crate) fn lines_of_edit(file: &str, before: &str, after: &str) -> Vec<DiffLine> {
    let context = uncommitted_edit(file, before, after);

    let mut diff = context.diff_unstaged(file).unwrap();

    diff.hunks.remove(0).lines
}

pub(crate) fn hidden_whitespace_changes(before: &str, after: &str) -> usize {
    let context = uncommitted_edit("a.txt", before, after);
    let ignoring = DiffRequestOptions {
        ignore_whitespace: true,
        ..Default::default()
    };

    context
        .diff_unstaged_with_options("a.txt", &ignoring)
        .unwrap()
        .hidden_whitespace_changes
}

pub(crate) fn assert_spans_cover(line: &DiffLine) {
    let mut covered = 0;
    for span in &line.spans {
        assert_eq!(span.start, covered, "a gap in {line:?}");
        covered = span.end;
    }
    assert_eq!(widen::index(covered), line.content.encode_utf16().count());
}
