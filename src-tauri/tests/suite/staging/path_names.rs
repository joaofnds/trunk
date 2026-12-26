#[cfg(unix)]
use trunk_git::error::Code;
use trunk_git::git_process;
use trunk_git::staging;

use crate::common::context::TestContext;
use crate::staging::fixtures::files::committed;

#[test]
fn ordinary_file_actions_leave_new_conflicts_and_other_selected_files_untouched() {
    let ctx = TestContext::builder()
        .with_file("edited.txt", "original")
        .with_file("removed.txt", "original")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("edited.txt", "feature change")
        .with_file("removed.txt", "feature change")
        .with_commit("Feature change")
        .checkout("main")
        .with_file("edited.txt", "main change")
        .with_file("removed.txt", "main change")
        .with_commit("Main change")
        .with_conflict("feature")
        .build();
    std::fs::write(ctx.repo_path().join("edited.txt"), "resolved").unwrap();
    std::fs::remove_file(ctx.repo_path().join("removed.txt")).unwrap();

    std::fs::write(ctx.repo_path().join("ordinary"), "keep unstaged").unwrap();
    let before = ctx.get_status().unwrap();
    let refusals = [
        ctx.stage_file("edited.txt"),
        ctx.stage_files(&["ordinary", "edited.txt"]),
        ctx.unstage_file("edited.txt"),
        ctx.unstage_files(&["removed.txt"]),
        ctx.discard_files(&["ordinary", "edited.txt"]),
        ctx.discard_all_of(&["ordinary", "edited.txt"]),
    ]
    .map(|result| result.unwrap_err().code);
    assert_eq!(refusals, [Code::FileConflicted; 6]);
    let after = ctx.get_status().unwrap();
    assert_eq!(after.conflicted.len(), 2);
    assert_eq!(after.staged.len(), before.staged.len());
    assert_eq!(
        std::fs::read(ctx.repo_path().join("ordinary")).unwrap(),
        b"keep unstaged"
    );
}

#[test]
#[cfg(unix)] // Windows does not permit \ in file names.
fn discarding_a_file_with_a_backslash_in_its_name_restores_it() {
    let ctx = committed(r"back\slash", "base\n");
    std::fs::write(ctx.repo_path().join(r"back\slash"), "edit\n").unwrap();

    ctx.discard_file(r"back\slash").unwrap();

    ctx.assert_file_content(r"back\slash", "base\n");
}

#[cfg(unix)]
#[test]
fn a_byte_named_index_entry_and_its_utf8_lookalike_keep_separate_status_and_actions() {
    let ctx = TestContext::builder()
        .with_file("anchor", "base")
        .with_commit("base")
        .build();
    let raw = b"name-\xff".as_slice();
    let label = r"name-\xff";
    std::fs::write(ctx.repo_path().join(label), "keep staged").unwrap();
    ctx.stage_file(label).unwrap();

    ctx.stage_only_in_the_index(raw, b"raw");
    let status = ctx.get_status().unwrap();
    assert_eq!(status.staged.len(), 2);
    assert!(
        status
            .staged
            .iter()
            .any(|f| f.path.text == label && f.path.bytes.as_deref() == Some(raw))
    );
    assert!(
        status
            .staged
            .iter()
            .any(|f| f.path.text == label && f.path.bytes.is_none())
    );
    assert!(
        status
            .unstaged
            .iter()
            .any(|f| f.path.text == label && f.path.bytes.as_deref() == Some(raw))
    );
    #[cfg(target_os = "macos")]
    {
        // APFS cannot restore this pathname. Returning success here would
        // hide a still-deleted working file.
        let result = staging::discard_paths(&ctx.repo(), &[raw]);
        assert!(result.is_err(), "discard must report the refused checkout");
        assert_eq!(
            std::fs::read(ctx.repo_path().join(label)).unwrap(),
            b"keep staged"
        );
    }
    staging::unstage_paths(&ctx.repo(), &[raw]).unwrap();
    assert_eq!(ctx.staged_content(label), "keep staged");
    assert_eq!(ctx.get_status().unwrap().staged.len(), 1);

    ctx.stage_only_in_the_index(raw, b"raw");
    staging::stage_paths(&ctx.repo(), &[raw], git_process::on_path).unwrap();
    assert_eq!(ctx.staged_content(label), "keep staged");
    assert_eq!(ctx.get_status().unwrap().staged.len(), 1);
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn status_and_file_actions_distinguish_git_bytes_from_their_display_spelling() {
    use std::os::unix::ffi::OsStrExt;
    let ctx = TestContext::builder()
        .with_file("anchor", "base")
        .with_commit("base")
        .build();
    let raw = b"name-\xff".as_slice();
    let lookalike = br"name-\xff".as_slice();
    let file = |bytes| ctx.repo_path().join(std::ffi::OsStr::from_bytes(bytes));
    std::fs::write(file(raw), "raw").unwrap();
    std::fs::write(file(lookalike), "other").unwrap();
    let status = ctx.get_status().unwrap();
    let escaped = status
        .unstaged
        .iter()
        .find(|f| f.path.bytes.as_deref() == Some(raw))
        .unwrap();
    assert_eq!(escaped.path.text, r"name-\xff");
    assert!(
        status
            .unstaged
            .iter()
            .any(|f| f.path.text == escaped.path.text && f.path.bytes.is_none())
    );
    staging::stage_paths(&ctx.repo(), &[raw], git_process::on_path).unwrap();
    let status = ctx.get_status().unwrap();
    assert_eq!(status.staged.len(), 1);
    assert_eq!(status.staged[0].path.bytes.as_deref(), Some(raw));
    assert_eq!(status.unstaged.len(), 1);
    std::fs::write(file(raw), "changed").unwrap();
    staging::discard_paths(&ctx.repo(), &[raw]).unwrap();
    assert_eq!(std::fs::read(file(raw)).unwrap(), b"raw");
    staging::unstage_paths(&ctx.repo(), &[raw]).unwrap();
    assert_eq!(ctx.get_status().unwrap().unstaged.len(), 2);
    staging::discard_all(&ctx.repo(), &[raw]).unwrap();
    assert!(!file(raw).exists());
    assert_eq!(std::fs::read(file(lookalike)).unwrap(), b"other");
}

/// libgit2 matches a pathspec with fnmatch unless told otherwise, so a filename
/// carrying `[`, `]`, `*` or `?` selects every file the pattern happens to match.
/// Every hunk and discard path then acts on whichever of them the diff lists first.
mod pathspec_is_literal {
    use super::*;
    const GLOB_NAME: &str = "foo[1].txt";
    const COLLIDING_NAME: &str = "foo1.txt";

    fn context_with_colliding_names() -> TestContext {
        let ctx = TestContext::builder()
            .with_file(GLOB_NAME, "one\ntwo\nthree\n")
            .with_file(COLLIDING_NAME, "one\ntwo\nthree\n")
            .with_commit("Initial commit")
            .build();

        std::fs::write(ctx.repo_path().join(GLOB_NAME), "one\nCHANGED\nthree\n").unwrap();
        std::fs::write(
            ctx.repo_path().join(COLLIDING_NAME),
            "one\nUNTOUCHED\nthree\n",
        )
        .unwrap();
        ctx
    }

    fn read(ctx: &TestContext, name: &str) -> String {
        std::fs::read_to_string(ctx.repo_path().join(name)).unwrap()
    }

    #[test]
    fn discard_hunk_leaves_a_glob_matched_sibling_alone() {
        let ctx = context_with_colliding_names();

        ctx.discard_hunk(GLOB_NAME, 0).unwrap();

        assert_eq!(
            read(&ctx, COLLIDING_NAME),
            "one\nUNTOUCHED\nthree\n",
            "discarding a hunk of {GLOB_NAME} must not touch {COLLIDING_NAME}"
        );
        assert_eq!(read(&ctx, GLOB_NAME), "one\ntwo\nthree\n");
    }

    #[test]
    fn discard_file_leaves_a_glob_matched_sibling_alone() {
        let ctx = context_with_colliding_names();

        staging::discard_paths(&ctx.repo(), &[GLOB_NAME]).unwrap();

        assert_eq!(
            read(&ctx, COLLIDING_NAME),
            "one\nUNTOUCHED\nthree\n",
            "discarding {GLOB_NAME} must not touch {COLLIDING_NAME}"
        );
        assert_eq!(read(&ctx, GLOB_NAME), "one\ntwo\nthree\n");
    }
}
