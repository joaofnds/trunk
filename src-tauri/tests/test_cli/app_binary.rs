use std::path::Path;
use trunk_git::environment::Environment;

use crate::common::context::TestContext;
use crate::fixtures::binary::{trunk, trunk_with_env};
use crate::fixtures::store::seed_reviews;

/// An `AppImage` file beside a scratch dir, and the environment its runtime
/// gives a binary running from the mount this test binary's directory stands
/// in for.
fn appimage(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let image = dir.join("Trunk.AppImage");
    std::fs::write(&image, b"").unwrap();
    let mount = Path::new(env!("CARGO_BIN_EXE_trunk"))
        .parent()
        .unwrap()
        .to_path_buf();
    (image, mount)
}

/// One store, two discoverers: the app resolves its data dir through Tauri's
/// path resolver, the CLI derives it from the compiled-in identifier alone.
/// The two must name the same directory or app and CLI silently run two
/// stores. (`TRUNK_DATA_DIR` overrides both sides; the built-binary tests
/// cover that per-process.)
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Tauri resolves its folder from the process, so the derivation has to read the same"
)]
fn data_dir_matches_the_app_handles() {
    use tauri::Manager;
    let app = tauri::test::mock_builder()
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let identifier = app.config().identifier.clone();

    let derived =
        trunk_review::reviewdb::data_dir_for(&identifier, &Environment::of_this_process());

    assert_eq!(
        derived.unwrap(),
        app.path().app_data_dir().unwrap(),
        "the CLI's derivation must name the exact dir the app resolves",
    );
}

#[test]
fn cli_guide_names_the_appimage_file_the_binary_runs_from() {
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
fn cli_show_names_the_appimage_file_the_binary_runs_from() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let (image, mount) = appimage(ctx.data_dir());

    let out = trunk_with_env(
        ctx.repo_path(),
        &["review", "show", &published],
        ctx.data_dir(),
        &[("APPIMAGE", &image), ("APPDIR", &mount)],
    );

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(&format!("{} review list", image.display())),
        "the review doc's verbs must outlive the mount too; got {stdout:?}",
    );
}

#[test]
fn cli_guide_prints_the_procedure_outside_a_repository_and_opens_no_store() {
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
