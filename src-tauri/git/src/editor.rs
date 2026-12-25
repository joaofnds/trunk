//! The editor an interactive rebase runs. Git decides how many times it opens and for
//! which commit, so no single message can be handed to it up front.

use std::io::Write;

use tempfile::TempPath;

use crate::error::TrunkError;
use crate::rebase_files::PLANNED_MESSAGES;

/// The editor `git rebase -i` runs for every reword and every run of squashes.
///
/// It asks git which todo item it was invoked for — the last line of
/// `rebase-merge/done` is that item, echoed from the todo we wrote — and applies
/// the message planned for that commit, if there is one. Nothing here counts
/// invocations or assumes an order, because git guarantees neither: a run of
/// squashes opens the editor once, at its last item, and a skipped item opens it
/// not at all.
///
/// The only value substituted in is [`PLANNED_MESSAGES`], a constant — no path and
/// nothing a user typed reaches the script, so there is no shell-quoting hazard
/// here. A commit with no planned message keeps the one git prepared, without the
/// comments git put in it.
const KEYED_REBASE_EDITOR: &str = r#"#!/bin/sh
REBASE=$(git rev-parse --git-path rebase-merge)
OID=$(tail -n 1 "$REBASE/done" 2>/dev/null | awk '{print $2}')
PLANNED="$REBASE/@PLANNED_MESSAGES@/$OID"
if [ -n "$OID" ] && [ -f "$PLANNED" ]; then
  git stripspace < "$PLANNED" > "$1"
else
  PREPARED=$(cat "$1")
  printf '%s\n' "$PREPARED" | git stripspace --strip-comments > "$1"
fi
"#;

/// The settings under which git takes a message exactly as the keyed editor leaves it.
///
/// It otherwise drops every line that begins with its comment character once the editor
/// closes, a subject such as `#123 fix the crash` included. It is also told to add neither
/// its help nor a diff, which only git would know to take out again.
pub const KEYED_REBASE_SETTINGS: [&str; 6] = [
    "-c",
    "commit.cleanup=verbatim",
    "-c",
    "commit.status=false",
    "-c",
    "commit.verbose=false",
];

/// Write the script to run as `GIT_EDITOR`. Dropping the path deletes the script, while the
/// messages it reads stay with the rebase, because a conflicted one outlives the call that
/// started it.
///
/// # Errors
///
/// Returns `io_error` when the script will not write.
pub fn keyed_rebase_editor() -> Result<TempPath, TrunkError> {
    let mut script = tempfile::Builder::new()
        .prefix("trunk-rebase-editor-")
        .suffix(".sh")
        .tempfile()?;
    let body = KEYED_REBASE_EDITOR.replace("@PLANNED_MESSAGES@", PLANNED_MESSAGES);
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
