mod written_configs;

use git2::Config;

use super::boolean;
use written_configs::written_in;

#[test]
fn a_boolean_nothing_sets_is_unset() {
    let config = Config::new().unwrap();

    assert_eq!(boolean(&config, "core.filemode").unwrap(), None);
}

#[test]
fn a_boolean_with_no_value_is_on() {
    let folder = tempfile::tempdir().unwrap();
    let config = written_in(&folder, "[core]\n\tfilemode\n");

    assert_eq!(boolean(&config, "core.filemode").unwrap(), Some(true));
}

#[test]
fn a_value_that_is_no_boolean_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    let config = written_in(&folder, "[core]\n\tfilemode = sometimes\n");

    assert!(boolean(&config, "core.filemode").is_err());
}
