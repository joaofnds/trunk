pub(super) fn preferences(guest: &str) -> Vec<u8> {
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

pub(super) use guest_account;
