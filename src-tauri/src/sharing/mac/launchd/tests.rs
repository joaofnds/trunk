use super::*;

/// What launchd prints of the jobs turned off, with the listener's label as `listed`.
fn printed_with(listed: &str) -> String {
    format!("disabled services = {{\n\t{listed}\n}}\n")
}

#[test]
fn a_label_print_disabled_lists_as_disabled_is_turned_off() {
    assert!(is_disabled(&printed_with(
        "\"com.joaofnds.trunk.serve\" => disabled"
    )));
}

#[test]
fn a_label_print_disabled_lists_as_true_is_turned_off() {
    assert!(is_disabled(&printed_with(
        "\"com.joaofnds.trunk.serve\" => true"
    )));
}

#[test]
fn a_label_print_disabled_lists_as_enabled_is_not_turned_off() {
    assert!(!is_disabled(&printed_with(
        "\"com.joaofnds.trunk.serve\" => enabled"
    )));
}

#[test]
fn a_label_that_only_starts_with_the_listeners_is_not_the_listeners() {
    assert!(!is_disabled(&printed_with(
        "\"com.joaofnds.trunk.serve.other\" => disabled"
    )));
}

#[test]
fn a_label_print_disabled_does_not_list_is_not_turned_off() {
    assert!(!is_disabled("disabled services = {\n}\n"));
}

#[test]
fn a_job_print_finds_is_loaded_and_one_it_cannot_find_is_not() {
    assert_eq!(loaded_from(Some(0), String::new), Ok(true));
    assert_eq!(loaded_from(Some(NOT_LOADED), String::new), Ok(false));
}

#[test]
fn a_job_print_fails_on_otherwise_is_not_read_as_unloaded() {
    let failed = loaded_from(Some(5), || "Input/output error".to_owned());

    assert_eq!(
        failed,
        Err(
            "launchd could not say whether the listener's job is loaded: Input/output error"
                .to_owned()
        )
    );
}
