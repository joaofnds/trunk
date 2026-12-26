use std::path::PathBuf;

use tauri::Manager;
use trunk_git::environment::Environment;
use trunk_git::error::Code;

use super::{of, of_identifier, of_released};
use crate::app_identity::RELEASED;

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

mod for_a_debug_build_under_the_released_identifier {
    use super::*;

    #[test]
    fn the_users_own_folder_is_refused_with_what_to_set() {
        let environment = Environment::from_iter([("HOME", "/Users/ada")]);

        let refused = of_identifier(RELEASED, &environment).unwrap_err();

        assert_eq!(refused.code, Code::NoDataDir);
        assert!(
            refused.message.contains("Set TRUNK_DATA_DIR"),
            "{}",
            refused.message
        );
    }

    #[test]
    fn the_folder_the_environment_names_holds_its_reviews() {
        let environment = Environment::from_iter([("TRUNK_DATA_DIR", "/store")]);

        assert_eq!(
            of_identifier(RELEASED, &environment),
            Ok(PathBuf::from("/store"))
        );
    }

    fn settings_folder_under(environment: Environment) -> Result<PathBuf, Code> {
        let mut context = tauri::test::mock_context(tauri::test::noop_assets());
        context.config_mut().identifier = RELEASED.to_owned();
        let app = tauri::test::mock_builder()
            .manage(environment)
            .build(context)
            .unwrap();

        of(app.handle()).map_err(|refused| refused.code)
    }

    #[test]
    fn the_folder_the_environment_names_holds_its_settings_too() {
        let environment = Environment::from_iter([("TRUNK_DATA_DIR", "/store")]);

        assert_eq!(
            settings_folder_under(environment),
            Ok(PathBuf::from("/store"))
        );
    }

    #[test]
    fn its_settings_never_go_to_the_users_own_folder() {
        assert_eq!(
            settings_folder_under(Environment::default()),
            Err(Code::NoDataDir)
        );
    }
}

#[test]
fn a_build_that_looks_for_the_users_trunk_finds_its_folder() {
    let environment = Environment::from_iter([
        ("HOME", "/Users/ada"),
        ("APPDATA", "/Users/ada"),
        ("XDG_DATA_HOME", "/Users/ada"),
    ]);

    assert!(of_released(&environment).unwrap().ends_with(RELEASED));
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
