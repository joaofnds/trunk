use super::*;

#[test]
fn a_refused_password_is_an_auth_failure() {
    let error = classify("fatal: Authentication failed for 'https://github.com/user/repo.git'");

    assert_eq!(error.code, Code::AuthFailure);
}

#[test]
fn a_user_name_git_had_nobody_to_ask_for_is_an_auth_failure() {
    let error = classify(
        "fatal: could not read Username for 'https://github.com': terminal prompts disabled",
    );

    assert_eq!(error.code, Code::AuthFailure);
}

#[test]
fn a_password_git_had_nobody_to_ask_for_is_an_auth_failure() {
    let error = classify(
        "fatal: could not read Password for 'https://user@github.com': Device not configured",
    );

    assert_eq!(error.code, Code::AuthFailure);
}

#[test]
fn a_refused_ssh_key_is_an_auth_failure() {
    let error = classify("permission denied (publickey).");

    assert_eq!(error.code, Code::AuthFailure);
}

#[test]
fn an_ssh_key_the_named_server_refuses_is_an_auth_failure() {
    let error = classify(
        "git@github.com: Permission denied (publickey).\n\
         fatal: Could not read from remote repository.",
    );

    assert_eq!(error.code, Code::AuthFailure);
}

#[test]
fn an_unverified_host_key_is_an_auth_failure() {
    let error = classify("Host key verification failed.");

    assert_eq!(error.code, Code::AuthFailure);
}

#[test]
fn a_hook_that_declines_in_words_about_permission_declines_the_push() {
    let error = classify(
        "remote: Permission denied to update branch main\nTo ../remote.git\n ! [remote rejected] main -> main (pre-receive hook declined)\nerror: failed to push some refs to '../remote.git'",
    );

    assert_eq!(error.code, Code::PushDeclined);
}

#[test]
fn a_push_that_is_no_fast_forward_is_told_as_one() {
    let error = classify("! [rejected] main -> main (non-fast-forward)");

    assert_eq!(error.code, Code::NonFastForward);
}

#[test]
fn the_hint_to_fetch_first_tells_a_push_that_is_no_fast_forward() {
    let error = classify(
        "hint: Updates were rejected because the remote contains work that you do not have locally. Fetch first.",
    );

    assert_eq!(error.code, Code::NonFastForward);
}

#[test]
fn a_failed_push_that_names_no_cause_is_a_remote_error() {
    let error = classify("error: failed to push some refs to 'origin'");

    assert_eq!(error.code, Code::RemoteError);
}

#[test]
fn a_remote_ref_updated_since_checkout_refuses_the_lease() {
    let error = classify(
        "! [rejected] main -> main (remote ref updated since checkout)\nerror: failed to push some refs",
    );

    assert_eq!(error.code, Code::PushLeaseRefused);
}

#[test]
fn stale_info_refuses_the_lease() {
    let error = classify("! [rejected] main -> main (stale info)\nerror: failed to push some refs");

    assert_eq!(error.code, Code::PushLeaseRefused);
}

#[test]
fn a_push_told_to_fetch_first_is_no_lease_refusal() {
    let error = classify("! [rejected] main -> main (fetch first)");

    assert_eq!(error.code, Code::NonFastForward);
}

#[test]
fn a_hook_that_prints_the_words_of_a_refused_lease_refuses_no_lease() {
    let error = classify(
        "remote: error: your push contains stale info, please retry\nremote: error: remote ref updated since checkout\n ! [rejected]        main -> main (fetch first)\nerror: failed to push some refs to 'origin'",
    );

    assert_eq!(error.code, Code::NonFastForward);
}

#[test]
fn a_tag_the_remote_already_has_is_told_as_one() {
    let error = classify(
        "To ../remote.git\n ! [rejected]        v1.0 -> v1.0 (already exists)\nerror: failed to push some refs to '../remote.git'",
    );

    assert_eq!(error.code, Code::TagExists);
}

#[test]
fn a_hook_that_prints_that_a_tag_exists_names_no_existing_tag() {
    let error = classify(
        "remote: note: v1.0 (already exists) on the mirror\nfatal: the remote end hung up unexpectedly\nerror: failed to push some refs to 'origin'",
    );

    assert_eq!(error.code, Code::RemoteError);
}

#[test]
fn a_push_a_hook_declines_is_not_told_as_no_fast_forward() {
    // Verbatim git 2.55 output for a pre-receive decline. It carries "failed to push
    // some refs" like every failed push, and a force push cannot fix a declined hook.
    let error = classify(
        "remote: error: pushing to a protected branch is not allowed\n! [remote rejected] HEAD -> master (pre-receive hook declined)\nerror: failed to push some refs to '/tmp/hookprobe/remote.git'",
    );

    assert_eq!(error.code, Code::PushDeclined);
}

#[test]
fn a_branch_with_no_upstream_is_told_as_one() {
    let error = classify("fatal: The current branch feature has no upstream branch.");

    assert_eq!(error.code, Code::NoUpstream);
}

#[test]
fn a_push_git_knows_no_remote_for_has_no_upstream() {
    let error = classify(
        "fatal: No configured push destination.\n\
         Either specify the URL from the command-line or configure a remote repository using\n\n    \
         git remote add <name> <url>",
    );

    assert_eq!(error.code, Code::NoUpstream);
}

#[test]
fn a_pull_of_a_branch_that_tracks_nothing_has_no_upstream() {
    let error = classify(
        "There is no tracking information for the current branch.\n\
         Please specify which branch you want to rebase against.\n\
         See git-pull(1) for details.",
    );

    assert_eq!(error.code, Code::NoUpstream);
}

#[test]
fn a_push_from_a_detached_head_is_on_no_branch() {
    let error = classify(
        "fatal: You are not currently on a branch.\n\
         To push the history leading to the current (detached HEAD)\n\
         state now, use",
    );

    assert_eq!(error.code, Code::NotOnABranch);
}

#[test]
fn a_pull_into_a_detached_head_is_on_no_branch() {
    let error = classify(
        "You are not currently on a branch.\n\
         Please specify which branch you want to rebase against.",
    );

    assert_eq!(error.code, Code::NotOnABranch);
}

#[test]
fn words_git_is_not_known_for_are_a_remote_error() {
    let error = classify("some random error that doesn't match any pattern");

    assert_eq!(error.code, Code::RemoteError);
}

#[test]
fn words_in_capitals_are_read_the_same() {
    let error = classify("FATAL: AUTHENTICATION FAILED");

    assert_eq!(error.code, Code::AuthFailure);
}

#[test]
fn an_error_below_lines_of_progress_is_found() {
    let stderr = "Counting objects: 100% (3/3), done.\nfatal: Authentication failed for 'https://github.com/user/repo.git'";
    let error = classify(stderr);

    assert_eq!(error.code, Code::AuthFailure);
}

#[test]
fn the_message_is_everything_git_printed() {
    let printed = "Counting objects: 100% (3/3), done.\nfatal: Authentication failed\n";

    let error = classify(printed);

    assert_eq!(error.message, printed);
}

#[test]
fn a_pull_that_allows_only_fast_forwards_is_refused_as_no_fast_forward() {
    let error = classify(
        "hint: Diverging branches can't be fast-forwarded, you need to either:\n\
         hint:\n\
         hint: \tgit merge --no-ff\n\
         hint:\n\
         hint: or:\n\
         hint:\n\
         hint: \tgit rebase\n\
         fatal: Not possible to fast-forward, aborting.",
    );

    assert_eq!(error.code, Code::NotFastForward);
}

mod when_the_remote_does_not_answer {
    use super::*;

    #[test]
    fn a_name_ssh_cannot_resolve_is_unreachable() {
        let error = classify(
            "ssh: Could not resolve hostname github.com: nodename nor servname provided, or not known\n\
             fatal: Could not read from remote repository.\n\n\
             Please make sure you have the correct access rights\n\
             and the repository exists.",
        );

        assert_eq!(error.code, Code::RemoteUnreachable);
    }

    #[test]
    fn a_name_curl_cannot_resolve_is_unreachable() {
        let error = classify(
            "fatal: unable to access 'https://github.com/user/repo.git/': Could not resolve host: github.com",
        );

        assert_eq!(error.code, Code::RemoteUnreachable);
    }

    #[test]
    fn a_connection_ssh_cannot_make_is_unreachable() {
        let error = classify(
            "ssh: connect to host github.com port 22: Connection refused\n\
             fatal: Could not read from remote repository.",
        );

        assert_eq!(error.code, Code::RemoteUnreachable);
    }

    #[test]
    fn a_connection_curl_cannot_make_is_unreachable() {
        let error = classify(
            "fatal: unable to access 'https://github.com/user/repo.git/': Failed to connect to github.com port 443 after 75002 ms: Could not connect to server",
        );

        assert_eq!(error.code, Code::RemoteUnreachable);
    }

    #[test]
    fn a_hook_that_cannot_reach_its_own_server_leaves_the_remote_reachable() {
        let error = classify(
            "remote: Could not resolve host: ci.internal\n\
             fatal: the remote end hung up unexpectedly",
        );

        assert_eq!(error.code, Code::RemoteError);
    }
}

mod when_a_local_hook_fails {
    use super::*;

    #[test]
    fn its_unanswered_server_leaves_the_remote_reachable() {
        let error = classify(
            "curl: (6) Could not resolve host: ci.internal\n\
             error: failed to push some refs to 'origin'",
        );

        assert_eq!(error.code, Code::RemoteError);
    }
}

mod when_the_remote_holds_no_such_repository {
    use super::*;

    #[test]
    fn a_folder_that_is_no_repository_is_not_found() {
        let error = classify(
            "fatal: 'nosuch' does not appear to be a git repository\n\
             fatal: Could not read from remote repository.\n\n\
             Please make sure you have the correct access rights\n\
             and the repository exists.",
        );

        assert_eq!(error.code, Code::RemoteNotFound);
    }

    #[test]
    fn a_repository_github_hides_over_https_is_not_found() {
        let error = classify(
            "remote: Repository not found.\n\
             fatal: repository 'https://github.com/user/gone.git/' not found",
        );

        assert_eq!(error.code, Code::RemoteNotFound);
    }

    #[test]
    fn a_repository_github_hides_over_ssh_is_not_found() {
        let error = classify(
            "ERROR: Repository not found.\n\
             fatal: Could not read from remote repository.",
        );

        assert_eq!(error.code, Code::RemoteNotFound);
    }
}
