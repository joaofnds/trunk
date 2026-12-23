//! A file whose last line has no newline at its end, which a patch marks beside the line, on
//! each side that lacks one.

use crate::staging::fixtures::diffs::lines_reading;
use crate::staging::fixtures::files::edited;

const BEFORE: &str = "a\nb\nc\nd";
const BOTH_ENDS_CHANGED: &str = "A\nb\nc\nD";

#[test]
fn stage_lines_stages_the_first_line_of_a_file_without_a_trailing_newline() {
    let ctx = edited("tail.txt", BEFORE, BOTH_ENDS_CHANGED);
    let shown = ctx.diff_unstaged("tail.txt").unwrap();

    ctx.stage_lines("tail.txt", 0, &lines_reading(&shown, &["-a", "+A"]))
        .unwrap();

    assert_eq!(ctx.staged_content("tail.txt"), "A\nb\nc\nd");
}

#[test]
fn stage_lines_stages_the_unterminated_last_line_of_a_file() {
    let ctx = edited("tail.txt", BEFORE, BOTH_ENDS_CHANGED);
    let shown = ctx.diff_unstaged("tail.txt").unwrap();

    ctx.stage_lines("tail.txt", 0, &lines_reading(&shown, &["-d", "+D"]))
        .unwrap();

    assert_eq!(ctx.staged_content("tail.txt"), "a\nb\nc\nD");
}

#[test]
fn stage_lines_stages_a_newly_added_trailing_newline() {
    let ctx = edited("tail.txt", BEFORE, "a\nb\nc\nd\n");
    let shown = ctx.diff_unstaged("tail.txt").unwrap();

    ctx.stage_lines("tail.txt", 0, &lines_reading(&shown, &["-d", "+d"]))
        .unwrap();

    assert_eq!(ctx.staged_content("tail.txt"), "a\nb\nc\nd\n");
}

#[test]
fn discard_lines_discards_a_change_to_an_unterminated_last_line() {
    let ctx = edited("tail.txt", BEFORE, BOTH_ENDS_CHANGED);
    let shown = ctx.diff_unstaged("tail.txt").unwrap();

    ctx.discard_lines("tail.txt", 0, &lines_reading(&shown, &["-d", "+D"]))
        .unwrap();

    let on_disk = std::fs::read_to_string(ctx.repo_path().join("tail.txt")).unwrap();
    assert_eq!(on_disk, "A\nb\nc\nd");
}

#[test]
fn unstage_lines_unstages_a_change_to_an_unterminated_last_line() {
    let ctx = edited("tail.txt", BEFORE, BOTH_ENDS_CHANGED);
    ctx.stage_file("tail.txt").unwrap();
    let shown = ctx.diff_staged("tail.txt").unwrap();

    ctx.unstage_lines("tail.txt", 0, &lines_reading(&shown, &["-d", "+D"]))
        .unwrap();

    assert_eq!(ctx.staged_content("tail.txt"), "A\nb\nc\nd");
}

#[test]
fn stage_lines_keeps_a_line_added_after_an_unterminated_last_line_on_its_own_line() {
    let ctx = edited("tail.txt", "a\nb\n}", "a\nb\n}\nfunc tail()\n");
    let shown = ctx.diff_unstaged("tail.txt").unwrap();

    ctx.stage_lines("tail.txt", 0, &lines_reading(&shown, &["+func tail()"]))
        .unwrap();

    assert_eq!(ctx.staged_content("tail.txt"), "a\nb\n}\nfunc tail()\n");
}

#[test]
fn stage_lines_of_the_terminated_copy_of_an_unterminated_last_line_adds_only_its_newline() {
    let ctx = edited("tail.txt", "a\nb\n}", "a\nb\n}\nfunc tail()\n");
    let shown = ctx.diff_unstaged("tail.txt").unwrap();

    ctx.stage_lines("tail.txt", 0, &lines_reading(&shown, &["+}"]))
        .unwrap();

    assert_eq!(ctx.staged_content("tail.txt"), "a\nb\n}\n");
}

#[test]
fn stage_lines_keeps_every_selected_addition_after_a_changed_unterminated_last_line() {
    let ctx = edited(
        "tail.txt",
        "if (a) {\n\tb();\n}",
        "if (a) {\n\tb();\n} else {\n\tc();\n}\n",
    );
    let shown = ctx.diff_unstaged("tail.txt").unwrap();
    let added = lines_reading(&shown, &["+} else {", "+\tc();", "+}"]);

    ctx.stage_lines("tail.txt", 0, &added).unwrap();

    assert_eq!(
        ctx.staged_content("tail.txt"),
        "if (a) {\n\tb();\n}\n} else {\n\tc();\n}\n"
    );
}
