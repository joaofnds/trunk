use trunk_git::error::Code;

use super::fixtures::staged_submodule::staged_submodule_bump;

#[test]
fn stash_save_refuses_a_staged_submodule_and_leaves_it_staged() {
    let ctx = staged_submodule_bump("module");

    let refused = ctx.stash_save("wip").unwrap_err();

    assert_eq!(refused.code, Code::Unsupported);
    assert_eq!(ctx.list_stashes().unwrap(), []);
    ctx.assert_file_staged("module");
}
