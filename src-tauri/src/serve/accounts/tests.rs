use super::*;

/// A record as dscl prints it, with `authority` as its one authentication
/// authority, or none.
fn record(name: &str, uid: &str, authority: Option<&str>) -> String {
    let authority = authority.map_or_else(String::new, |authority| {
            format!(
                "<key>dsAttrTypeStandard:AuthenticationAuthority</key><array><string>{authority}</string><string>;SecureToken;</string></array>"
            )
        });
    format!(
        "<dict>{authority}<key>dsAttrTypeStandard:RecordName</key><array><string>{name}</string></array><key>dsAttrTypeStandard:UniqueID</key><array><string>{uid}</string></array></dict>"
    )
}

fn printed_records(records: &[String]) -> Vec<u8> {
    format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><array>{}</array></plist>",
            records.concat()
        )
        .into_bytes()
}

const SHADOW_HASH: Option<&str> =
    Some(";ShadowHash;HASHLIST:&lt;SALTED-SHA512-PBKDF2,SRP-RFC5054-4096-SHA512-PBKDF2&gt;");

fn this_macs() -> Vec<String> {
    vec![
        record("joaofnds", "501", SHADOW_HASH),
        record("_nixbld1", "351", None),
        record("nobody", "-2", None),
        record("root", "0", Some(";DisabledUser;")),
    ]
}

fn named(accounts: &[Account]) -> Vec<&str> {
    accounts
        .iter()
        .map(|account| account.name.as_str())
        .collect()
}

#[test]
fn only_the_account_a_person_signs_in_to_counts() {
    let counted = counted(&printed_records(&this_macs()), false).unwrap();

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

    let counted = counted(&printed_records(&records), false).unwrap();

    assert_eq!(named(&counted), ["joaofnds", "hidden"]);
}

#[test]
fn an_account_at_500_or_above_counts_with_no_password() {
    let mut records = this_macs();
    records.push(record("ada", "502", None));

    assert_eq!(
        named(&counted(&printed_records(&records), false).unwrap()),
        ["joaofnds", "ada"]
    );
}

#[test]
fn the_guest_account_counts_when_the_login_window_offers_it() {
    assert_eq!(
        named(&counted(&printed_records(&this_macs()), true).unwrap()),
        ["joaofnds", GUEST]
    );
}

#[test]
fn an_account_two_records_name_counts_once() {
    let mut records = this_macs();
    records.push(record("joao", "501", SHADOW_HASH));

    assert_eq!(
        named(&counted(&printed_records(&records), false).unwrap()),
        ["joaofnds"]
    );
}

fn preferences(guest: &str) -> Vec<u8> {
    format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>lastUserName</key><string>joaofnds</string>{guest}</dict></plist>"
        )
        .into_bytes()
}

mod the_login_window {
    use super::*;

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
}

#[test]
fn login_window_preferences_that_are_no_property_list_are_refused() {
    assert!(guest_enabled(Some(b"not a plist")).is_err());
}

#[cfg(feature = "test-util")]
#[tokio::test]
async fn a_test_names_the_records_read_in_place_of_dscl() {
    let printed = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(printed.path(), printed_records(&this_macs())).unwrap();
    let directory = Directory::from_environment(|name| {
        (name == "TRUNK_ACCOUNTS").then(|| printed.path().display().to_string())
    });

    let signs_in = directory.signs_in(std::future::pending()).await.unwrap();

    assert_eq!(named(&signs_in.accounts), ["joaofnds"]);
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn the_account_running_this_test_counts_on_this_mac() {
    #[expect(
        clippy::disallowed_methods,
        reason = "the account running this test is the one dscl has to know"
    )]
    let me = std::env::var("USER").unwrap();

    let signs_in = Directory::Dscl
        .signs_in(std::future::pending())
        .await
        .unwrap();

    assert!(
        named(&signs_in.accounts).contains(&me.as_str()),
        "{signs_in:?}"
    );
}

#[tokio::test]
async fn accounts_dscl_has_not_listed_when_the_deadline_passes_are_not_counted() {
    let error = Directory::Dscl
        .signs_in(std::future::ready(()))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "macOS did not list its accounts in time");
}

#[test]
fn records_dscl_did_not_print_are_refused() {
    assert!(counted(b"not a plist", false).is_err());
}

fn owner() -> Account {
    Account {
        name: "ada".into(),
        uid: Some(501),
    }
}

#[test]
fn a_mac_one_account_alone_signs_in_to_has_nobody_else() {
    let signs_in = SignIns {
        accounts: vec![owner()],
        directories: Vec::new(),
    };

    assert_eq!(signs_in.others(), None);
}

#[test]
fn a_mac_more_than_one_account_signs_in_to_names_each() {
    let eve = Account {
        name: "eve".into(),
        uid: Some(502),
    };
    let signs_in = SignIns {
        accounts: vec![owner(), eve],
        directories: Vec::new(),
    };

    assert_eq!(
        signs_in.others(),
        Some(OthersSignIn::Accounts(vec!["ada".into(), "eve".into()]))
    );
}

#[test]
fn a_mac_that_signs_in_accounts_of_a_directory_server_names_it_whatever_its_own_accounts() {
    let signs_in = SignIns {
        accounts: vec![owner()],
        directories: vec!["/LDAPv3/ldap.example.com".into()],
    };

    assert_eq!(
        signs_in.others(),
        Some(OthersSignIn::Directories(vec![
            "/LDAPv3/ldap.example.com".into()
        ]))
    );
}

/// The search paths as `dscl -plist /Search -read / SearchPath CSPSearchPath`
/// prints them.
fn printed_search_paths(search_path: &[&str], custom: &[&str]) -> Vec<u8> {
    let nodes = |nodes: &[&str]| -> String {
        let strings: Vec<String> = nodes
            .iter()
            .map(|node| format!("<string>{node}</string>"))
            .collect();
        strings.concat()
    };
    format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>dsAttrTypeStandard:CSPSearchPath</key><array>{}</array><key>dsAttrTypeStandard:SearchPath</key><array>{}</array></dict></plist>",
            nodes(custom),
            nodes(search_path)
        )
        .into_bytes()
}

#[test]
fn a_mac_that_searches_only_its_own_node_names_no_directory_server() {
    let printed = printed_search_paths(&["/Local/Default"], &["/Local/Default"]);

    assert_eq!(directories(&printed).unwrap(), Vec::<String>::new());
}

#[test]
fn a_mac_bound_to_a_directory_server_names_its_node() {
    let printed = printed_search_paths(
        &["/Local/Default", "/Active Directory/CORP/All Domains"],
        &["/Local/Default"],
    );

    assert_eq!(
        directories(&printed).unwrap(),
        ["/Active Directory/CORP/All Domains"]
    );
}

#[test]
fn a_node_named_in_the_custom_search_path_alone_counts() {
    let printed = printed_search_paths(
        &["/Local/Default"],
        &["/Local/Default", "/LDAPv3/ldap.example.com"],
    );

    assert_eq!(directories(&printed).unwrap(), ["/LDAPv3/ldap.example.com"]);
}

#[test]
fn a_node_named_in_both_search_paths_is_named_once() {
    let both = ["/Local/Default", "/LDAPv3/ldap.example.com"];
    let printed = printed_search_paths(&both, &both);

    assert_eq!(directories(&printed).unwrap(), ["/LDAPv3/ldap.example.com"]);
}

#[test]
fn search_paths_dscl_did_not_print_are_refused() {
    assert!(directories(b"not a plist").is_err());
}

#[test]
fn search_paths_that_name_no_path_in_effect_are_refused() {
    let printed =
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict></dict></plist>";

    assert!(directories(printed).is_err());
}
