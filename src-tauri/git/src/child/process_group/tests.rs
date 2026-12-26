use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use super::ProcessGroup;
use crate::test_repo::by;

#[test]
fn a_stopped_git_removes_the_lock_files_it_holds() {
    let temp = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init_bare(temp.path()).unwrap();
    let tree_oid = repo.treebuilder(None).unwrap().write().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let signature = by("Mia", 100);
    let oid = repo
        .commit(None, &signature, &signature, "Initial", &tree, &[])
        .unwrap();
    let mut child = Command::new("git")
        .args(["update-ref", "--stdin"])
        .current_dir(temp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    writeln!(input, "start\ncreate refs/heads/topic {oid}\nprepare").unwrap();
    input.flush().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    output.read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "start: ok");
    line.clear();
    output.read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "prepare: ok");
    assert!(repo.path().join("refs/heads/topic.lock").exists());

    ProcessGroup { pid: child.id() }.stop();
    let status = child.wait().unwrap();

    assert!(!status.success());
    assert!(!repo.path().join("refs/heads/topic.lock").exists());
    assert!(repo.find_reference("refs/heads/topic").is_err());
}
