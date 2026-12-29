use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::environment::Environment;

pub(super) fn image_file(dir: &TempDir) -> PathBuf {
    let file = dir.path().join("Trunk.AppImage");
    std::fs::write(&file, b"").unwrap();

    file
}

pub(super) fn started_by(file: impl AsRef<Path>, mount: impl AsRef<Path>) -> Environment {
    Environment::from_iter([
        ("APPIMAGE", file.as_ref().as_os_str()),
        ("APPDIR", mount.as_ref().as_os_str()),
    ])
}
