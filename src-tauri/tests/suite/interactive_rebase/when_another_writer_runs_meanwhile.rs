use trunk_git::error::Code;
use trunk_lib::operation::interactive_rebase::RebaseAction;

use crate::common::context::TestContext;
use crate::common::drivers::commit::commit_what_is_staged;
use crate::interactive_rebase::fixtures::history::without_commit_signing;
use crate::interactive_rebase::fixtures::reading::oid_of;
use crate::interactive_rebase::fixtures::todo_rows::todo;

#[test]
fn a_start_refuses_once_a_commit_landed_while_it_waited() {
    let mut ctx = TestContext::builder()
        .with_file("a.txt", "a")
        .with_commit("A")
        .with_file("b.txt", "b")
        .with_commit("B")
        .build();
    without_commit_signing(&ctx);
    let listing = ctx
        .get_rebase_todo(&oid_of(&ctx, "A").to_string(), false)
        .unwrap();
    let items = [todo(oid_of(&ctx, "B"), RebaseAction::Pick, None)];

    let err = ctx
        .act_while_another_writer(
            |_| (),
            |repo, ()| commit_what_is_staged(repo),
            |ctx| ctx.start_rebase_from_preview(&listing, &items).map(drop),
        )
        .expect_err("a todo that no longer lists the branch dropped the commit made meanwhile");

    assert_eq!(err.code, Code::RebaseTodoStale);
}
