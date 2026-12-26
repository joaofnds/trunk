use trunk_git::test_repo::head_commit;

use crate::common::context::TestContext;

pub(super) fn binary_change() -> (TestContext, String) {
    let ctx = TestContext::builder()
        .with_binary_file("logo.png", &[0x89, b'P', b'N', b'G', 0x00, 0x01])
        .with_commit("Add the logo")
        .with_binary_file(
            "logo.png",
            &[0x89, b'P', b'N', b'G', 0x00, 0x02, 0x03, 0x04],
        )
        .with_commit("Change the logo")
        .build();
    let head = head_commit(&ctx.repo()).to_string();

    (ctx, head)
}
