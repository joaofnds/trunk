use std::fs;
use std::path::Path;

use super::{git, git_that_stops};

/// Commits two edits on the branch checked out at `worktree`, then rebases it with
/// `arguments`, stopped to edit the first commit it takes.
pub(crate) fn stop_rebasing_to_edit(worktree: &Path, arguments: &[&str]) {
    commit_two_edits(worktree);

    let mark_every_commit = "sequence.editor=sed -i.bak s/^pick/edit/";
    let rebase = ["-c", mark_every_commit, "rebase", "--interactive"];
    git(worktree, &[&rebase, arguments].concat());
}

/// Commits two edits on the branch checked out at `worktree`, then rebases the second
/// without the first through patches, stopped on the conflict that makes.
pub(crate) fn stop_applying_on_a_conflict(worktree: &Path) {
    commit_two_edits(worktree);

    git_that_stops(
        worktree,
        &["rebase", "--apply", "--onto", "HEAD~2", "HEAD~1"],
    );
}

pub(crate) fn continue_the_rebase(worktree: &Path) {
    git(
        worktree,
        &["-c", "core.editor=true", "rebase", "--continue"],
    );
}

pub(crate) fn start_a_bisect(worktree: &Path) {
    commit_an_edit(worktree, "bisected");

    git(worktree, &["bisect", "start", "HEAD", "HEAD~1"]);
    git(worktree, &["switch", "--detach"]);
}

pub(crate) fn commit_an_edit(worktree: &Path, contents: &str) {
    fs::write(worktree.join("file.txt"), contents).unwrap();

    git(worktree, &["commit", "--all", "--message", contents]);
}

fn commit_two_edits(worktree: &Path) {
    commit_an_edit(worktree, "first edit");
    commit_an_edit(worktree, "second edit");
}
