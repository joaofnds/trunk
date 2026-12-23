use trunk_git::error::{Code, TrunkError};

use crate::user_git::UserGit;

/// A reset whose reflog entry names the Trunk step that made it, for `trunk_git::undo`.
pub(super) fn run_reflogged_reset(
    dir: &std::path::Path,
    action: &str,
    args: &[&str],
    code: Code,
) -> Result<(), TrunkError> {
    UserGit::in_dir(dir)
        .env("GIT_REFLOG_ACTION", action)
        .arg("reset")
        .args(args)
        .run(code)
}
