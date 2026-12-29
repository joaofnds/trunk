use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use super::ProcessGroup;
use crate::test_repo::{by, commit_beside};

#[test]
fn a_stopped_git_removes_the_lock_files_it_holds() {
    let temporary = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init_bare(temporary.path()).unwrap();
    let oid = commit_beside(&repo, &[], &[], &by("Mia", 100), "Initial");
    let mut child = Command::new("git")
        .args(["update-ref", "--stdin"])
        .current_dir(temporary.path())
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
