use super::named;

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

    assert_eq!(named(&printed).unwrap(), Vec::<String>::new());
}

#[test]
fn a_mac_bound_to_a_directory_server_names_its_node() {
    let printed = printed_search_paths(
        &["/Local/Default", "/Active Directory/CORP/All Domains"],
        &["/Local/Default"],
    );

    assert_eq!(
        named(&printed).unwrap(),
        ["/Active Directory/CORP/All Domains"]
    );
}

#[test]
fn a_node_named_in_the_custom_search_path_alone_counts() {
    let printed = printed_search_paths(
        &["/Local/Default"],
        &["/Local/Default", "/LDAPv3/ldap.example.com"],
    );

    assert_eq!(named(&printed).unwrap(), ["/LDAPv3/ldap.example.com"]);
}

#[test]
fn a_node_named_in_both_search_paths_is_named_once() {
    let both = ["/Local/Default", "/LDAPv3/ldap.example.com"];
    let printed = printed_search_paths(&both, &both);

    assert_eq!(named(&printed).unwrap(), ["/LDAPv3/ldap.example.com"]);
}

#[test]
fn search_paths_dscl_did_not_print_are_refused() {
    assert!(named(b"not a plist").is_err());
}

#[test]
fn search_paths_that_name_no_path_in_effect_are_refused() {
    let printed =
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict></dict></plist>";

    assert!(named(printed).is_err());
}
