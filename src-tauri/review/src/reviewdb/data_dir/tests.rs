use std::path::PathBuf;
use trunk_git::error::Code;

use trunk_git::environment::Environment;

use super::data_dir_for;

#[test]
fn the_folder_the_environment_names_is_the_whole_answer() {
    let environment =
        Environment::from_iter([("TRUNK_DATA_DIR", "/store"), ("HOME", "/Users/ada")]);

    assert_eq!(
        data_dir_for("com.example.trunk", &environment),
        Ok(PathBuf::from("/store"))
    );
}

#[cfg(target_os = "macos")]
#[test]
fn it_is_under_the_home_the_environment_names() {
    let environment = Environment::from_iter([("HOME", "/Users/ada")]);

    assert_eq!(
        data_dir_for("com.example.trunk", &environment),
        Ok(PathBuf::from(
            "/Users/ada/Library/Application Support/com.example.trunk"
        ))
    );
}

#[test]
fn an_environment_that_names_no_home_is_refused() {
    let refused = data_dir_for("com.example.trunk", &Environment::default()).unwrap_err();

    assert_eq!(refused.code, Code::NoDataDir);
}
