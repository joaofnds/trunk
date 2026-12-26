use std::fs;
use std::process::Command;
use trunk_git::error::Code;
use trunk_git::test_repo::fixture_with_a_staged_file;
use trunk_git::working_tree_file::read_tracked_working_tree_file;

fn assert_current_file_is_refused(repo: &git2::Repository, path: &str) {
    let error = read_tracked_working_tree_file(repo, path).unwrap_err();

    assert_eq!(error.code, Code::NotFound);
    assert!(!error.message.contains("DUMMY_SECRET"));
}

#[test]
fn a_final_file_symlink_is_refused() {
    let (directory, repo) = fixture_with_a_staged_file("leak.txt", "tracked\n");
    fs::write(directory.path().join("secret.env"), "DUMMY_SECRET\n").unwrap();
    fs::remove_file(directory.path().join("leak.txt")).unwrap();
    std::os::windows::fs::symlink_file("secret.env", directory.path().join("leak.txt")).unwrap();

    assert_current_file_is_refused(&repo, "leak.txt");
}

#[test]
fn a_parent_directory_symlink_is_refused() {
    let (directory, repo) = fixture_with_a_staged_file("alias/private", "tracked\n");
    fs::remove_file(directory.path().join("alias/private")).unwrap();
    fs::remove_dir(directory.path().join("alias")).unwrap();
    fs::create_dir(directory.path().join("protected")).unwrap();
    fs::write(directory.path().join("protected/private"), "DUMMY_SECRET\n").unwrap();
    std::os::windows::fs::symlink_dir("protected", directory.path().join("alias")).unwrap();

    assert_current_file_is_refused(&repo, "alias/private");
}

#[test]
fn a_parent_directory_junction_is_refused() {
    let (directory, repo) = fixture_with_a_staged_file("alias/private", "tracked\n");
    fs::remove_file(directory.path().join("alias/private")).unwrap();
    fs::remove_dir(directory.path().join("alias")).unwrap();
    fs::create_dir(directory.path().join("protected")).unwrap();
    fs::write(directory.path().join("protected/private"), "DUMMY_SECRET\n").unwrap();
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(directory.path().join("alias"))
        .arg(directory.path().join("protected"))
        .status()
        .unwrap();
    assert!(status.success(), "mklink /J must create the test junction");

    assert_current_file_is_refused(&repo, "alias/private");
}
