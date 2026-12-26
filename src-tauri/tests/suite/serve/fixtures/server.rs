use std::path::Path;

use crate::common::context::TestContext;
use crate::common::serve::harness::ServeHarness;
use crate::common::serve::web_socket::Login;

pub(crate) fn harness() -> ServeHarness {
    ServeHarness::setup(Path::new(env!("CARGO_BIN_EXE_trunk")))
}

pub(crate) fn repository() -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("first commit")
        .with_file("notes.md", "notes")
        .with_commit("second commit")
        .build()
}

pub(crate) const OWNER: Login = Some("ada@example.com");
