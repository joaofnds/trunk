use trunk_git::error::Code;

use crate::commit_actions::fixtures::history::build_two_commit_ctx;

// --- create_tag tests ---

#[test]
fn create_tag_annotated() {
    let (ctx, _first_oid, second_oid) = build_two_commit_ctx();

    let result = ctx.create_tag(&second_oid, "v1.0.0", "Release 1.0");
    assert!(result.is_ok(), "create_tag should succeed");

    ctx.assert_tag_exists("v1.0.0");
}

#[test]
fn create_tag_empty_message_uses_name() {
    let (ctx, _first_oid, second_oid) = build_two_commit_ctx();

    let result = ctx.create_tag(&second_oid, "v2.0.0", "");
    assert!(
        result.is_ok(),
        "create_tag with empty message should succeed"
    );

    let repo = ctx.repo();
    let tag_ref = repo.find_reference("refs/tags/v2.0.0").unwrap();
    let tag_obj = tag_ref.peel_to_tag().unwrap();
    assert_eq!(tag_obj.message().unwrap().unwrap(), "v2.0.0");
}

#[test]
fn create_tag_duplicate_fails() {
    let (ctx, _first_oid, second_oid) = build_two_commit_ctx();

    ctx.create_tag(&second_oid, "v1.0.0", "first").unwrap();
    let result = ctx.create_tag(&second_oid, "v1.0.0", "second");
    assert!(result.is_err(), "duplicate tag should fail");
    assert_eq!(result.unwrap_err().code, Code::GitExists);
}

// --- delete_tag tests ---

#[test]
fn delete_tag_removes_ref() {
    let (ctx, _first_oid, second_oid) = build_two_commit_ctx();

    ctx.create_tag(&second_oid, "v-del", "to delete").unwrap();
    ctx.assert_tag_exists("v-del");

    let result = ctx.delete_tag("v-del");
    assert!(
        result.is_ok(),
        "delete_tag should succeed: {:?}",
        result.err()
    );

    let repo = ctx.repo();
    assert!(
        repo.find_reference("refs/tags/v-del").is_err(),
        "tag v-del should no longer exist"
    );
}
