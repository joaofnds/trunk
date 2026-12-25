use std::path::Path;

use trunk_git::editor::{editor_command, write_script};
use trunk_git::error::TrunkError;
use trunk_git::rebase_files::PLANNED_MESSAGES;

use super::action::RebaseTodoAction;
use super::messages;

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

/// Writes the plan into `folder`, and returns the command that has git take it for the todo
/// its user would edit.
pub(super) fn write(folder: &Path, todo_items: &[RebaseTodoAction]) -> Result<String, TrunkError> {
    let todo: String = todo_items.iter().map(RebaseTodoAction::todo_line).collect();
    std::fs::write(folder.join("todo"), todo)?;
    messages::write(&folder.join(PLANNED_MESSAGES), todo_items)?;

    let script = folder.join("editor.sh");
    write_script(&script, SCRIPT)?;

    Ok(editor_command(&script))
}
