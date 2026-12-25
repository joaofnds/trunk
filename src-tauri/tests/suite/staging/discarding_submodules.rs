use trunk_git::error::Code;

use crate::common::submodules::moved_submodule;

#[test]
fn discarding_a_submodule_is_refused_before_any_file_is_restored() {
    let ctx = moved_submodule("module");
    std::fs::write(ctx.repo_path().join("file.txt"), "edited").unwrap();

    let refused = ctx.discard_files(&["file.txt", "module"]).unwrap_err();

    assert_eq!(refused.code, Code::Unsupported);
    ctx.assert_file_content("file.txt", "edited");
}

#[test]
fn discard_all_discards_the_rest_and_reports_the_submodule_it_left() {
    let ctx = moved_submodule("module");
    std::fs::write(ctx.repo_path().join("file.txt"), "edited").unwrap();
    std::fs::write(ctx.repo_path().join("untracked.txt"), "new").unwrap();

    let refused = ctx.discard_all().unwrap_err();

    assert_eq!(refused.code, Code::Unsupported);
    assert!(refused.message.contains("module"), "{}", refused.message);
    ctx.assert_file_content("file.txt", "base");
    assert!(!ctx.repo_path().join("untracked.txt").exists());
}

#[test]
fn discarding_a_submodules_deletion_brings_its_empty_folder_back() {
    let ctx = moved_submodule("module");
    std::fs::remove_dir_all(ctx.repo_path().join("module")).unwrap();

    ctx.discard_file("module").unwrap();

    ctx.assert_status_clean();
}
