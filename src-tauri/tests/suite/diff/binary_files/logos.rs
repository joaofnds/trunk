use crate::common::context::TestContext;

pub(super) const LOGO: &[u8] = b"\x89PNG\0\x01";
pub(super) const EDITED_LOGO: &[u8] = b"\x89PNG\0\x02\x03\x04";

pub(super) fn edited_logo() -> TestContext {
    TestContext::builder()
        .with_binary_file("logo.png", LOGO)
        .with_commit("Add the logo")
        .with_binary_file("logo.png", EDITED_LOGO)
        .with_commit("Change the logo")
        .build()
}
