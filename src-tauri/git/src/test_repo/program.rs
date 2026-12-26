use std::fs;
use std::path::Path;

use super::make_executable;

/// # Panics
///
/// When the file cannot be written.
pub fn write_program(path: &Path, script: &str) {
    fs::write(path, script).unwrap();
    make_executable(path);
}
