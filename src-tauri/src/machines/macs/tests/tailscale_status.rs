use std::collections::HashMap;

use crate::tailscale::{Mac, Status};

pub(super) fn status() -> Status {
    Status {
        login: Some("ada@example.com".into()),
        name: "delta.tail1234.ts.net".into(),
        suffix: "tail1234.ts.net".into(),
        machines: HashMap::new(),
        addresses: Vec::new(),
        magic_dns: true,
        https: true,
        macs: vec![Mac {
            name: "m5p".into(),
            online: true,
            last_seen: None,
        }],
    }
}
