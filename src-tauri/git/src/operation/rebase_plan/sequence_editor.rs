use std::path::Path;

use super::write_script;
use crate::error::TrunkError;
use crate::shell_word::shell_word;

/// Puts the plan beside it where git expects the todo, and the plan's messages in the folder
/// git has just made for the rebase.
///
/// Where the user set `rebase.updateRefs`, git's own todo holds a line after each commit a
/// branch is on, which moves that branch along. Each goes after the same commit in the plan.
const SCRIPT: &str = r#"#!/bin/sh
set -e
PLAN=${0%[/\\]*}
cp -R "$PLAN/@PLANNED_MESSAGES@" "$(dirname "$1")"
awk '
  NR == FNR {
    if ($1 == "update-ref" || $1 == "u") branches[commit] = branches[commit] $0 "\n"
    else if (NF) commit = $2
    next
  }
  {
    print
    for (commit in branches) if (index($2, commit) == 1) printf "%s", branches[commit]
  }
' "$1" "$PLAN/todo" > "$PLAN/todo-with-branches"
cp "$PLAN/todo-with-branches" "$1"
"#;

pub(super) fn write(folder: &Path) -> Result<String, TrunkError> {
    let script = folder.join("editor.sh");
    write_script(&script, SCRIPT)?;

    Ok(shell_word(&script))
}
