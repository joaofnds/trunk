use std::path::Path;

use super::INSTALLED;
use crate::app_identity::RELEASED;
use crate::sharing::agent::{Job, Trunk};

pub(super) fn job() -> Job<'static> {
    Job {
        program: Path::new(INSTALLED),
        data: Path::new("/Users/ada/store"),
    }
}

pub(super) fn refusal(program: &str) -> Option<String> {
    let trunk = Trunk {
        program: Path::new(program),
        identifier: RELEASED,
    };

    trunk.refusal_to_share(Path::new("/Users/ada"))
}

pub(super) fn refused_where_it_runs(program: &str) -> bool {
    refusal(program).as_deref() == Some("Trunk is not installed in Applications")
}
