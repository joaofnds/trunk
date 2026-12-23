use super::*;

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
