use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::AppImage;

const MOUNT: &str = "/tmp/.mount_TrunkXYZ";
const RUNNING: &str = "/tmp/.mount_TrunkXYZ/usr/bin/trunk";

fn image_file(dir: &TempDir) -> PathBuf {
    let file = dir.path().join("Trunk.AppImage");
    std::fs::write(&file, b"").unwrap();
    file
}

#[test]
fn names_the_appimage_file_over_its_running_mount() {
    let dir = TempDir::new().unwrap();
    let file = image_file(&dir);
    let image = AppImage {
        file: Some(file.clone()),
        mount: Some(PathBuf::from(MOUNT)),
    };

    assert_eq!(image.outer_file_of(Path::new(RUNNING)), Some(file));
}

#[test]
fn ignores_an_appimage_inherited_from_another_app() {
    let dir = TempDir::new().unwrap();
    let image = AppImage {
        file: Some(image_file(&dir)),
        mount: Some(PathBuf::from("/tmp/.mount_EditorABC")),
    };

    assert_eq!(image.outer_file_of(Path::new("/usr/bin/trunk")), None);
}

#[test]
fn ignores_an_appimage_that_names_no_file() {
    let dir = TempDir::new().unwrap();
    let image = AppImage {
        file: Some(dir.path().join("gone.AppImage")),
        mount: Some(PathBuf::from(MOUNT)),
    };

    assert_eq!(image.outer_file_of(Path::new(RUNNING)), None);
}

#[test]
fn ignores_an_appimage_that_names_a_directory() {
    let dir = TempDir::new().unwrap();
    let image = AppImage {
        file: Some(dir.path().to_path_buf()),
        mount: Some(PathBuf::from(MOUNT)),
    };

    assert_eq!(image.outer_file_of(Path::new(RUNNING)), None);
}

#[test]
fn ignores_an_appimage_with_an_empty_mount() {
    let dir = TempDir::new().unwrap();
    let image = AppImage {
        file: Some(image_file(&dir)),
        mount: Some(PathBuf::new()),
    };

    assert_eq!(image.outer_file_of(Path::new("/usr/bin/trunk")), None);
}

#[test]
fn ignores_a_relative_appimage() {
    assert!(
        Path::new("Cargo.toml").is_file(),
        "the relative name must exist, or the file check refuses it first"
    );
    let image = AppImage {
        file: Some(PathBuf::from("Cargo.toml")),
        mount: Some(PathBuf::from(MOUNT)),
    };

    assert_eq!(image.outer_file_of(Path::new(RUNNING)), None);
}

#[test]
fn names_nothing_outside_an_appimage() {
    let image = AppImage {
        file: None,
        mount: None,
    };

    assert_eq!(image.outer_file_of(Path::new("/usr/bin/trunk")), None);
}
