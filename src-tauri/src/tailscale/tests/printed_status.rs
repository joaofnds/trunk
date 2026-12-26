use serde_json::json;

use crate::tailscale::no_status::NoStatus;
use crate::tailscale::status::Status;

pub(super) fn status(own: &serde_json::Value) -> serde_json::Value {
    json!({
        "BackendState": "Running",
        "Self": own,
        "User": {
            "7": { "LoginName": "ada@example.com" },
            "9": { "LoginName": "tagged-devices" },
        },
        "CurrentTailnet": { "MagicDNSSuffix": "tail1234.ts.net" },
    })
}

pub(super) fn read(printed: &serde_json::Value) -> Result<Status, NoStatus> {
    Status::read(&serde_json::to_vec(printed).unwrap())
}

pub(super) fn tailnet(own: &serde_json::Value) -> Status {
    let mut printed = status(own);
    printed["User"]["8"] = json!({ "LoginName": "eve@example.com" });
    printed["Peer"] = json!({
        "nodekey:1": { "UserID": 7, "DNSName": "Gamma.tail1234.ts.net." },
        "nodekey:2": { "UserID": 8, "DNSName": "eve-laptop.tail1234.ts.net." },
        "nodekey:3": { "UserID": 9, "DNSName": "ci.tail1234.ts.net.", "Tags": ["tag:ci"] },
    });

    read(&printed).unwrap()
}
