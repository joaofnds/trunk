use std::path::Path;

use crate::cli::fixtures::binary::{trunk, trunk_with_env};
use crate::cli::fixtures::reviewed::Reviewed;

fn appimage(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let image = dir.join("Trunk.AppImage");
    std::fs::write(&image, b"").unwrap();
    let mount = Path::new(env!("CARGO_BIN_EXE_trunk"))
        .parent()
        .unwrap()
        .to_path_buf();
    (image, mount)
}

#[test]
fn guide_names_the_appimage_file_the_binary_runs_from() {
    let outside = tempfile::TempDir::new().unwrap();
    let (image, mount) = appimage(outside.path());

    let out = trunk_with_env(
        outside.path(),
        &["review", "guide"],
        &outside.path().join("store"),
        &[("APPIMAGE", &image), ("APPDIR", &mount)],
    );

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(&format!("{} review watch --json", image.display())),
        "the mount the binary runs from vanishes when it exits; got {stdout:?}",
    );
}

#[test]
fn show_names_the_appimage_file_the_binary_runs_from() {
    let repo = Reviewed::new();
    let (image, mount) = appimage(repo.ctx.data_dir());

    let out = trunk_with_env(
        repo.ctx.repo_path(),
        &["review", "show", repo.sent.as_str()],
        repo.ctx.data_dir(),
        &[("APPIMAGE", &image), ("APPDIR", &mount)],
    );

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(&format!("{} review list", image.display())),
        "the review doc's verbs must outlive the mount too; got {stdout:?}",
    );
}

#[test]
fn guide_prints_the_procedure_outside_a_repository_and_opens_no_store() {
    let outside = tempfile::TempDir::new().unwrap();
    let data_dir = outside.path().join("store");

    let out = trunk(outside.path(), &["review", "guide"], &data_dir);

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains(&format!(
            "{} review watch --json",
            env!("CARGO_BIN_EXE_trunk")
        )),
        "the guide must name the binary that printed it; got {stdout:?}",
    );
    assert!(
        !data_dir.exists(),
        "printing text must never create or migrate a store",
    );
}
