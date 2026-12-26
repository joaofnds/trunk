use crate::common::context::TestContext;
use crate::diff::fixtures::drawn::drawn;
use crate::diff::fixtures::edits::uncommitted_edit;

#[test]
fn a_staged_edit_shows_the_line_committed_and_the_line_staged() {
    let ctx = uncommitted_edit("a.txt", "one\n", "two\n");
    ctx.stage_file("a.txt").unwrap();
    ctx.write("a.txt", "three\n");

    let file = ctx.diff_staged("a.txt").unwrap();

    assert_eq!(drawn(&file), "-one\n+two\n");
}

#[test]
fn a_file_staged_before_the_first_commit_shows_every_line_as_added() {
    let ctx = TestContext::new_empty();
    ctx.write("a.txt", "one\n");
    ctx.stage_file("a.txt").unwrap();

    let file = ctx.diff_staged("a.txt").unwrap();

    assert_eq!(drawn(&file), "+one\n");
}
