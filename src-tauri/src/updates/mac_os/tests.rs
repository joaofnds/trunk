mod refusals;

use super::*;
use refusals::refusal;

#[test]
fn an_update_runs_on_the_macos_it_names() {
    assert_eq!(refusal("13.3.1", [13, 3, 1]), None);
}

#[test]
fn an_update_runs_on_a_newer_macos() {
    assert_eq!(refusal("13.3", [26, 0, 1]), None);
}

#[test]
fn an_update_that_needs_a_newer_release_of_the_same_macos_is_refused() {
    assert_eq!(refusal("13.3", [13, 2, 1]), Some(Code::UpdateUnsupported));
}

#[test]
fn an_update_that_needs_a_newer_macos_is_refused() {
    assert_eq!(refusal("14", [13, 7, 0]), Some(Code::UpdateUnsupported));
}

#[test]
fn an_update_that_names_no_readable_macos_is_refused() {
    assert_eq!(refusal("Sonoma", [26, 0, 0]), Some(Code::UpdateUntrusted));
}
