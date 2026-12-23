use super::*;

const BIN: &str = "/Applications/Trunk.app/Contents/MacOS/trunk";

fn guide() -> String {
    render(Path::new(BIN))
}

#[test]
fn spells_every_command_through_the_binary_that_printed_it() {
    let guide = guide();

    let missing: Vec<&str> = [
        "review watch --json",
        "review list",
        "review threads <review-id> --json",
        "review thread <thread-id> --json",
        "review reply <thread-id> --stdin",
        "review address <thread-id>",
    ]
    .into_iter()
    .filter(|command| !guide.contains(&format!("{BIN} {command}")))
    .collect();

    assert_eq!(missing, Vec::<&str>::new(), "{guide}");
}

#[test]
fn says_the_readiness_line_is_not_json() {
    assert!(guide().contains("`# watching <path>`, which is not JSON"));
}

#[test]
fn sweeps_for_comments_sent_before_the_watch_started() {
    assert!(
        guide().contains("reports only changes made after it started"),
        "a comment sent before the agent started never arrives as an event"
    );
}

#[test]
fn names_each_event_that_asks_for_an_answer() {
    let guide = guide();

    let missing: Vec<&str> = [
        "`thread_added`",
        "`thread_edited`",
        "`thread_state_changed` with `to` set to `open`",
        "`reply_added` with `channel` set to `human`",
        "`reply_edited`",
    ]
    .into_iter()
    .filter(|event| !guide.contains(event))
    .collect();

    assert_eq!(missing, Vec::<&str>::new(), "{guide}");
}

#[test]
fn ignores_the_agents_own_replies_coming_back() {
    assert!(
        guide().contains("`reply_added` with `channel` set to `agent` is your own reply"),
        "answering its own reply loops the agent"
    );
}

#[test]
fn leaves_a_thread_whose_last_action_is_the_agents() {
    assert!(
        guide().contains("If its `last_action` is `agent`"),
        "an answered question stays open, so a restarted agent would answer it again"
    );
}

#[test]
fn the_catch_up_reads_addressed_threads_too() {
    assert!(
        guide().contains("whose `state` is `open` or `addressed`"),
        "a reviewer can reply on an addressed thread without reopening it"
    );
}

#[test]
fn keeps_the_watch_log_out_of_the_repository() {
    assert!(
        guide().contains("to a new file outside the repository"),
        "a log in the working tree shows in the reviewer's diff"
    );
}

#[test]
fn reads_the_watch_unfiltered_from_its_first_line() {
    let guide = guide();
    assert!(
        guide.contains("Read every line unfiltered"),
        "Claude Code's `grep -v` holds the newest line, so a lone comment waits for an unrelated write"
    );
    assert!(
        guide.contains("from its first line"),
        "an event written before the agent follows the file is otherwise lost"
    );
}

#[test]
fn asks_the_reviewer_in_the_thread_and_cleans_build_output() {
    let guide = guide();
    assert!(guide.contains("in a reply on the thread"));
    assert!(guide.contains("Delete any file your build or checks created"));
}

#[test]
fn notices_a_dead_watch_and_stops_its_own_on_leaving() {
    let guide = guide();
    assert!(
        guide.contains("by the process id you started"),
        "a `tail -f` on the log never ends when the watch dies"
    );
    assert!(
        guide.contains("stop the watch you started"),
        "a detached watch otherwise runs on after the agent exits"
    );
}

#[test]
fn keeps_the_watch_a_task_the_harness_stops() {
    let guide = guide();
    assert!(
        guide.contains("as a background task your harness tracks"),
        "a session can end with no turn for the agent, and the harness stops only what it tracks"
    );
    assert!(
        guide.contains("Never detach it with `&` inside a subshell, `nohup` or `setsid`"),
        "an observed agent detached the watch that way and it outlived `/exit`"
    );
}

#[test]
fn restarts_a_watch_that_exits_and_catches_up() {
    assert!(
        guide().contains("If the watch exits"),
        "a newer Trunk migrating the store ends the watch, and nothing else re-arms it"
    );
}

#[test]
fn claims_addressed_only_where_the_thread_allows_it() {
    assert!(
        guide().contains("if `allowed_transitions` in its `--json` output includes `addressed`"),
        "address on a done, dismissed or addressed thread fails with illegal_transition"
    );
}

#[test]
fn waits_for_the_reviewer_after_a_reopen_without_a_comment() {
    let guide = guide();
    assert!(
        guide.contains(
            "If the thread is `open`, its last reply is yours, and its `last_action` is `human`"
        ),
        "thread --json holds no claim, so a restarted agent sees a reopen only through these fields"
    );
    assert!(
            guide.contains("do not claim it as addressed again until the reviewer answers and you have changed what they ask for"),
            "a second claim with no change undoes the reviewer's reopen"
        );
}

#[test]
fn carries_the_review_docs_git_rules() {
    let guide = guide();

    let missing: Vec<&str> = [
        GIT_WRITE_BAN,
        COMMIT_OVERRIDE,
        UNCOMMITTED_DIFF,
        GIT_READ_RULE,
    ]
    .into_iter()
    .filter(|rule| !guide.contains(rule))
    .collect();

    assert_eq!(missing, Vec::<&str>::new(), "{guide}");
}

#[test]
fn quotes_a_binary_path_holding_a_space() {
    let guide = render(Path::new("/Users/a/My Tools/trunk"));

    assert!(
        guide.contains("'/Users/a/My Tools/trunk' review watch --json"),
        "unquoted, the shell runs /Users/a/My; got: {guide}"
    );
}

#[test]
fn carries_the_review_docs_freshness_rule() {
    assert!(guide().contains(FRESHNESS_RULE));
}

#[test]
fn carries_the_review_docs_watch_delay() {
    assert!(guide().contains(WATCH_STALE_DELAY));
}

#[test]
fn carries_the_review_docs_provenance_rule() {
    assert!(guide().contains(PROVENANCE_RULE));
}

#[test]
fn fills_in_every_name_in_the_template() {
    let guide = guide();

    assert!(!guide.contains(['{', '}']), "a name is left in: {guide}");
}
