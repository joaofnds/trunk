use trunk_lib::file_diff::DiffLine;

use super::when_a_hunk_starts_inside_a_string::BEFORE;

pub(super) fn has_syntax(line: &DiffLine, class: &str) -> bool {
    line.spans.iter().any(|span| span.syntax_class == class)
}

pub(super) fn after() -> String {
    BEFORE.replace("    stmt\n", "    stmt.clone()\n")
}

pub(super) fn assert_colored_by_the_whole_file(lines: &[DiffLine]) {
    assert_eq!(lines[0].content, "FROM t WHERE x = 1\";\n");
    assert!(has_syntax(&lines[0], "syn-string"), "{:?}", lines[0]);
    assert_eq!(lines[1].content, "    let mut stmt = sql;\n");
    assert!(has_syntax(&lines[1], "syn-keyword"), "{:?}", lines[1]);
}
