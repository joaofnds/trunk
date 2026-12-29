use std::path::{Path, PathBuf};

pub(super) fn appimage(dir: &Path) -> (PathBuf, PathBuf) {
    let image = dir.join("Trunk.AppImage");
    std::fs::write(&image, b"").unwrap();
    let mount = Path::new(env!("CARGO_BIN_EXE_trunk"))
        .parent()
        .unwrap()
        .to_path_buf();

    (image, mount)
}
