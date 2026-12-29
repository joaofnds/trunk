mod families;

use families::{found, monospace, proportional};

#[test]
fn lists_the_families_a_mac_comes_with_and_which_are_monospace() {
    assert_eq!(
        found(&["Menlo", "Helvetica", "Courier New"]),
        [
            monospace("Courier New"),
            proportional("Helvetica"),
            monospace("Menlo"),
        ]
    );
}

#[test]
fn takes_a_family_without_letters_for_one_that_is_not_monospace() {
    assert_eq!(found(&["Zapf Dingbats"]), [proportional("Zapf Dingbats")]);
}
