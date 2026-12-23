use super::guest_enabled;

fn preferences(guest: &str) -> Vec<u8> {
    format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>lastUserName</key><string>joaofnds</string>{guest}</dict></plist>"
        )
        .into_bytes()
}

macro_rules! guest_account {
        ($($name:ident: $preferences:expr => $offered:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    assert_eq!(guest_enabled($preferences).unwrap(), $offered);
                }
            )*
        };
    }

guest_account! {
    offers_the_guest_account_when_its_preferences_say_true:
        Some(&preferences("<key>GuestEnabled</key><true/>")) => true;
    offers_the_guest_account_when_its_preferences_say_one:
        Some(&preferences("<key>GuestEnabled</key><integer>1</integer>")) => true;
    offers_no_guest_account_when_its_preferences_say_false:
        Some(&preferences("<key>GuestEnabled</key><false/>")) => false;
    offers_no_guest_account_when_its_preferences_say_zero:
        Some(&preferences("<key>GuestEnabled</key><integer>0</integer>")) => false;
    offers_no_guest_account_when_its_preferences_do_not_say:
        Some(&preferences("")) => false;
    offers_no_guest_account_on_a_mac_with_no_preferences: None => false;
}

#[test]
fn login_window_preferences_that_are_no_property_list_are_refused() {
    assert!(guest_enabled(Some(b"not a plist")).is_err());
}
