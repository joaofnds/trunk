use trunk_git::error::Code;

use crate::commit_actions::fixtures::history::build_two_commit_ctx;

#[test]
fn a_tag_made_on_an_older_commit_names_that_commit_and_keeps_its_message() {
    let (ctx, first_oid, _second_oid) = build_two_commit_ctx();

    ctx.create_tag(&first_oid, "v1.0.0", "Release 1.0").unwrap();

    let repo = ctx.repo();
    let tag = repo
        .find_reference("refs/tags/v1.0.0")
        .unwrap()
        .peel_to_tag()
        .unwrap();
    assert_eq!(tag.target_id().to_string(), first_oid);
    assert_eq!(tag.message().unwrap(), Some("Release 1.0"));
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
