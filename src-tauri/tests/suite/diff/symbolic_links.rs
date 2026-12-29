mod guides;

use trunk_git::test_repo::replace_with_a_link;
use trunk_lib::file_diff::FileMode::{Link, Plain};

use guides::{linked_guide, one_guide, stage_a_new_link};

#[test]
fn a_new_link_is_one_on_the_new_side_alone() {
    let ctx = one_guide();
    stage_a_new_link(&ctx);

    let diff = ctx.diff_staged("CLAUDE.md").unwrap();

    assert_eq!((diff.old_mode, diff.new_mode), (None, Some(Link)));
}

#[test]
fn a_link_pointed_elsewhere_is_one_on_both_sides() {
    let ctx = linked_guide();
    replace_with_a_link(&ctx.repo(), "CLAUDE.md", "README.md");

    let diff = ctx.diff_unstaged("CLAUDE.md").unwrap();

    assert_eq!((diff.old_mode, diff.new_mode), (Some(Link), Some(Link)));
}

#[test]
fn a_deleted_link_is_one_on_the_old_side_alone() {
    let ctx = linked_guide();
    ctx.delete("CLAUDE.md");

    let diff = ctx.diff_unstaged("CLAUDE.md").unwrap();

    assert_eq!((diff.old_mode, diff.new_mode), (Some(Link), None));
}

#[test]
fn a_file_replaced_by_a_link_is_one_on_the_new_side() {
    let ctx = one_guide();
    replace_with_a_link(&ctx.repo(), "AGENTS.md", "README.md");

    let diff = ctx.diff_unstaged("AGENTS.md").unwrap();

    assert_eq!((diff.old_mode, diff.new_mode), (Some(Plain), Some(Link)));
}

#[test]
fn a_link_replaced_by_a_file_is_one_on_the_old_side() {
    let ctx = linked_guide();
    ctx.delete("CLAUDE.md");
    ctx.write("CLAUDE.md", "# Guide\n");

    let diff = ctx.diff_unstaged("CLAUDE.md").unwrap();

    assert_eq!((diff.old_mode, diff.new_mode), (Some(Link), Some(Plain)));
}
