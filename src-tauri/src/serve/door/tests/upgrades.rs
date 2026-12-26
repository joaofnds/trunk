use super::secrets::secret;
use super::{FROM_GAMMA, SECRET};
use crate::serve::door::{ConnectionRefusal, Upgrade};
use crate::tailscale::Status;

pub(super) fn answer(head: &[u8], own: &Status) -> Result<String, ConnectionRefusal> {
    Upgrade::read(head, Some(&secret()))?.answer(own)
}

pub(super) fn delta() -> Status {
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

pub(super) fn upgrade(extra: &str) -> Vec<u8> {
    upgrade_from(FROM_GAMMA, extra)
}

pub(super) fn upgrade_from(source: &str, extra: &str) -> Vec<u8> {
    upgrade_to(&format!("/{SECRET}/"), source, extra)
}

pub(super) fn upgrade_to(path: &str, source: &str, extra: &str) -> Vec<u8> {
    format!(
            "GET {path} HTTP/1.1\r\nHost: delta.tail1234.ts.net:47801\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n{source}{extra}\r\n"
        )
        .into_bytes()
}
