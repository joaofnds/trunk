use trunk_git::error::Code;
use trunk_git::working_tree_file::read_tracked_working_tree_file;

pub(super) fn assert_current_file_is_refused(repo: &git2::Repository, path: &str) {
    let error = read_tracked_working_tree_file(repo, &path.into()).unwrap_err();

    assert_eq!(error.code, Code::NotFound);
    assert!(!error.message.contains("DUMMY_SECRET"));
}
