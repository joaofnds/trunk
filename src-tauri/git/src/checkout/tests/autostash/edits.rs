use crate::stash;
use crate::test_repo::TestRepository;

pub(super) const FITTING: &str = "edit\n2\n3\n4\n5\n6\n7\n8\n9\n";
pub(super) const FITTED: &str = "edit\n2\n3\n4\n5\n6\n7\n8\nfeature\n";
pub(super) const CONFLICTING: &str = "1\n2\n3\n4\n5\n6\n7\n8\nedit\n";
pub(super) const STASHED: &str = "On main: autostash while switching to 'feature'";

pub(super) fn stashes(repository: &TestRepository) -> Vec<String> {
    let listed = stash::list(&mut repository.repo()).unwrap();

    listed.into_iter().map(|stash| stash.message).collect()
}

pub(super) fn named(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|&path| path.to_owned()).collect()
}
