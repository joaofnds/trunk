use trunk_git::error::Code;

use super::*;

#[test]
fn an_operation_git_wrote_no_message_for_has_none() {
    let (_dir, repo) = trunk_git::test_repo::fixture();

    assert_eq!(read(&repo).unwrap(), None);
}

#[test]
fn a_message_comes_without_the_list_of_conflicts() {
    let (_dir, repo) = trunk_git::test_repo::fixture();
    let written = "#12 pick\n\n# Conflicts:\n#\tf.txt\n";
    std::fs::write(repo.path().join("MERGE_MSG"), written).unwrap();

    assert_eq!(read(&repo).unwrap().as_deref(), Some("#12 pick"));
}

#[test]
fn a_message_that_is_not_utf8_can_still_be_edited() {
    let (_dir, repo) = trunk_git::test_repo::fixture();
    std::fs::write(repo.path().join("MERGE_MSG"), b"Merge branch 'caf\xe9'\n").unwrap();

    assert_eq!(
        read(&repo).unwrap().as_deref(),
        Some("Merge branch 'caf\u{fffd}'\n")
    );
}

#[test]
fn a_message_that_will_not_read_is_never_taken_for_none() {
    let (_dir, repo) = trunk_git::test_repo::fixture();
    std::fs::create_dir(repo.path().join("MERGE_MSG")).unwrap();

    assert_eq!(read(&repo).unwrap_err().code, Code::IoError);
}
