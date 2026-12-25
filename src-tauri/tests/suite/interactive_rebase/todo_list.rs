use crate::common::context::TestContext;
use crate::interactive_rebase::fixtures::history::make_three_commit_ctx;

#[test]
fn get_rebase_todo_returns_commits_oldest_first() {
    let (ctx, oids) = make_three_commit_ctx();
    let base_oid = oids[0].to_string();

    let items = ctx.get_rebase_todo(&base_oid, false).unwrap().items;

    assert_eq!(items.len(), 2, "Should return 2 commits (excluding base)");
    assert_eq!(
        items[0].summary, "Second commit",
        "First item should be oldest (Second commit)"
    );
    assert_eq!(
        items[1].summary, "Third commit",
        "Second item should be newest (Third commit)"
    );
}

#[test]
fn get_rebase_todo_inclusive_includes_base_commit() {
    let (ctx, oids) = make_three_commit_ctx();
    let base_oid = oids[1].to_string();

    let items = ctx.get_rebase_todo(&base_oid, true).unwrap().items;

    assert_eq!(items.len(), 2, "Should return 2 commits (including base)");
    assert_eq!(
        items[0].summary, "Second commit",
        "Base commit should be included"
    );
    assert_eq!(items[1].summary, "Third commit");
}

#[test]
fn get_rebase_todo_returns_empty_when_base_equals_head() {
    let (ctx, oids) = make_three_commit_ctx();
    let base_oid = oids[2].to_string();

    let items = ctx.get_rebase_todo(&base_oid, false).unwrap().items;

    assert_eq!(
        items.len(),
        0,
        "Should return empty vec when base equals HEAD"
    );
}

#[test]
fn get_rebase_todo_item_has_correct_fields() {
    let (ctx, oids) = make_three_commit_ctx();
    let base_oid = oids[0].to_string();

    let items = ctx.get_rebase_todo(&base_oid, false).unwrap().items;

    let item = &items[0];
    assert_eq!(item.oid, oids[1].into(), "OID should match second commit");
    assert_eq!(
        item.short_oid,
        &oids[1].to_string()[..7],
        "short_oid should be first 7 chars"
    );
    assert_eq!(item.summary, "Second commit");
    assert_eq!(item.author_name, "Test User");
    assert!(
        item.author_timestamp > 0,
        "author_timestamp should be positive"
    );
}

#[test]
fn an_item_carries_its_message_as_it_was_written() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("Base")
        .with_file("a.txt", "two")
        .with_commit("Summary\nin two lines\n\nWhy it\nchanged\n")
        .build();
    let head = ctx.repo().head().unwrap().target().unwrap().to_string();

    let items = ctx.get_rebase_todo(&head, true).unwrap().items;

    assert_eq!(items[0].summary, "Summary in two lines");
    assert_eq!(
        items[0].message,
        "Summary\nin two lines\n\nWhy it\nchanged\n"
    );
}
