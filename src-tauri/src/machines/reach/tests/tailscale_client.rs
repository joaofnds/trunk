use trunk_git::test_repo::write_program;

pub(super) fn tailscale_printing(
    status: &serde_json::Value,
) -> (tempfile::TempDir, std::path::PathBuf) {
    let client = tempfile::tempdir().unwrap();
    let printed = client.path().join("status.json");
    std::fs::write(&printed, status.to_string()).unwrap();
    let program = client.path().join("tailscale");
    write_program(
        &program,
        &format!("#!/bin/sh\ncat '{}'\n", printed.display()),
    );

    (client, program)
}

pub(super) fn signed_in(self_user: u64, self_tags: &[&str]) -> serde_json::Value {
    serde_json::json!({
        "BackendState": "Running",
        "Self": { "UserID": self_user, "DNSName": "here.tail1234.ts.net.", "Tags": self_tags },
        "User": { "7": { "LoginName": "ada@example.com" } },
        "Peer": {
            "nodekey:1": { "UserID": 7, "DNSName": "delta.tail1234.ts.net." },
            "nodekey:2": { "UserID": 8, "DNSName": "eve-laptop.tail1234.ts.net." },
        },
        "CurrentTailnet": { "MagicDNSSuffix": "tail1234.ts.net" },
    })
}
