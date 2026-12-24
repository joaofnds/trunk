use crate::common::context::TestContext;

/// Thirty numbered lines, one per line, each terminated.
pub(crate) fn numbered_lines() -> Vec<String> {
    (1..=30).map(|n| format!("line {n}")).collect()
}

pub(crate) fn joined(lines: &[String]) -> String {
    lines.join("\n") + "\n"
}

/// Commits thirty lines and rewrites lines 10 and 25, so the file shows two hunks
/// and the second one is the rewrite of line 25.
pub(crate) fn two_rewrites() -> (TestContext, Vec<String>) {
    let rewritten = with_rewritten(&[10, 25]);
    let ctx = edited("two.txt", &with_rewritten(&[]), &rewritten);

    (ctx, rewritten.lines().map(str::to_owned).collect())
}

//
// Every hunk and line action rebuilds a patch as text and has libgit2 parse it back.
// Whatever the text fails to say, a path's spelling, a byte, a mode, that a file is
// new or gone, the action loses.

pub(crate) fn committed(path: &str, content: &str) -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_file(path, content)
        .with_commit("add the files")
        .build()
}

/// A repository holding `path` committed as `before` and reading `after` on disk.
pub(crate) fn edited(path: &str, before: &str, after: &str) -> TestContext {
    let ctx = committed(path, before);
    std::fs::write(ctx.repo_path().join(path), after).unwrap();

    ctx
}

/// The file [`two_rewrites`] commits, with only the lines numbered in `rewritten` changed.
pub(crate) fn with_rewritten(rewritten: &[usize]) -> String {
    let mut lines = numbered_lines();
    for number in rewritten {
        lines[number - 1] = format!("line {number} rewritten");
    }

    joined(&lines)
}
