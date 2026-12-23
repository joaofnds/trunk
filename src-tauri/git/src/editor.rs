//! The editor an interactive rebase runs. Git decides how many times it opens and for
//! which commit, so no single message can be handed to it up front.

use std::io::Write;

use tempfile::TempPath;

use crate::error::TrunkError;

/// Directory of pre-edited interactive-rebase messages, one file per commit,
/// named by full OID, resolved against the repository's git dir.
///
/// The keyed editor script below finds it with `git rev-parse --git-path`, so
/// this constant is the only place the name is written.
pub const MESSAGE_DIR: &str = "trunk-rebase-msgs";

/// The editor `git rebase -i` runs for every reword and every run of squashes.
///
/// It asks git which todo item it was invoked for — the last line of
/// `rebase-merge/done` is that item, echoed from the todo we wrote — and applies
/// the message filed under that commit, if there is one. Nothing here counts
/// invocations or assumes an order, because git guarantees neither: a run of
/// squashes opens the editor once, at its last item, and a skipped item opens it
/// not at all.
///
/// The only value substituted in is [`MESSAGE_DIR`], a constant — no path and
/// nothing a user typed reaches the script, so there is no shell-quoting hazard
/// here. Every path exits 0: a commit with no filed message keeps whatever
/// default git prepared.
const KEYED_REBASE_EDITOR: &str = r#"#!/bin/sh
DIR=$(git rev-parse --git-path @MESSAGE_DIR@)
DONE=$(git rev-parse --git-path rebase-merge/done)
OID=$(tail -n 1 "$DONE" 2>/dev/null | awk '{print $2}')
if [ -n "$OID" ] && [ -f "$DIR/$OID" ]; then
  cat "$DIR/$OID" > "$1"
fi
exit 0
"#;

/// Write the script to run as `GIT_EDITOR`. Dropping the path deletes the script, while the
/// messages it reads stay in the git dir, because a conflicted rebase outlives the call
/// that started it.
///
/// # Errors
///
/// Returns `io_error` when the script will not write.
pub fn keyed_rebase_editor() -> Result<TempPath, TrunkError> {
    let mut script = tempfile::Builder::new()
        .prefix("trunk-rebase-editor-")
        .suffix(".sh")
        .tempfile()?;
    let body = KEYED_REBASE_EDITOR.replace("@MESSAGE_DIR@", MESSAGE_DIR);
    script.write_all(body.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let runnable = std::fs::Permissions::from_mode(0o755);
        script.as_file().set_permissions(runnable)?;
    }

    // Closed here, because the system refuses to run a file still open for writing.
    Ok(script.into_temp_path())
}

/// POSIX-safe single-quoting: wrap in `'…'` and replace embedded `'` with `'\''`.
///
/// A path under `$TMPDIR` can hold any character a user's own configuration puts there.
#[must_use]
pub fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests;
