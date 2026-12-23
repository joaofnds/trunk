use crate::common::context::TestContext;

#[test]
fn resolve_ref_returns_oid_for_valid_branch() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let expected_oid = ctx
        .repo()
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();

    let result = ctx.resolve_ref("main");
    assert!(
        result.is_ok(),
        "resolve_ref should succeed for valid branch"
    );
    assert_eq!(
        result.unwrap(),
        expected_oid,
        "resolved OID should match the branch tip commit"
    );
}

#[test]
fn resolve_ref_fails_for_nonexistent_ref() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let result = ctx.resolve_ref("refs/heads/nonexistent");
    assert!(
        result.is_err(),
        "resolve_ref should fail for nonexistent ref"
    );
}
