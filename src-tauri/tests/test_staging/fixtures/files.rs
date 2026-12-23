use crate::common::context::TestContext;

/// Thirty numbered lines, one per line, each terminated.
pub fn numbered_lines() -> Vec<String> {
    (1..=30).map(|n| format!("line {n}")).collect()
}

pub fn joined(lines: &[String]) -> String {
    lines.join("\n") + "\n"
}

/// Commits thirty lines and rewrites lines 10 and 25, so the file shows two hunks
/// and the second one is the rewrite of line 25.
pub fn two_rewrites() -> (TestContext, Vec<String>) {
    let original = numbered_lines();
    let ctx = TestContext::builder()
        .with_file("two.txt", &joined(&original))
        .with_commit("Initial commit")
        .build();
    let mut edited = original;
    edited[9] = "line 10 rewritten".to_string();
    edited[24] = "line 25 rewritten".to_string();
    std::fs::write(ctx.repo_path().join("two.txt"), joined(&edited)).unwrap();
    (ctx, edited)
}

//
// Every hunk and line action rebuilds a patch as text and has libgit2 parse it back.
// Whatever the text fails to say, a path's spelling, a byte, a mode, that a file is
// new or gone, the action loses.

pub fn committed(path: &str, content: &str) -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_file(path, content)
        .with_commit("add the files")
        .build()
}
