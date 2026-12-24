use trunk_lib::file_diff::DiffLine;

use crate::common::context::TestContext;

/// The first hunk's lines once `file`, committed as `before`, reads `after` on disk.
pub(crate) fn lines_of_edit(file: &str, before: &str, after: &str) -> Vec<DiffLine> {
    let ctx = TestContext::builder()
        .with_file(file, before)
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join(file), after).unwrap();

    let mut diff = ctx.diff_unstaged(file).unwrap();
    diff.remove(0).hunks.remove(0).lines
}

/// Check that a line's spans run from its start to its end without a gap.
pub(crate) fn assert_spans_cover(line: &DiffLine) {
    let mut covered = 0;
    for span in &line.spans {
        assert_eq!(span.start, covered, "a gap in {line:?}");
        covered = span.end;
    }
    assert_eq!(covered as usize, line.content.encode_utf16().count());
}
