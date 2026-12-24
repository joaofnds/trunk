use crate::common::context::TestContext;

/// `file.txt` holds `lines` ending in CRLF in the working tree and in LF in git.
fn checked_out_with_crlf(lines: &str) -> TestContext {
    let ctx = TestContext::builder()
        .with_file(".gitattributes", "*.txt text eol=crlf\n")
        .with_file("file.txt", lines)
        .with_commit("base")
        .build();
    write_crlf(&ctx, lines);
    ctx.stage_file("file.txt").unwrap();
    ctx
}

fn write_crlf(ctx: &TestContext, lines: &str) {
    std::fs::write(ctx.repo_path().join("file.txt"), crlf(lines)).unwrap();
}

fn crlf(lines: &str) -> String {
    lines.replace('\n', "\r\n")
}

#[test]
fn stash_save_puts_the_file_back_with_the_endings_it_had() {
    let ctx = checked_out_with_crlf("one\n");
    write_crlf(&ctx, "two\n");
    ctx.stage_file("file.txt").unwrap();

    ctx.stash_save("wip").unwrap();

    ctx.assert_file_content("file.txt", &crlf("one\n"));
}

#[test]
fn stash_save_keeps_an_unstaged_edit_to_another_line() {
    let ctx = checked_out_with_crlf("1\n2\n3\n4\n5\n");
    write_crlf(&ctx, "staged\n2\n3\n4\n5\n");
    ctx.stage_file("file.txt").unwrap();
    write_crlf(&ctx, "staged\n2\n3\n4\nunstaged\n");

    ctx.stash_save("wip").unwrap();

    ctx.assert_file_content("file.txt", &crlf("1\n2\n3\n4\nunstaged\n"));
}
