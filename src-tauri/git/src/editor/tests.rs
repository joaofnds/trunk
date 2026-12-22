use super::*;
use std::fs;

#[test]
fn script_file_is_created_with_executable_permissions() {
    let handle = prepare("hello").expect("prepare() must succeed on happy path");

    assert!(
        handle.script_path().exists(),
        "script file must exist after prepare()",
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(handle.script_path())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o755, "script file must be chmod 0o755");
    }
}

#[test]
fn script_file_contains_shebang_and_cp_invocation() {
    let handle = prepare("ignored").expect("prepare() must succeed");
    let script = fs::read_to_string(handle.script_path()).unwrap();

    assert!(
        script.starts_with("#!/bin/sh\n"),
        "script must start with shebang, got: {script:?}",
    );

    let msg_path_str = handle.msg_path().display().to_string();
    let expected_cp = format!("cp {} \"$1\"", shell_single_quote(&msg_path_str));
    assert!(
        script.contains(&expected_cp),
        "script must contain shell-quoted cp pattern {expected_cp:?} (T-75-T04 mitigation), got: {script:?}",
    );
}

#[test]
fn keyed_editor_script_reads_the_directory_the_rebase_writes() {
    let editor = keyed_rebase_editor().expect("keyed_rebase_editor() must succeed");
    let script = fs::read_to_string(editor.script_path()).unwrap();

    assert!(
        script.contains(MESSAGE_DIR),
        "the script must look in the directory interactive_rebase files messages in, got: {script:?}",
    );
    assert!(
        !script.contains("@MESSAGE_DIR@"),
        "placeholder must be substituted, got: {script:?}",
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(editor.script_path())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o755, "git has to be able to execute it");
    }
}

#[test]
fn keyed_editor_script_is_removed_when_the_handle_leaves_scope() {
    let script_path = {
        let editor = keyed_rebase_editor().expect("keyed_rebase_editor() must succeed");
        editor.script_path().to_path_buf()
    };

    assert!(
        !script_path.exists(),
        "an early return must not leak an executable script",
    );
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

#[test]
fn message_file_contains_payload_verbatim_including_newlines_and_pound_signs() {
    let payload = "Merge branch 'foo'\n\n# preserved verbatim, no comment stripping\n";
    let handle = prepare(payload).expect("prepare() must succeed");

    let written = fs::read_to_string(handle.msg_path()).unwrap();
    assert_eq!(
        written, payload,
        "message file must contain payload verbatim, so defaults flow through unchanged",
    );
}

#[test]
fn message_file_contains_empty_string_when_prepared_with_empty_payload() {
    let handle = prepare("").expect("prepare() must succeed even with empty payload");
    let written = fs::read_to_string(handle.msg_path()).unwrap();
    assert_eq!(written, "", "empty payload must yield empty msg file");
}

#[test]
fn drop_removes_both_files_on_happy_path() {
    let handle = prepare("x").expect("prepare() must succeed");
    let script_path = handle.script_path().to_path_buf();
    let msg_path = handle.msg_path().to_path_buf();

    assert!(script_path.exists(), "script file must exist before drop");
    assert!(msg_path.exists(), "msg file must exist before drop");

    drop(handle);

    assert!(!script_path.exists(), "script file must be removed on Drop");
    assert!(!msg_path.exists(), "msg file must be removed on Drop");
}

#[test]
fn drop_removes_both_files_when_handle_leaves_scope() {
    // Models a caller's `?` early-return path: the handle is constructed
    // and immediately goes out of scope when the next call returns Err.
    let (script_path, msg_path) = {
        let handle = prepare("x").expect("prepare() must succeed");
        (
            handle.script_path().to_path_buf(),
            handle.msg_path().to_path_buf(),
        )
    };

    assert!(
        !script_path.exists(),
        "script file must be removed when handle leaves scope",
    );
    assert!(
        !msg_path.exists(),
        "msg file must be removed when handle leaves scope",
    );
}

#[test]
fn temp_paths_live_under_system_temp_dir() {
    let handle = prepare("x").expect("prepare() must succeed");
    let temp_dir = std::env::temp_dir();

    // Canonicalize to handle symlinked /tmp → /private/tmp on macOS.
    let temp_canonical = fs::canonicalize(&temp_dir).unwrap_or(temp_dir);
    let script_canonical = fs::canonicalize(handle.script_path())
        .unwrap_or_else(|_| handle.script_path().to_path_buf());
    let msg_canonical =
        fs::canonicalize(handle.msg_path()).unwrap_or_else(|_| handle.msg_path().to_path_buf());

    assert!(
        script_canonical.starts_with(&temp_canonical),
        "script path must live under temp_dir() (T-75-T01 TOCTOU mitigation): \
             script={script_canonical:?} temp_dir={temp_canonical:?}",
    );
    assert!(
        msg_canonical.starts_with(&temp_canonical),
        "msg path must live under temp_dir() (T-75-T01 TOCTOU mitigation): \
             msg={msg_canonical:?} temp_dir={temp_canonical:?}",
    );
}

#[test]
fn multiple_prepare_calls_produce_distinct_paths() {
    let a = prepare("a").expect("first prepare() must succeed");
    let b = prepare("b").expect("second prepare() must succeed");

    assert_ne!(
        a.script_path(),
        b.script_path(),
        "distinct calls must yield distinct script paths (no fixed names)",
    );
    assert_ne!(
        a.msg_path(),
        b.msg_path(),
        "distinct calls must yield distinct msg paths (no fixed names)",
    );
}

// Note on the partial-cleanup invariant:
//
// `prepare()` must clean up partially-created files if it fails mid-way
// (e.g. msg write succeeds but script write fails). The `Drop` impl only
// runs once `EditorHandle` has been constructed; the pre-construction
// window is the helper's own responsibility.
//
// Injecting a deterministic failure (e.g. blocking chmod by mounting the
// path as a read-only directory) requires more test scaffolding than the
// cleanup branch itself, and OS behaviour varies across CI runners. The
// invariant is documented in code via the per-step cleanup arms inside
// `prepare()` and the `T-75-T05` row of the plan's threat model. Skipping
// the test here per the executor decision called out in the PLAN
// (Task 1 behavior, last bullet).
