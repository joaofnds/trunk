use std::path::PathBuf;

use trunk_git::app_image;
use trunk_git::environment::Environment;

/// At a path that outlives this process, since an agent runs the review verbs through it
/// later.
///
/// # Errors
///
/// When the running binary's own path cannot be read.
pub fn answering_binary(environment: &Environment) -> std::io::Result<PathBuf> {
    let running = std::env::current_exe()?;

    Ok(app_image::file_of(&running, environment).unwrap_or(running))
}
