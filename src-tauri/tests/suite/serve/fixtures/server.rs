use crate::common::context::TestContext;
use crate::common::serve::harness::ServeHarness;
use crate::common::serve::web_socket::Login;

pub(crate) fn harness() -> ServeHarness {
    ServeHarness::setup(env!("CARGO_BIN_EXE_trunk"))
}

pub(crate) fn repository() -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("first commit")
        .with_file("notes.md", "notes")
        .with_commit("second commit")
        .build()
}

/// The login delta is signed in to Tailscale with, which `DELTA_STATUS` names.
pub(crate) const OWNER: Login = Some("ada@example.com");
