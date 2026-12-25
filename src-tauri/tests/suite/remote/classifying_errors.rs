use trunk_git::error::Code;
use trunk_lib::user_git::classify_git_error;

#[test]
fn classify_auth_failure_password() {
    let err =
        classify_git_error("fatal: Authentication failed for 'https://github.com/user/repo.git'");
    assert_eq!(err.code, Code::AuthFailure);
}

#[test]
fn classify_a_sign_in_git_had_nobody_to_ask_for_as_auth_failure() {
    let err = classify_git_error(
        "fatal: could not read Username for 'https://github.com': terminal prompts disabled",
    );
    assert_eq!(err.code, Code::AuthFailure);
}

#[test]
fn classify_a_password_git_had_nobody_to_ask_for_as_auth_failure() {
    let err = classify_git_error(
        "fatal: could not read Password for 'https://user@github.com': Device not configured",
    );
    assert_eq!(err.code, Code::AuthFailure);
}

#[test]
fn classify_auth_failure_ssh() {
    let err = classify_git_error("permission denied (publickey).");
    assert_eq!(err.code, Code::AuthFailure);
}

#[test]
fn classify_a_remote_that_is_not_a_repository_as_a_remote_error() {
    let err = classify_git_error(
        "fatal: 'nosuch' does not appear to be a git repository\n\
         fatal: Could not read from remote repository.\n\n\
         Please make sure you have the correct access rights\n\
         and the repository exists.",
    );
    assert_eq!(err.code, Code::RemoteError);
}

#[test]
fn classify_an_ssh_key_the_server_refuses_as_auth_failure() {
    let err = classify_git_error(
        "git@github.com: Permission denied (publickey).\n\
         fatal: Could not read from remote repository.",
    );
    assert_eq!(err.code, Code::AuthFailure);
}

#[test]
fn classify_auth_failure_host_key() {
    let err = classify_git_error("Host key verification failed.");
    assert_eq!(err.code, Code::AuthFailure);
}

#[test]
fn classify_a_refused_connection_as_a_remote_error() {
    let err = classify_git_error("ssh: connect to host github.com port 22: Connection refused");
    assert_eq!(err.code, Code::RemoteError);
}

#[test]
fn classify_a_push_a_hook_declined_in_words_about_permission_as_declined() {
    let err = classify_git_error(
        "remote: Permission denied to update branch main\nTo ../remote.git\n ! [remote rejected] main -> main (pre-receive hook declined)\nerror: failed to push some refs to '../remote.git'",
    );
    assert_eq!(err.code, Code::PushDeclined);
}

#[test]
fn classify_non_fast_forward() {
    let err = classify_git_error("! [rejected] main -> main (non-fast-forward)");
    assert_eq!(err.code, Code::NonFastForward);
}

#[test]
fn classify_non_fast_forward_fetch_first() {
    let err = classify_git_error(
        "hint: Updates were rejected because the remote contains work that you do not have locally. Fetch first.",
    );
    assert_eq!(err.code, Code::NonFastForward);
}

#[test]
fn classify_a_failed_push_that_names_no_cause_is_not_non_fast_forward() {
    let err = classify_git_error("error: failed to push some refs to 'origin'");
    assert_eq!(err.code, Code::RemoteError);
}

#[test]
fn classify_remote_ref_updated_is_a_lease_refusal() {
    let err = classify_git_error(
        "! [rejected] main -> main (remote ref updated since checkout)\nerror: failed to push some refs",
    );
    assert_eq!(err.code, Code::PushLeaseRefused);
}

#[test]
fn classify_stale_info_is_a_lease_refusal() {
    let err = classify_git_error(
        "! [rejected] main -> main (stale info)\nerror: failed to push some refs",
    );
    assert_eq!(err.code, Code::PushLeaseRefused);
}

#[test]
fn classify_plain_divergence_is_not_a_lease_refusal() {
    let err = classify_git_error("! [rejected] main -> main (fetch first)");
    assert_eq!(err.code, Code::NonFastForward);
}

#[test]
fn classify_hook_forged_lease_markers_are_not_a_lease_refusal() {
    let err = classify_git_error(
        "remote: error: your push contains stale info, please retry\nremote: error: remote ref updated since checkout\n ! [rejected]        main -> main (fetch first)\nerror: failed to push some refs to 'origin'",
    );
    assert_eq!(err.code, Code::NonFastForward);
}

#[test]
fn classify_hook_forged_tag_exists_is_not_tag_exists() {
    let err = classify_git_error(
        "remote: note: v1.0 (already exists) on the mirror\nfatal: the remote end hung up unexpectedly\nerror: failed to push some refs to 'origin'",
    );
    assert_eq!(err.code, Code::RemoteError);
}

#[test]
fn classify_hook_decline_is_not_non_fast_forward() {
    // Verbatim git 2.55 output for a pre-receive decline. It carries "failed to push
    // some refs" like every failed push, and a force push cannot fix a declined hook.
    let err = classify_git_error(
        "remote: error: pushing to a protected branch is not allowed\n! [remote rejected] HEAD -> master (pre-receive hook declined)\nerror: failed to push some refs to '/tmp/hookprobe/remote.git'",
    );
    assert_eq!(err.code, Code::PushDeclined);
}

#[test]
fn classify_no_upstream() {
    let err = classify_git_error("fatal: The current branch feature has no upstream branch.");
    assert_eq!(err.code, Code::NoUpstream);
}

#[test]
fn classify_generic_error() {
    let err = classify_git_error("some random error that doesn't match any pattern");
    assert_eq!(err.code, Code::RemoteError);
}

#[test]
fn classify_mixed_case_auth() {
    let err = classify_git_error("FATAL: AUTHENTICATION FAILED");
    assert_eq!(err.code, Code::AuthFailure);
}

#[test]
fn classify_combined_stderr_with_progress_and_error() {
    let stderr = "Counting objects: 100% (3/3), done.\nfatal: Authentication failed for 'https://github.com/user/repo.git'";
    let err = classify_git_error(stderr);
    assert_eq!(err.code, Code::AuthFailure);
}
