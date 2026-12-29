use trunk_git::error::Code;

use super::*;

/// Canonicalizing here is what makes a repo opened through a symlink reach
/// the same reviews. Every other test canonicalizes in its own body, so this
/// is the one place the behavior is observable.
#[test]
fn a_symlinked_repo_resolves_to_the_same_key() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("repo");
    std::fs::create_dir(&real).unwrap();
    let link = dir.path().join("link-to-repo");
    std::os::unix::fs::symlink(&real, &link).unwrap();

    let state_map = OpenRepos::from_iter([("real".into(), real), ("link".into(), link)]);

    assert_eq!(
        canonical_of(&"link".into(), &state_map).unwrap(),
        canonical_of(&"real".into(), &state_map).unwrap(),
    );
}

#[test]
fn a_path_that_is_not_open_reports_not_open() {
    let error = canonical_of(&"nowhere".into(), &OpenRepos::default()).unwrap_err();

    assert_eq!(error.code, Code::NotOpen);
}
