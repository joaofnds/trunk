use super::*;

const SECRET: &str = "0123456789abcdef0123456789abcdef";

fn secret() -> Secret {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("secret");
    std::fs::write(&path, SECRET).unwrap();

    Secret::read(&path).unwrap()
}

fn answer(head: &[u8], own: &Status) -> Result<String, ConnectionRefusal> {
    Upgrade::read(head, Some(&secret()))?.answer(own)
}

fn delta() -> Status {
    Status {
        login: Some("ada@example.com".into()),
        name: "delta.tail1234.ts.net".into(),
        suffix: "tail1234.ts.net".into(),
        machines: std::collections::HashMap::new(),
        addresses: vec![
            "100.111.161.6".parse().unwrap(),
            "fd7a:115c:a1e0::f135:a107".parse().unwrap(),
        ],
        magic_dns: true,
        https: true,
        macs: Vec::new(),
    }
}

fn upgrade(extra: &str) -> Vec<u8> {
    upgrade_from(FROM_GAMMA, extra)
}

const FROM_GAMMA: &str = "X-Forwarded-For: 100.101.102.103\r\n";

fn upgrade_from(source: &str, extra: &str) -> Vec<u8> {
    upgrade_to(&format!("/{SECRET}/"), source, extra)
}

fn upgrade_to(path: &str, source: &str, extra: &str) -> Vec<u8> {
    format!(
            "GET {path} HTTP/1.1\r\nHost: delta.tail1234.ts.net:47801\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n{source}{extra}\r\n"
        )
        .into_bytes()
}

const OWNER: &str = "Tailscale-User-Login: ada@example.com\r\n";

#[test]
fn an_upgrade_that_does_not_start_with_the_secret_did_not_come_through_serve() {
    let head = upgrade_to("/", FROM_GAMMA, OWNER);

    assert_eq!(
        answer(&head, &delta()),
        Err(ConnectionRefusal::NotThroughServe)
    );
}

#[test]
fn a_listener_with_no_secret_lets_nothing_in() {
    let head = upgrade(OWNER);

    assert_eq!(
        Upgrade::read(&head, None),
        Err(ConnectionRefusal::NotThroughServe)
    );
}

#[test]
fn a_request_without_the_secret_is_refused_before_anything_else_is_read() {
    let head = format!("OPTIONS /{SECRET}x HTTP/1.1\r\nHost: delta\r\n\r\n");

    assert_eq!(
        answer(head.as_bytes(), &delta()),
        Err(ConnectionRefusal::NotThroughServe)
    );
}

#[test]
fn an_upgrade_from_this_machines_own_address_is_refused() {
    let head = upgrade_from("X-Forwarded-For: 100.111.161.6\r\n", OWNER);

    assert_eq!(
        answer(&head, &delta()),
        Err(ConnectionRefusal::FromThisMachine)
    );
}

#[test]
fn an_upgrade_from_this_machines_own_ipv6_address_written_another_way_is_refused() {
    let head = upgrade_from("X-Forwarded-For: fd7a:115c:a1e0:0::f135:a107\r\n", OWNER);

    assert_eq!(
        answer(&head, &delta()),
        Err(ConnectionRefusal::FromThisMachine)
    );
}

#[test]
fn an_upgrade_from_this_machines_own_ipv4_address_mapped_into_ipv6_is_refused() {
    let head = upgrade_from("X-Forwarded-For: ::ffff:100.111.161.6\r\n", OWNER);

    assert_eq!(
        answer(&head, &delta()),
        Err(ConnectionRefusal::FromThisMachine)
    );
}

#[test]
fn an_upgrade_that_names_no_source_is_refused() {
    assert_eq!(
        answer(&upgrade_from("", OWNER), &delta()),
        Err(ConnectionRefusal::FromThisMachine)
    );
}

#[test]
fn an_upgrade_that_names_two_sources_is_refused() {
    let head = upgrade_from(
        "X-Forwarded-For: 100.101.102.103\r\nX-Forwarded-For: 100.101.102.104\r\n",
        OWNER,
    );

    assert_eq!(
        answer(&head, &delta()),
        Err(ConnectionRefusal::FromThisMachine)
    );
}

#[test]
fn an_upgrade_whose_source_is_no_address_is_refused() {
    let head = upgrade_from("X-Forwarded-For: 100.101.102.103, 10.0.0.1\r\n", OWNER);

    assert_eq!(
        answer(&head, &delta()),
        Err(ConnectionRefusal::FromThisMachine)
    );
}

#[test]
fn a_machine_whose_tailscale_names_none_of_its_addresses_lets_nobody_in() {
    let unaddressed = Status {
        addresses: Vec::new(),
        ..delta()
    };

    assert_eq!(
        answer(&upgrade(OWNER), &unaddressed),
        Err(ConnectionRefusal::NoStatus)
    );
}

#[test]
fn an_upgrade_from_the_owners_login_is_let_in() {
    let head = upgrade("Tailscale-User-Login: ada@example.com\r\n");

    let answered = answer(&head, &delta()).unwrap();

    assert!(answered.starts_with("HTTP/1.1 101 Switching Protocols\r\n"));
    assert!(answered.contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n"));
}

#[test]
fn an_upgrade_from_another_login_is_refused() {
    let head = upgrade("Tailscale-User-Login: eve@example.com\r\n");

    assert_eq!(answer(&head, &delta()), Err(ConnectionRefusal::NotTheOwner));
}

#[test]
fn an_upgrade_with_no_login_as_from_a_tagged_device_is_refused() {
    assert_eq!(
        answer(&upgrade(""), &delta()),
        Err(ConnectionRefusal::NotTheOwner)
    );
}

#[test]
fn an_upgrade_with_two_logins_is_refused() {
    let head = upgrade(
        "Tailscale-User-Login: eve@example.com\r\nTailscale-User-Login: ada@example.com\r\n",
    );

    assert_eq!(answer(&head, &delta()), Err(ConnectionRefusal::NotTheOwner));
}

#[test]
fn an_upgrade_naming_another_machine_is_refused() {
    let head = String::from_utf8(upgrade("Tailscale-User-Login: ada@example.com\r\n"))
        .unwrap()
        .replace("delta.tail1234.ts.net", "evil.example");

    assert_eq!(
        answer(head.as_bytes(), &delta()),
        Err(ConnectionRefusal::NotTheOwner)
    );
}

#[test]
fn a_tagged_machine_lets_nobody_in() {
    let tagged = Status {
        login: None,
        ..delta()
    };
    let head = upgrade("Tailscale-User-Login: ada@example.com\r\n");

    assert_eq!(answer(&head, &tagged), Err(ConnectionRefusal::NotTheOwner));
}

#[test]
fn an_upgrade_a_web_page_opened_from_the_owners_device_is_refused() {
    let head = upgrade("Tailscale-User-Login: ada@example.com\r\nOrigin: https://evil.example\r\n");

    assert_eq!(
        answer(&head, &delta()),
        Err(ConnectionRefusal::FromAWebPage)
    );
}

#[test]
fn a_plain_request_from_the_owner_is_no_upgrade() {
    let head = format!(
        "GET /{SECRET}/ HTTP/1.1\r\nHost: delta.tail1234.ts.net\r\nTailscale-User-Login: ada@example.com\r\n\r\n"
    );

    assert_eq!(
        answer(head.as_bytes(), &delta()),
        Err(ConnectionRefusal::NotAnUpgrade)
    );
}

#[test]
fn a_preflight_is_no_upgrade() {
    let head = String::from_utf8(upgrade("Tailscale-User-Login: ada@example.com\r\n"))
        .unwrap()
        .replace("GET", "OPTIONS");

    assert_eq!(
        answer(head.as_bytes(), &delta()),
        Err(ConnectionRefusal::NotAnUpgrade)
    );
}

#[test]
fn a_login_tailscale_encoded_is_read_as_it_was_meant() {
    let owner = Status {
        login: Some("zoë@example.com".into()),
        ..delta()
    };
    let head = upgrade("Tailscale-User-Login: =?utf-8?q?zo=C3=AB@example.com?=\r\n");

    assert!(answer(&head, &owner).is_ok());
}
