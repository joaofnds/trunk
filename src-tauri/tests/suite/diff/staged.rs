use crate::common::context::TestContext;
use crate::diff::fixtures::drawn::drawn;
use crate::diff::fixtures::edits::uncommitted_edit;

#[test]
fn a_staged_edit_shows_the_line_committed_and_the_line_staged() {
    let context = uncommitted_edit("a.txt", "one\n", "two\n");
    context.stage_file("a.txt").unwrap();
    context.write("a.txt", "three\n");

    let file = context.diff_staged("a.txt").unwrap();

    assert_eq!(drawn(&file), "-one\n+two\n");
}

#[test]
fn a_file_staged_before_the_first_commit_shows_every_line_as_added() {
    let context = TestContext::new_empty();
    context.write("a.txt", "one\n");
    context.stage_file("a.txt").unwrap();

    let file = context.diff_staged("a.txt").unwrap();

    assert_eq!(drawn(&file), "+one\n");
}
