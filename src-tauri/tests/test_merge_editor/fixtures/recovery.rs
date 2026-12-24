use std::path::{Path, PathBuf};

/// Where a save keeps what a merged file held before it, inside `git_dir`.
pub(crate) fn recovery_folder(git_dir: &Path) -> PathBuf {
    // SAFETY: geteuid takes no arguments and cannot fail.
    let user = unsafe { libc::geteuid() };
    git_dir.join(format!("trunk-merge-recovery-{user}"))
}

pub(crate) fn saved_entries(git_dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(recovery_folder(git_dir))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}
