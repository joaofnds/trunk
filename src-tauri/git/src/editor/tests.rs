use std::fs;

use super::*;

#[test]
fn keyed_editor_script_reads_the_directory_the_rebase_writes() {
    let editor = keyed_rebase_editor().unwrap();

    let script = fs::read_to_string(&editor).unwrap();

    assert!(
        script.contains(&format!("--git-path {MESSAGE_DIR})")),
        "{script}"
    );
}

#[cfg(unix)]
#[test]
fn git_can_execute_the_keyed_editor_script() {
    use std::os::unix::fs::PermissionsExt;

    let editor = keyed_rebase_editor().unwrap();

    let mode = fs::metadata(&editor).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
}

#[test]
fn keyed_editor_script_is_removed_when_the_handle_leaves_scope() {
    let editor = keyed_rebase_editor().unwrap();
    let script = editor.to_path_buf();
    assert!(script.exists());

    drop(editor);

    assert!(!script.exists());
}

#[test]
fn shell_single_quote_wraps_plain_paths() {
    assert_eq!(shell_single_quote("/tmp/foo"), "'/tmp/foo'");
}

#[test]
fn shell_single_quote_escapes_embedded_single_quotes() {
    assert_eq!(shell_single_quote("/tmp/it's/foo"), "'/tmp/it'\\''s/foo'");
}

#[test]
fn shell_single_quote_passes_double_quotes_through_inert() {
    assert_eq!(shell_single_quote("/tmp/a\"b"), "'/tmp/a\"b'");
}
