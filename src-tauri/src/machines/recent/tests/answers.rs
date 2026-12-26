use serde_json::Value;

use crate::machines::recent::{Recent, Repository};

pub(super) fn listed(answer: Value) -> Recent {
    Recent::answered("m5p", Ok(Some(Ok(answer))))
}

pub(super) fn repository(path: &str) -> Repository {
    Repository {
        name: format!("tailnet://m5p{path}"),
        path: path.into(),
    }
}
