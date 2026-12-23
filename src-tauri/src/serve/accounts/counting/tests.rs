use super::*;
use crate::serve::accounts::printed_records::{
    SHADOW_HASH, named, printed_records, record, this_macs,
};

#[test]
fn only_the_account_a_person_signs_in_to_counts() {
    let counted = counted(&printed_records(&this_macs())).unwrap();

    assert_eq!(
        counted,
        [Account {
            name: "joaofnds".into(),
            uid: Some(501)
        }]
    );
}

#[test]
fn an_account_with_a_password_counts_though_it_is_hidden_below_500() {
    let mut records = this_macs();
    records.push(record("hidden", "499", SHADOW_HASH));

    let counted = counted(&printed_records(&records)).unwrap();

    assert_eq!(named(&counted), ["joaofnds", "hidden"]);
}

#[test]
fn an_account_at_500_or_above_counts_with_no_password() {
    let mut records = this_macs();
    records.push(record("ada", "502", None));

    assert_eq!(
        named(&counted(&printed_records(&records)).unwrap()),
        ["joaofnds", "ada"]
    );
}

#[test]
fn the_guest_account_counts_when_the_login_window_offers_it() {
    let counted = counted(&printed_records(&this_macs())).unwrap();

    assert_eq!(named(&with_the_guest(counted)), ["joaofnds", GUEST]);
}

#[test]
fn a_guest_account_macos_already_lists_counts_once() {
    let mut records = this_macs();
    records.push(record(GUEST, "501502", None));

    let counted = counted(&printed_records(&records)).unwrap();

    assert_eq!(named(&with_the_guest(counted)), ["joaofnds", GUEST]);
}

#[test]
fn an_account_two_records_name_counts_once() {
    let mut records = this_macs();
    records.push(record("joao", "501", SHADOW_HASH));

    assert_eq!(
        named(&counted(&printed_records(&records)).unwrap()),
        ["joaofnds"]
    );
}

#[test]
fn records_dscl_did_not_print_are_refused() {
    assert!(counted(b"not a plist").is_err());
}
