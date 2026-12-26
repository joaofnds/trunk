use trunk_lib::operation::reset::ResetMode;

use crate::commit_actions::fixtures::changes::{ChangedPaths, changed_paths};
use crate::commit_actions::fixtures::history::with_a_staged_and_an_unstaged_edit;

#[test]
fn a_soft_reset_moves_head_and_keeps_the_later_commit_and_the_staged_edit_staged() {
    let (ctx, first) = with_a_staged_and_an_unstaged_edit();

    ctx.reset_to_commit(&first, ResetMode::Soft).unwrap();

    assert_eq!(ctx.resolve_ref("HEAD").unwrap(), first);
    assert_eq!(
        changed_paths(&ctx),
        ChangedPaths {
            staged: vec!["later.txt".to_owned(), "staged.txt".to_owned()],
            unstaged: vec!["unstaged.txt".to_owned()],
        }
    );
    ctx.assert_file_content("staged.txt", "staged edit");
    ctx.assert_file_content("unstaged.txt", "unstaged edit");
}

#[test]
fn a_mixed_reset_moves_head_and_keeps_every_edit_in_the_working_tree_alone() {
    let (ctx, first) = with_a_staged_and_an_unstaged_edit();

    ctx.reset_to_commit(&first, ResetMode::Mixed).unwrap();

    assert_eq!(ctx.resolve_ref("HEAD").unwrap(), first);
    assert_eq!(
        changed_paths(&ctx),
        ChangedPaths {
            staged: vec![],
            unstaged: vec![
                "later.txt".to_owned(),
                "staged.txt".to_owned(),
                "unstaged.txt".to_owned(),
            ],
        }
    );
    ctx.assert_file_content("staged.txt", "staged edit");
    ctx.assert_file_content("unstaged.txt", "unstaged edit");
}

#[test]
fn a_hard_reset_moves_head_and_leaves_the_files_as_that_commit_has_them() {
    let (ctx, first) = with_a_staged_and_an_unstaged_edit();

    ctx.reset_to_commit(&first, ResetMode::Hard).unwrap();

    assert_eq!(ctx.resolve_ref("HEAD").unwrap(), first);
    assert_eq!(
        changed_paths(&ctx),
        ChangedPaths {
            staged: vec![],
            unstaged: vec![],
        }
    );
    ctx.assert_file_content("staged.txt", "base");
    ctx.assert_file_content("unstaged.txt", "base");
}
