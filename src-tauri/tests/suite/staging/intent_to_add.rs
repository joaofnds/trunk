use trunk_git::error::Code;
use trunk_git::status::Change;

use crate::staging::fixtures::marked::marked_intent_to_add;

#[test]
fn discarding_a_file_marked_intent_to_add_deletes_it() {
    let ctx = marked_intent_to_add("one\n");

    ctx.discard_file("new.txt").unwrap();

    assert!(!ctx.repo_path().join("new.txt").exists());
    ctx.assert_status_clean();
}

#[test]
fn discarding_all_deletes_a_file_marked_intent_to_add() {
    let ctx = marked_intent_to_add("one\n");

    ctx.discard_all().unwrap();

    assert!(!ctx.repo_path().join("new.txt").exists());
    ctx.assert_status_clean();
}

#[test]
fn stashing_leaves_a_file_marked_intent_to_add_as_it_was() {
    let ctx = marked_intent_to_add("one\n");
    std::fs::write(ctx.repo_path().join("README.md"), "staged\n").unwrap();
    ctx.stage_file("README.md").unwrap();

    ctx.stash_save("staged only").unwrap();

    ctx.assert_file_content("README.md", "hello\n");
    ctx.assert_file_content("new.txt", "one\n");
    ctx.assert_file_unstaged("new.txt");
}

#[test]
fn a_file_marked_intent_to_add_is_nothing_to_stash() {
    let ctx = marked_intent_to_add("one\n");

    let refused = ctx.stash_save("nothing staged").unwrap_err();

    assert_eq!(refused.code, Code::NothingToStash);
}

#[test]
fn the_diff_of_a_file_marked_intent_to_add_is_of_a_new_file() {
    let ctx = marked_intent_to_add("one\n");

    let diff = ctx.diff_unstaged("new.txt").unwrap();

    assert_eq!(diff.status, Some(Change::New));
}

#[test]
fn an_empty_file_marked_intent_to_add_counts_among_the_changed_files() {
    let ctx = marked_intent_to_add("");

    let stat = ctx.wip_diff_stats().unwrap();

    assert_eq!(stat.files_changed, 1);
}
