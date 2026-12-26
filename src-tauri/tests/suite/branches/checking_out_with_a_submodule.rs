use trunk_git::error::Code;
use trunk_git::test_repo::stage_path;

use crate::branches::fixtures::submodules::{
    assert_not_staged, files_with_a_submodule_in_their_place_on_linked,
    submodule_with_files_in_its_place_on_vendored,
};
use crate::common::submodules::{moved_submodule, recorded_submodule};

#[test]
fn a_branch_without_the_submodule_leaves_its_folder_as_it_is() {
    let ctx = recorded_submodule("module");

    ctx.checkout_branch("before").unwrap();

    ctx.assert_head_at("before");
    ctx.assert_file_content("module/inner.txt", "first");
    assert_not_staged(&ctx, "module");
}

#[test]
fn work_inside_the_submodule_does_not_stop_the_checkout() {
    let ctx = moved_submodule("module");
    std::fs::write(ctx.repo_path().join("module/inner.txt"), "edit").unwrap();

    ctx.checkout_branch("before").unwrap();

    ctx.assert_head_at("before");
    ctx.assert_file_content("module/inner.txt", "edit");
}

#[test]
fn the_submodules_branch_takes_the_folder_back() {
    let ctx = recorded_submodule("module");
    ctx.checkout_branch("before").unwrap();

    ctx.checkout_branch("main").unwrap();

    ctx.assert_head_at("main");
    ctx.assert_file_content("module/inner.txt", "first");
    ctx.assert_status_clean();
}

#[test]
fn a_submodule_replacing_tracked_files_gets_an_empty_folder() {
    let ctx = files_with_a_submodule_in_their_place_on_linked();

    ctx.checkout_branch("linked").unwrap();

    ctx.assert_head_at("linked");
    ctx.assert_status_clean();
}

mod when_the_checkout_would_lose_work {
    use super::*;

    #[test]
    fn a_branch_with_files_in_the_submodules_place_is_refused() {
        let ctx = submodule_with_files_in_its_place_on_vendored();

        let refused = ctx.checkout_branch("vendored").unwrap_err();

        assert_eq!(refused.code, Code::DirtyWorkdir);
        ctx.assert_head_at("main");
        ctx.assert_file_content("module/inner.txt", "first");
    }

    #[test]
    fn a_staged_submodule_change_is_refused() {
        let ctx = moved_submodule("module");
        stage_path(&ctx.repo(), "module");

        let refused = ctx.checkout_branch("before").unwrap_err();

        assert_eq!(refused.code, Code::DirtyWorkdir);
        ctx.assert_head_at("main");
        ctx.assert_file_staged("module");
    }

    #[test]
    fn a_submodule_staged_at_another_commit_than_the_branch_records_is_refused() {
        let ctx = moved_submodule("module");
        ctx.checkout_branch("before").unwrap();
        stage_path(&ctx.repo(), "module");

        let refused = ctx.checkout_branch("main").unwrap_err();

        assert_eq!(refused.code, Code::DirtyWorkdir);
        ctx.assert_head_at("before");
        ctx.assert_file_staged("module");
    }
}
