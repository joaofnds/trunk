use super::*;

#[test]
fn a_host_name_on_the_local_network_loses_its_domain() {
    assert_eq!(without_local_domain("ada-studio.local"), "ada-studio");
}

#[test]
fn a_host_name_with_no_domain_stays_as_it_is() {
    assert_eq!(without_local_domain("ada-studio"), "ada-studio");
}
