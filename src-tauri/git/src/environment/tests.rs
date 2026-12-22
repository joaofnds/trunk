use std::ffi::OsStr;
use std::path::PathBuf;

use super::Environment;

#[test]
fn a_variable_it_was_given_is_found() {
    let environment = Environment::from_iter([("HOME", "/Users/ada")]);

    assert_eq!(environment.value("HOME"), Some(OsStr::new("/Users/ada")));
    assert_eq!(environment.text("HOME").as_deref(), Some("/Users/ada"));
    assert_eq!(environment.path("HOME"), Some(PathBuf::from("/Users/ada")));
}

#[test]
#[expect(clippy::disallowed_methods, reason = "the process is the contrast")]
fn a_variable_it_was_not_given_is_absent_though_this_process_has_it() {
    assert!(Environment::of_this_process().value("PATH").is_some());

    assert_eq!(Environment::default().value("PATH"), None);
}

#[cfg(unix)]
#[test]
fn a_value_that_is_not_text_is_no_text() {
    use std::os::unix::ffi::OsStrExt;

    let folder = OsStr::from_bytes(b"/caf\xe9");
    let environment = Environment::from_iter([("HOME", folder)]);

    assert_eq!(environment.text("HOME"), None);
    assert_eq!(environment.value("HOME"), Some(folder));
}
