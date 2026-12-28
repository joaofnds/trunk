use super::fixtures::{
    files_with_a_submodule_in_their_place_on_linked, submodule_with_files_in_its_place_on_vendored,
};
use super::*;
use crate::test_repo::histories::{with_a_moved_submodule, with_a_submodule};
use crate::test_repo::stage_path;

#[test]
fn a_branch_without_the_submodule_leaves_its_folder_as_it_is() {
    let repository = with_a_submodule("module");

    check_out(&repository.repo(), &branch("before"), REFUSING_EDITS).unwrap();

    repository.assert_head_at("before");
    repository.assert_file_content("module/inner.txt", "first");
    assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
}

#[test]
fn work_inside_the_submodule_does_not_stop_the_checkout() {
    let repository = with_a_moved_submodule("module");
    repository.write("module/inner.txt", "edit");

    check_out(&repository.repo(), &branch("before"), REFUSING_EDITS).unwrap();

    repository.assert_head_at("before");
    repository.assert_file_content("module/inner.txt", "edit");
}

#[test]
fn the_submodules_branch_takes_the_folder_back() {
    let repository = with_a_submodule("module");
    check_out(&repository.repo(), &branch("before"), REFUSING_EDITS).unwrap();

    check_out(&repository.repo(), &branch("main"), REFUSING_EDITS).unwrap();

    repository.assert_head_at("main");
    repository.assert_file_content("module/inner.txt", "first");
    repository.assert_status_clean();
}

#[test]
fn a_submodule_replacing_tracked_files_gets_an_empty_folder() {
    let repository = files_with_a_submodule_in_their_place_on_linked();

    check_out(&repository.repo(), &branch("linked"), REFUSING_EDITS).unwrap();

    repository.assert_head_at("linked");
    repository.assert_status_clean();
}

mod when_the_checkout_would_lose_work {
    use super::*;

    #[test]
    fn a_branch_with_files_in_the_submodules_place_is_refused() {
        let repository = submodule_with_files_in_its_place_on_vendored();

        let refused =
            check_out(&repository.repo(), &branch("vendored"), REFUSING_EDITS).unwrap_err();

        assert_eq!(refused.code, Code::UntrackedInTheWay);
        repository.assert_head_at("main");
        repository.assert_file_content("module/inner.txt", "first");
    }

    #[test]
    fn a_staged_submodule_change_is_refused() {
        let repository = with_a_moved_submodule("module");
        stage_path(&repository.repo(), "module");

        let refused = check_out(&repository.repo(), &branch("before"), REFUSING_EDITS).unwrap_err();

        assert_eq!(refused.code, Code::DirtyWorkdir);
        repository.assert_head_at("main");
        repository.assert_file_staged("module");
    }

    #[test]
    fn a_submodule_staged_at_another_commit_than_the_branch_records_is_refused() {
        let repository = with_a_moved_submodule("module");
        check_out(&repository.repo(), &branch("before"), REFUSING_EDITS).unwrap();
        stage_path(&repository.repo(), "module");

        let refused = check_out(&repository.repo(), &branch("main"), REFUSING_EDITS).unwrap_err();

        assert_eq!(refused.code, Code::DirtyWorkdir);
        repository.assert_head_at("before");
        repository.assert_file_staged("module");
    }
}
