use trunk_git::object_id::ObjectId;

use crate::file_diff::FileDiff;

pub(super) fn contents(fd: &FileDiff) -> Vec<&str> {
    fd.hunks
        .iter()
        .flat_map(|h| h.lines.iter())
        .map(|l| l.content.as_str())
        .collect()
}

pub(super) fn working_tree_version_id(repo: &git2::Repository, path: &str) -> ObjectId {
    trunk_git::shown_file::version_of(
        repo,
        trunk_git::shown_file::ShownFile::WorkingTree,
        &path.into(),
    )
    .unwrap()
    .unwrap()
    .id()
    .unwrap()
    .into()
}
