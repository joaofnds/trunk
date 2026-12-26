use std::path::{Path, PathBuf};

use crate::program;

/// Homebrew's `trunk` command is a link to the program inside the app, and Tauri neither
/// updates nor restarts an app started through one.
pub(super) fn from_inside_the_app() {
    let Some(program) = std::env::current_exe()
        .ok()
        .and_then(|started| behind_a_link(&started))
    else {
        return;
    };

    let error = program::replace_this_process(&program);
    eprintln!("Trunk could not start from {}: {error}", program.display());
}

fn behind_a_link(started: &Path) -> Option<PathBuf> {
    let program = started.canonicalize().ok()?;

    (program != started).then_some(program)
}

#[cfg(test)]
mod tests;
