use std::os::unix::fs::symlink;

use tempfile::TempDir;

use super::*;

const MOUNT: &str = "/tmp/.mount_TrunkXYZ";
const RUNNING: &str = "/tmp/.mount_TrunkXYZ/usr/bin/trunk";

fn image_file(dir: &TempDir) -> PathBuf {
    let file = dir.path().join("Trunk.AppImage");
    std::fs::write(&file, b"").unwrap();
    file
}

fn started_by(file: impl AsRef<Path>, mount: impl AsRef<Path>) -> Environment {
    Environment::from_iter([
        ("APPIMAGE", file.as_ref().as_os_str()),
        ("APPDIR", mount.as_ref().as_os_str()),
    ])
}

#[test]
fn names_the_appimage_file_over_its_running_mount() {
    let dir = TempDir::new().unwrap();
    let file = image_file(&dir);

    let named = file_of(Path::new(RUNNING), &started_by(&file, MOUNT));

    assert_eq!(named, Some(file));
}

#[test]
fn names_the_file_of_a_mount_reached_through_a_link() {
    let dir = TempDir::new().unwrap();
    let real = dir.path().canonicalize().unwrap().join("real");
    std::fs::create_dir_all(real.join("mount")).unwrap();
    symlink(&real, dir.path().join("linked")).unwrap();
    let file = image_file(&dir);

    let named = file_of(
        &real.join("mount/usr/bin/trunk"),
        &started_by(&file, dir.path().join("linked/mount")),
    );

    assert_eq!(named, Some(file));
}

#[test]
fn ignores_an_appimage_inherited_from_another_app() {
    let dir = TempDir::new().unwrap();
    let inherited = started_by(image_file(&dir), "/tmp/.mount_EditorABC");

    assert_eq!(file_of(Path::new("/usr/bin/trunk"), &inherited), None);
}

#[test]
fn ignores_an_appimage_that_names_no_file() {
    let dir = TempDir::new().unwrap();
    let gone = started_by(dir.path().join("gone.AppImage"), MOUNT);

    assert_eq!(file_of(Path::new(RUNNING), &gone), None);
}

#[test]
fn ignores_an_appimage_that_names_a_directory() {
    let dir = TempDir::new().unwrap();

    assert_eq!(
        file_of(Path::new(RUNNING), &started_by(dir.path(), MOUNT)),
        None
    );
}

#[test]
fn ignores_an_appimage_with_an_empty_mount() {
    let dir = TempDir::new().unwrap();
    let unmounted = started_by(image_file(&dir), "");

    assert_eq!(file_of(Path::new("/usr/bin/trunk"), &unmounted), None);
}

#[test]
fn ignores_a_relative_appimage() {
    assert!(
        Path::new("Cargo.toml").is_file(),
        "the relative name must exist, or the file check refuses it first"
    );

    assert_eq!(
        file_of(Path::new(RUNNING), &started_by("Cargo.toml", MOUNT)),
        None
    );
}

#[test]
fn names_nothing_outside_an_appimage() {
    let running = Path::new("/usr/bin/trunk");

    assert_eq!(file_of(running, &Environment::default()), None);
}
