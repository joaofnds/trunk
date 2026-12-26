use std::path::PathBuf;

use tauri::Manager;
use trunk_git::environment::Environment;
use trunk_git::error::Code;

use super::of_identifier;

#[test]
fn the_folder_the_environment_names_is_the_whole_answer() {
    let environment =
        Environment::from_iter([("TRUNK_DATA_DIR", "/store"), ("HOME", "/Users/ada")]);

    assert_eq!(
        of_identifier("com.example.trunk", &environment),
        Ok(PathBuf::from("/store"))
    );
}

#[cfg(target_os = "macos")]
#[test]
fn it_is_under_the_home_the_environment_names() {
    let environment = Environment::from_iter([("HOME", "/Users/ada")]);

    assert_eq!(
        of_identifier("com.example.trunk", &environment),
        Ok(PathBuf::from(
            "/Users/ada/Library/Application Support/com.example.trunk"
        ))
    );
}

#[test]
fn an_environment_that_names_no_home_is_refused() {
    let refused = of_identifier("com.example.trunk", &Environment::default()).unwrap_err();

    assert_eq!(refused.code, Code::NoDataDir);
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Tauri resolves its folder from the process, so the derivation has to read the same"
)]
fn data_dir_matches_the_app_handles() {
    let app = tauri::test::mock_builder()
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let identifier = app.config().identifier.clone();

    let derived = of_identifier(&identifier, &Environment::of_this_process());

    assert_eq!(
        derived.unwrap(),
        app.path().app_data_dir().unwrap(),
        "the CLI's derivation must name the exact dir the app resolves",
    );
}
