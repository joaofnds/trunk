use crate::host::fixtures::shown_change::ShownChange;

#[test]
fn the_hunk_the_diff_showed_is_staged() {
    let change = ShownChange::unstaged();
    let hunk = change.hunk_in("diff_unstaged");

    change.act_on(&hunk, "stage_hunk");

    assert_eq!(change.staged_content(), "one\ntwo\nthree\n");
}

#[test]
fn a_line_the_diff_showed_is_staged_alone() {
    let change = ShownChange::unstaged();
    let hunk = change.hunk_in("diff_unstaged");

    change.act_on_the_first_line_of(&hunk, "stage_lines");

    assert_eq!(change.staged_content(), "one\ntwo\n");
}

#[test]
fn the_hunk_the_diff_showed_is_unstaged() {
    let change = ShownChange::staged();
    let hunk = change.hunk_in("diff_staged");

    change.act_on(&hunk, "unstage_hunk");

    assert_eq!(change.staged_content(), "one\n");
}

#[test]
fn a_line_the_diff_showed_is_unstaged_alone() {
    let change = ShownChange::staged();
    let hunk = change.hunk_in("diff_staged");

    change.act_on_the_first_line_of(&hunk, "unstage_lines");

    assert_eq!(change.staged_content(), "one\nthree\n");
}

#[test]
fn the_hunk_the_diff_showed_is_discarded() {
    let change = ShownChange::unstaged();
    let hunk = change.hunk_in("diff_unstaged");

    change.act_on(&hunk, "discard_hunk");

    assert_eq!(change.content(), "one\n");
}

#[test]
fn a_line_the_diff_showed_is_discarded_alone() {
    let change = ShownChange::unstaged();
    let hunk = change.hunk_in("diff_unstaged");

    change.act_on_the_first_line_of(&hunk, "discard_lines");

    assert_eq!(change.content(), "one\nthree\n");
}
