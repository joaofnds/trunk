mod from_a_linked_worktrees_tab;
mod offers_without_a_warning;
mod refuses_and_changes_nothing;
mod when_it_holds_work;

use trunk_git::error::Code;
use trunk_git::test_repo::HeldMode;
use trunk_git::worktree::{BranchHold, Refusal, RemovalRisk, WorktreeRemoval};

use crate::common::context::TestContext;

fn repo_with_branch(branch: &str) -> TestContext {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    ctx.create_branch(branch, None).unwrap();
    ctx.checkout_branch("main").unwrap();
    ctx
}

fn removal(name: &str, path: &std::path::Path, go_ahead: bool) -> WorktreeRemoval {
    WorktreeRemoval {
        name: name.into(),
        path: path.display().to_string(),
        go_ahead,
    }
}

fn worktree_names(ctx: &TestContext) -> Vec<String> {
    ctx.repo()
        .worktrees()
        .unwrap()
        .iter()
        .filter_map(|name| name.ok().flatten().map(str::to_owned))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[test]
fn removes_a_clean_worktree_then_the_branch() {
    let ctx = repo_with_branch("wt-branch");
    let path = ctx.add_linked_worktree("wt", "wt-branch");

    let result = ctx.delete_branch_removing("wt-branch", &removal("wt", &path, false));

    assert_eq!(result.map(drop), Ok(()));
    ctx.assert_branch_not_exists("wt-branch");
    assert_eq!(worktree_names(&ctx), Vec::<String>::new());
    assert!(!path.exists());
}

#[test]
fn offers_to_remove_a_clean_worktree() {
    let ctx = repo_with_branch("wt-branch");
    let path = ctx.add_linked_worktree("wt", "wt-branch");

    let hold = ctx.branch_hold("wt-branch").unwrap();

    assert_eq!(
        hold,
        BranchHold::Offer {
            name: "wt".into(),
            path: path.display().to_string(),
        }
    );
}

#[test]
fn reports_an_unheld_branch() {
    let ctx = repo_with_branch("lonely");

    assert_eq!(ctx.branch_hold("lonely").unwrap(), BranchHold::NotHeld);
}

fn admin_dir(ctx: &TestContext, name: &str) -> std::path::PathBuf {
    ctx.repo().commondir().join("worktrees").join(name)
}

/// Every path under the worktree and its admin entry, with each file's bytes.
fn snapshot(ctx: &TestContext, path: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    fn walk(dir: &std::path::Path, out: &mut Vec<(std::path::PathBuf, Vec<u8>)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            out.push((dir.to_path_buf(), b"<unreadable>".to_vec()));
            return;
        };
        for entry in entries.flatten() {
            let entry_path = entry.path();
            if entry_path.is_dir() {
                out.push((entry_path.clone(), Vec::new()));
                walk(&entry_path, out);
            } else {
                let bytes = std::fs::read(&entry_path).unwrap_or_else(|_| b"<unreadable>".to_vec());
                out.push((entry_path, bytes));
            }
        }
    }

    let mut out = Vec::new();
    walk(path, &mut out);
    walk(&admin_dir(ctx, "wt"), &mut out);
    out.sort();
    out
}

fn set_admin_head(ctx: &TestContext, name: &str, branch: &str) {
    std::fs::write(
        admin_dir(ctx, name).join("HEAD"),
        format!("ref: refs/heads/{branch}\n"),
    )
    .unwrap();
}

fn assert_refused_and_unchanged(ctx: &TestContext, path: &std::path::Path, expected: BranchHold) {
    let before = snapshot(ctx, path);

    let hold = ctx.branch_hold("wt-branch").unwrap();
    let plain = ctx.delete_branch("wt-branch");
    let removing = ctx.delete_branch_removing("wt-branch", &removal("wt", path, true));

    assert_eq!(hold, expected);
    assert_eq!(plain.unwrap_err().code, Code::WorktreeChanged);
    assert_eq!(removing.unwrap_err().code, Code::WorktreeRefused);
    ctx.assert_branch_exists("wt-branch");
    assert_eq!(snapshot(ctx, path), before);
}

fn git_in(dir: &std::path::Path, args: &[&str]) -> std::process::Output {
    std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_SEQUENCE_EDITOR", "sed -i.bak s/^pick/edit/")
        .env("GIT_EDITOR", "true")
        .env("LC_ALL", "C")
        .output()
        .unwrap()
}

/// Commit two edits of README.md in the worktree at `path`, then run
/// `git rebase <args>` there, which must stop: at an `edit` step, or on a conflict.
fn stop_mid_rebase(path: &std::path::Path, args: &[&str]) {
    for content in ["first edit", "second edit"] {
        std::fs::write(path.join("README.md"), content).unwrap();
        let committed = git_in(path, &["commit", "-qam", content]);
        assert!(committed.status.success(), "{committed:?}");
    }

    git_in(path, &[&["rebase"], args].concat());
    let status = git_in(path, &["status"]).stdout;

    assert!(
        String::from_utf8_lossy(&status).contains("rebase in progress"),
        "the rebase did not stop"
    );
}

/// The worktree path `git branch -D` names when it refuses to delete `branch`.
fn path_git_names(ctx: &TestContext, branch: &str) -> String {
    let output = git_in(ctx.repo_path(), &["branch", "-D", branch]);
    let stderr = String::from_utf8(output.stderr).unwrap();

    assert!(!output.status.success(), "git deleted {branch}");
    stderr
        .split("used by worktree at '")
        .nth(1)
        .and_then(|rest| rest.split('\'').next())
        .unwrap_or_else(|| panic!("git refused otherwise: {stderr}"))
        .to_owned()
}

#[test]
fn does_not_take_a_branch_whose_name_is_not_utf8_for_its_lossy_spelling() {
    let ctx = repo_with_branch("wt-branch");
    let path = ctx.add_linked_worktree("wt", "wt-branch");
    std::fs::write(
        admin_dir(&ctx, "wt").join("HEAD"),
        b"ref: refs/heads/caf\xE9\n",
    )
    .unwrap();
    ctx.create_branch("caf\u{FFFD}", None).unwrap();
    ctx.checkout_branch("main").unwrap();

    let hold = ctx.branch_hold("caf\u{FFFD}").unwrap();

    assert_eq!(hold, BranchHold::NotHeld);
    assert!(path.join("README.md").exists());
}

#[test]
fn leaves_nothing_at_the_path_when_the_recorded_path_is_a_symlink_to_it() {
    let ctx = repo_with_branch("wt-branch");
    let path = ctx.add_linked_worktree("wt", "wt-branch");
    let alias = ctx.worktrees_dir().join("alias");
    std::os::unix::fs::symlink(&path, &alias).unwrap();
    std::fs::write(
        admin_dir(&ctx, "wt").join("gitdir"),
        format!("{}\n", alias.join(".git").display()),
    )
    .unwrap();

    let result = ctx.delete_branch_removing("wt-branch", &removal("wt", &path, false));

    assert_eq!(result.map(drop), Ok(()));
    ctx.assert_branch_not_exists("wt-branch");
    assert!(!path.exists());
}

#[test]
fn removes_nothing_when_another_worktree_took_the_branch_after_the_offer() {
    let ctx = repo_with_branch("wt-branch");
    let path = ctx.add_linked_worktree("wt", "wt-branch");
    let offered = removal("wt", &path, false);
    set_admin_head(&ctx, "wt", "main");
    ctx.add_linked_worktree("wt2", "wt-branch");

    let result = ctx.delete_branch_removing("wt-branch", &offered);

    assert_eq!(result.unwrap_err().code, Code::WorktreeChanged);
    assert_eq!(worktree_names(&ctx), ["wt", "wt2"]);
    assert!(path.join("README.md").exists());
}

#[test]
fn removes_nothing_when_the_branch_is_already_gone() {
    let ctx = repo_with_branch("wt-branch");
    let path = ctx.add_linked_worktree("wt", "wt-branch");
    ctx.repo()
        .find_reference("refs/heads/wt-branch")
        .unwrap()
        .delete()
        .unwrap();

    let result = ctx.delete_branch_removing("wt-branch", &removal("wt", &path, true));

    assert_eq!(result.unwrap_err().code, Code::GitNotFound);
    assert_eq!(worktree_names(&ctx), ["wt"]);
}

#[test]
fn says_the_worktree_went_when_the_branch_will_not_delete() {
    let ctx = repo_with_branch("wt-branch");
    let path = ctx.add_linked_worktree("wt", "wt-branch");
    std::fs::write(ctx.repo().path().join("refs/heads/wt-branch.lock"), "").unwrap();

    let error = ctx
        .delete_branch_removing("wt-branch", &removal("wt", &path, false))
        .unwrap_err();

    assert_eq!(error.code, Code::BranchNotDeleted);
    assert!(!path.exists());
    ctx.assert_branch_exists("wt-branch");
}

#[test]
fn deletes_nothing_unasked_when_a_worktree_took_the_branch_after_the_question() {
    let ctx = repo_with_branch("wt-branch");
    ctx.create_branch("other", None).unwrap();
    ctx.checkout_branch("main").unwrap();
    let path = ctx.add_linked_worktree("wt", "wt-branch");
    let other = ctx.add_linked_worktree("wt2", "other");
    std::fs::copy(other.join(".git"), path.join(".git")).unwrap();

    let result = ctx.delete_branch("wt-branch");

    assert_eq!(result.unwrap_err().code, Code::WorktreeChanged);
    ctx.assert_branch_exists("wt-branch");
}

mod deletes_nothing_when_it_cannot_tell_what_a_worktree_uses {
    use super::*;

    #[track_caller]
    fn assert_kept_while_unreadable(ctx: &TestContext, file: &str) {
        let file = admin_dir(ctx, "wt").join(file);
        let unreadable = HeldMode::new(&file, 0o000, 0o644);

        let hold = ctx.branch_hold("wt-branch");
        let deleted = ctx.delete_branch("wt-branch");
        drop(unreadable);

        assert_eq!(hold.unwrap_err().code, Code::IoError);
        assert_eq!(deleted.unwrap_err().code, Code::IoError);
        ctx.assert_branch_exists("wt-branch");
    }

    #[test]
    fn because_its_head_will_not_read() {
        let ctx = repo_with_branch("wt-branch");
        ctx.add_linked_worktree("wt", "wt-branch");

        assert_kept_while_unreadable(&ctx, "HEAD");
    }

    #[test]
    fn because_the_record_of_its_folder_will_not_read() {
        let ctx = repo_with_branch("wt-branch");
        ctx.add_linked_worktree("wt", "wt-branch");

        assert_kept_while_unreadable(&ctx, "gitdir");
    }
}
