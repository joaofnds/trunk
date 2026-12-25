use trunk_git::error::Code;

use crate::stash::fixtures::untracked::{
    commit, ctx_with_an_untracked_file_stashed, stash_with_untracked_files,
};

#[test]
fn stash_apply_brings_an_untracked_file_back_untracked() {
    let ctx = ctx_with_an_untracked_file_stashed();

    ctx.stash_apply(ctx.top_stash_oid()).unwrap();

    ctx.assert_file_content("file.txt", "stashed");
    ctx.assert_file_content("new.txt", "stashed untracked");
    ctx.assert_file_unstaged("new.txt");
}

#[test]
fn stash_apply_accepts_the_same_file_committed_since() {
    let ctx = ctx_with_an_untracked_file_stashed();
    commit(&ctx, "new.txt", "stashed untracked");

    ctx.stash_apply(ctx.top_stash_oid()).unwrap();

    ctx.assert_file_content("file.txt", "stashed");
    ctx.assert_file_content("new.txt", "stashed untracked");
}

#[test]
fn a_conflicting_stash_leaves_its_untracked_file_untracked() {
    let ctx = ctx_with_an_untracked_file_stashed();
    commit(&ctx, "file.txt", "committed since");

    let conflicted = ctx.stash_apply(ctx.top_stash_oid()).unwrap_err();

    assert_eq!(conflicted.code, Code::ConflictState);
    ctx.assert_file_content("new.txt", "stashed untracked");
    ctx.assert_file_unstaged("new.txt");
}

mod when_the_apply_is_refused {
    use super::*;

    #[test]
    fn no_untracked_file_is_written() {
        let ctx = ctx_with_an_untracked_file_stashed();
        std::fs::write(ctx.repo_path().join("file.txt"), "edit").unwrap();

        let refused = ctx.stash_apply(ctx.top_stash_oid()).unwrap_err();

        assert_eq!(refused.code, Code::StashOverwritesChanges);
        assert!(!ctx.repo_path().join("new.txt").exists());
    }

    #[test]
    fn an_ignored_file_in_the_way_keeps_its_content() {
        let ctx = ctx_with_an_untracked_file_stashed();
        commit(&ctx, ".gitignore", "new.txt\n");
        std::fs::write(ctx.repo_path().join("new.txt"), "ignored").unwrap();

        let refused = ctx.stash_apply(ctx.top_stash_oid()).unwrap_err();

        assert_eq!(refused.code, Code::StashOverwritesChanges);
        assert!(refused.message.contains("new.txt"), "{}", refused.message);
        ctx.assert_file_content("new.txt", "ignored");
        ctx.assert_file_content("file.txt", "base");
    }

    #[test]
    fn a_file_committed_since_in_the_same_place_keeps_its_content() {
        let ctx = ctx_with_an_untracked_file_stashed();
        commit(&ctx, "new.txt", "committed since");

        let refused = ctx.stash_apply(ctx.top_stash_oid()).unwrap_err();

        assert_eq!(refused.code, Code::StashOverwritesChanges);
        assert!(refused.message.contains("new.txt"), "{}", refused.message);
        ctx.assert_file_content("new.txt", "committed since");
        ctx.assert_file_content("file.txt", "base");
    }

    #[test]
    fn a_file_committed_since_where_the_stash_needs_a_folder_keeps_its_content() {
        let ctx = ctx_with_an_untracked_file_stashed();
        ctx.stash_drop(ctx.top_stash_oid()).unwrap();
        std::fs::create_dir(ctx.repo_path().join("notes")).unwrap();
        std::fs::write(ctx.repo_path().join("notes/new.txt"), "stashed").unwrap();
        stash_with_untracked_files(&ctx);
        commit(&ctx, "notes", "committed since");

        let refused = ctx.stash_apply(ctx.top_stash_oid()).unwrap_err();

        assert_eq!(refused.code, Code::StashOverwritesChanges);
        ctx.assert_file_content("notes", "committed since");
    }
}
