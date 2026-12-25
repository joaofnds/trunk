#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use super::*;

#[test]
fn git_can_execute_the_keyed_editor_script() {
    let editor = KeyedRebaseEditor::write().unwrap();

    let mode = fs::metadata(&editor.script).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
}

#[test]
fn keyed_editor_script_is_removed_when_the_handle_leaves_scope() {
    let editor = KeyedRebaseEditor::write().unwrap();
    let script = editor.script.to_path_buf();
    assert!(script.exists());

    drop(editor);

    assert!(!script.exists());
}

#[test]
fn the_shell_finds_a_script_whatever_its_folder_is_called() {
    let temporary = tempfile::tempdir().unwrap();
    let folder = temporary.path().join("Ada's \"own\" $HOME");
    let script = folder.join("editor.sh");
    fs::create_dir(&folder).unwrap();
    fs::write(&script, "#!/bin/sh\necho \"$1\"\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

    // As git runs an editor whose name the shell has to read.
    let as_git_does = format!("{} \"$@\"", editor_command(&script));
    let output = Command::new("sh")
        .args(["-c", &as_git_does, "editor", "todo"])
        .output()
        .unwrap();

    assert_eq!(String::from_utf8_lossy(&output.stdout), "todo\n");
}
