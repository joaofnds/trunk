use tempfile::TempPath;

use super::write_script;
use crate::error::TrunkError;
use crate::shell_word::shell_word;

/// The editor `git rebase -i` runs for every reword and every run of squashes.
///
/// The last line of `rebase-merge/done` is the todo item git invoked it for, echoed
/// from the todo we wrote, and it applies the message planned for that commit, if
/// there is one. Nothing here counts invocations or assumes an order, because git
/// guarantees neither: a run of squashes opens the editor once, at its last item, and
/// a skipped item opens it not at all.
///
/// The only value substituted in is the name of the folder of planned messages, a
/// constant. No path and nothing a user typed reaches the script, so there is no
/// shell-quoting hazard here. A commit with no planned message keeps the one git prepared, without the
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
pub(crate) const KEYED_REBASE_SETTINGS: [&str; 6] = [
    "-c",
    "commit.cleanup=verbatim",
    "-c",
    "commit.status=false",
    "-c",
    "commit.verbose=false",
];

/// The keyed editor's script, deleted when this drops. The messages it reads stay with the
/// rebase, because a conflicted one outlives the call that started it.
pub(crate) struct KeyedRebaseEditor {
    script: TempPath,
}

impl KeyedRebaseEditor {
    /// # Errors
    ///
    /// Returns `io_error` when the script will not write.
    pub(crate) fn write() -> Result<Self, TrunkError> {
        // Closed here, because the system refuses to run a file still open for writing.
        let script = tempfile::Builder::new()
            .prefix("trunk-rebase-editor-")
            .suffix(".sh")
            .tempfile()?
            .into_temp_path();
        write_script(&script, KEYED_REBASE_EDITOR)?;

        Ok(Self { script })
    }

    #[must_use]
    pub(crate) fn command(&self) -> String {
        shell_word(&self.script)
    }
}

#[cfg(test)]
mod tests;
