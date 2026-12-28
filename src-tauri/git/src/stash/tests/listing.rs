use super::fixture::stashes;
use crate::test_repo::git;
use crate::test_repo::histories::one_commit;

#[test]
fn names_a_stash_stored_with_no_message_after_its_commit() {
    let repository = one_commit();
    repository.write("file.txt", "stashed");
    let made = git(repository.repo_path(), &["stash", "create"]);
    git(repository.repo_path(), &["stash", "store", "-m", "", &made]);

    let listed = stashes(&repository);

    let commits_own = git(
        repository.repo_path(),
        &["show", "--no-patch", "--format=%s", &made],
    );
    assert_eq!(listed[0].message, commits_own);
}

#[cfg(unix)]
mod with_a_message_that_is_not_utf_8 {
    use super::super::fixture::stashed_by_git;
    use super::*;

    #[test]
    fn reads_it_in_the_encoding_its_commit_names() {
        let repository = stashed_by_git(&["i18n.commitEncoding=ISO-8859-1"], b"caf\xe9");

        let listed = stashes(&repository);

        assert_eq!(listed[0].message, "On main: café");
    }

    #[test]
    fn reads_it_as_git_converted_it_when_its_commit_names_none() {
        let repository = stashed_by_git(&[], b"caf\xe9");

        let listed = stashes(&repository);

        assert_eq!(listed[0].message, "On main: café");
    }
}
