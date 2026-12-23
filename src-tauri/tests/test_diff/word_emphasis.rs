use std::fmt::Write as _;

use crate::common::context::TestContext;

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn word_span_basic_pair() {
    let ctx = TestContext::builder()
        .with_file("greet.txt", "hello world\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("greet.txt"), "hello mars\n").unwrap();

    let file_diffs = ctx.diff_unstaged("greet.txt").expect("diff failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    // Find Delete and Add lines
    let del_line = hunk
        .lines
        .iter()
        .find(|l| matches!(l.origin, trunk_lib::file_diff::DiffOrigin::Delete))
        .expect("expected a Delete line");
    let add_line = hunk
        .lines
        .iter()
        .find(|l| matches!(l.origin, trunk_lib::file_diff::DiffOrigin::Add))
        .expect("expected an Add line");

    // Both should have non-empty spans (merged spans always cover content)
    assert!(
        !del_line.spans.is_empty(),
        "Delete line should have non-empty spans"
    );
    assert!(
        !add_line.spans.is_empty(),
        "Add line should have non-empty spans"
    );

    // At least one span on the Delete line should be emphasized (covering "world")
    assert!(
        del_line.spans.iter().any(|s| s.emphasized),
        "Delete line should have at least one emphasized span"
    );
    // At least one span on the Add line should be emphasized (covering "mars")
    assert!(
        add_line.spans.iter().any(|s| s.emphasized),
        "Add line should have at least one emphasized span"
    );

    // Verify the emphasized span on Delete covers "world" in content "hello world\n"
    let del_emph = del_line
        .spans
        .iter()
        .find(|s| s.emphasized)
        .expect("no emphasized span on Delete");
    let del_text = &del_line.content[del_emph.start as usize..del_emph.end as usize];
    assert!(
        del_text.contains("world"),
        "Delete emphasized span should cover 'world', got '{del_text}'"
    );

    // Verify the emphasized span on Add covers "mars" in content "hello mars\n"
    let add_emph = add_line
        .spans
        .iter()
        .find(|s| s.emphasized)
        .expect("no emphasized span on Add");
    let add_text = &add_line.content[add_emph.start as usize..add_emph.end as usize];
    assert!(
        add_text.contains("mars"),
        "Add emphasized span should cover 'mars', got '{add_text}'"
    );
}

#[test]
fn word_span_unpaired_add_has_no_emphasis() {
    let ctx = TestContext::builder()
        .with_file("lines.txt", "line1\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("lines.txt"), "line1\nline2\nline3\n").unwrap();

    let file_diffs = ctx.diff_unstaged("lines.txt").expect("diff failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    // This should be pure Add lines (no Deletes since "line1" is unchanged).
    // All Add lines should have spans but none emphasized (no Delete to pair with).
    let add_lines: Vec<_> = hunk
        .lines
        .iter()
        .filter(|l| matches!(l.origin, trunk_lib::file_diff::DiffOrigin::Add))
        .collect();
    assert!(!add_lines.is_empty(), "expected Add lines");

    for add_line in &add_lines {
        assert!(
            !add_line.spans.iter().any(|s| s.emphasized),
            "Unpaired Add line '{}' should have no emphasized spans",
            add_line.content.trim()
        );
    }
}

#[test]
fn word_span_long_line_skipped() {
    // Create a 600+ character line
    let long_line = "a".repeat(600) + "\n";
    let ctx = TestContext::builder()
        .with_file("long.txt", &long_line)
        .with_commit("Initial commit")
        .build();

    let modified = "b".repeat(600) + "\n";
    std::fs::write(ctx.repo_path().join("long.txt"), &modified).unwrap();

    let file_diffs = ctx.diff_unstaged("long.txt").expect("diff failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    // Both Delete and Add lines should have spans but none emphasized (line > 500 chars)
    for line in &hunk.lines {
        if matches!(
            line.origin,
            trunk_lib::file_diff::DiffOrigin::Delete | trunk_lib::file_diff::DiffOrigin::Add
        ) {
            assert!(
                !line.spans.iter().any(|s| s.emphasized),
                "Line over 500 chars should have no emphasized spans, origin={:?}, len={}",
                line.origin,
                line.content.len()
            );
        }
    }
}

#[test]
fn word_span_dissimilar_skipped() {
    let ctx = TestContext::builder()
        .with_file("dissimilar.txt", "aaa bbb ccc\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("dissimilar.txt"), "xxx yyy zzz\n").unwrap();

    let file_diffs = ctx.diff_unstaged("dissimilar.txt").expect("diff failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    // Completely different content -- emphasis would cover the whole line, so none survives
    for line in &hunk.lines {
        if matches!(
            line.origin,
            trunk_lib::file_diff::DiffOrigin::Delete | trunk_lib::file_diff::DiffOrigin::Add
        ) {
            assert!(
                !line.spans.iter().any(|s| s.emphasized),
                "Dissimilar lines should have no emphasized spans, origin={:?}",
                line.origin
            );
        }
    }
}

#[test]
fn word_span_context_lines_have_no_emphasis() {
    let content: String = (1..=10).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "line {i}");
        out
    });
    let ctx = TestContext::builder()
        .with_file("ctx.txt", &content)
        .with_commit("Initial commit")
        .build();

    let modified: String = (1..=10)
        .map(|i| {
            if i == 5 {
                "changed line 5\n".to_string()
            } else {
                format!("line {i}\n")
            }
        })
        .collect();
    std::fs::write(ctx.repo_path().join("ctx.txt"), &modified).unwrap();

    let file_diffs = ctx.diff_unstaged("ctx.txt").expect("diff failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    let context_lines: Vec<_> = hunk
        .lines
        .iter()
        .filter(|l| matches!(l.origin, trunk_lib::file_diff::DiffOrigin::Context))
        .collect();
    assert!(!context_lines.is_empty(), "expected Context lines");

    for ctx_line in &context_lines {
        assert!(
            !ctx_line.spans.iter().any(|s| s.emphasized),
            "Context line '{}' should have no emphasized spans",
            ctx_line.content.trim()
        );
    }
}

#[test]
fn word_span_covers_entire_content() {
    let ctx = TestContext::builder()
        .with_file("cover.txt", "olá velho mundo 🎉\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("cover.txt"), "olá novo mundo 🎉\n").unwrap();

    let file_diffs = ctx.diff_unstaged("cover.txt").expect("diff failed");
    assert!(!file_diffs.is_empty(), "expected file diffs");
    let hunk = &file_diffs[0].hunks[0];

    // All non-empty lines should have spans covering the entire content
    for line in &hunk.lines {
        if line.content.is_empty() {
            continue;
        }
        assert!(
            !line.spans.is_empty(),
            "Non-empty content should have spans"
        );
        assert_eq!(line.spans[0].start, 0, "First span should start at 0");
        let last_span = line.spans.last().unwrap();
        let utf16_len = line.content.encode_utf16().count();
        assert_eq!(
            last_span.end as usize,
            utf16_len,
            "Last span end ({}) should equal the content's UTF-16 unit count ({}) for line '{}'",
            last_span.end,
            utf16_len,
            line.content.trim()
        );
        // No gaps between spans
        for w in line.spans.windows(2) {
            assert_eq!(
                w[0].end, w[1].start,
                "Spans should be contiguous: span end {} != next start {}",
                w[0].end, w[1].start
            );
        }
    }
}
