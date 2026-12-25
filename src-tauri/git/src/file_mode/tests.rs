use git2::Config;

use super::disk_keeps_executable_bits;

#[test]
fn a_disk_keeps_executable_bits_where_the_setting_is_missing() {
    let config = Config::new().unwrap();

    assert!(disk_keeps_executable_bits(&config).unwrap());
}

#[test]
fn a_setting_that_is_no_boolean_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("config");
    std::fs::write(&file, "[core]\n\tfilemode = sometimes\n").unwrap();
    let config = Config::open(&file).unwrap();

    assert!(disk_keeps_executable_bits(&config).is_err());
}
