//! The agent guide: the watch-and-reply procedure `trunk review guide` prints
//! for a coding agent the user starts in a repository.

use crate::doc::{
    COMMIT_OVERRIDE, FRESHNESS_RULE, GIT_READ_RULE, GIT_WRITE_BAN, PROVENANCE_RULE,
    UNCOMMITTED_DIFF, WATCH_STALE_DELAY, shell_word,
};
use std::fmt::Write;
use std::path::Path;

/// The guide, with every command spelled through `cli_binary`, the binary that
/// printed it or the `AppImage` file holding it, so the agent reaches that
/// binary's store and never a different `trunk` on its `PATH`.
#[must_use]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub fn render(cli_binary: &Path) -> String {
    let exe = shell_word(cli_binary);
    let mut out = String::new();

    let _ = writeln!(out, "# Answering Trunk reviews");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "A person reviews this repository's changes in Trunk, a Git client, and sends you comments on them. Follow this procedure to answer each comment as it arrives, and keep following it until the person tells you to stop. Run every command below from the repository root."
    );
    let _ = writeln!(out);

    let _ = writeln!(out, "## Start watching");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "Start `{exe} review watch --json` as a background task your harness tracks, and read its output as it arrives. Never detach it with `&` inside a subshell, `nohup` or `setsid`, because your session can end without giving you a turn, and then the harness stops only the tasks it tracks. If your harness can stream a background process's output to you, use that. Otherwise redirect its output and its errors to a new file outside the repository, such as one `mktemp` creates, because a file inside the repository shows in the reviewer's diff and a fixed name can be another agent's log. Read that file from its first line, and again whenever you wait for work, so nothing written before you began following it is missed. Read every line unfiltered, whichever way you receive them, because a filter such as `grep -v` between the watch and you can hold back the newest line until another arrives, and a lone comment would then wait for some unrelated change. The first line is `# watching <path>`, which is not JSON and means the watch is ready. Every later line is one JSON event. If the watch exits, read its last lines for the reason, start it again, and catch up again as the next section says, because a comment sent while no watch ran arrives as no event. When you follow a file, check that the watch is still running by the process id you started, because `tail -f` keeps running after the watch dies. When you stop following this procedure, stop the watch you started, so it does not outlive your session."
    );
    let _ = writeln!(out);

    let _ = writeln!(out, "## Catch up on waiting comments");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "The watch reports only changes made after it started, so once it is ready, look for comments that were already waiting. Run `{exe} review list` to see the reviews you can read, and for each one run `{exe} review threads <review-id> --json`. Take each thread whose `state` is `open` or `addressed` through Answer one comment."
    );
    let _ = writeln!(out);

    let _ = writeln!(out, "## Events that ask for an answer");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "Take a thread through Answer one comment when one of these events names it:"
    );
    let _ = writeln!(out);
    let _ = writeln!(out, "- `thread_added`, a new comment.");
    let _ = writeln!(
        out,
        "- `thread_edited`, the reviewer changed a comment's text."
    );
    let _ = writeln!(
        out,
        "- `thread_state_changed` with `to` set to `open`, the reviewer reopened a comment you claimed as addressed, so your answer did not settle it."
    );
    let _ = writeln!(
        out,
        "- `reply_added` with `channel` set to `human`, the reviewer replied in the thread."
    );
    let _ = writeln!(
        out,
        "- `reply_edited`, the reviewer changed a reply's text."
    );
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "A `reply_added` with `channel` set to `agent` is your own reply coming back, and answering it starts a loop. When the reviewer brings back a review they put away, `review_added` arrives followed by its old comments and replies as `thread_added` and `reply_added`, and Answer one comment leaves each one you already answered. Every other event needs no answer."
    );
    let _ = writeln!(out);

    let _ = writeln!(out, "## Answer one comment");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "Read the thread with `{exe} review thread <thread-id> --json`. It holds the comment, where it points, the excerpt of the code it was written against, and the replies so far. If its `last_action` is `agent`, your answer or claim is still the latest thing on the thread and the reviewer has not acted since, so leave it. That is how a comment the catch-up already answered, or a replayed one, gets one answer and not two. Judge whether to leave it from that field, never from the order of the replies or of the events, because a reopen or an edit adds no reply."
    );
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "{FRESHNESS_RULE} In `--json` output the marker is the `stale` field, the same last computation as `(stale)`. {WATCH_STALE_DELAY}"
    );
    let _ = writeln!(out);
    let _ = writeln!(out, "{PROVENANCE_RULE}");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "If the comment asks a question or you disagree with it, answer with `{exe} review reply <thread-id> --stdin`, passing the answer on standard input. If it asks for a change, make the change in the working tree, reply saying what you changed, and then, if `allowed_transitions` in its `--json` output includes `addressed`, claim the comment with `{exe} review address <thread-id>`. If you cannot act on it, reply saying what stopped you. If the thread is `open`, its last reply is yours, and its `last_action` is `human`, the reviewer acted after your reply without writing a new one, by reopening a comment you claimed or by editing the comment. Read the comment again. If it now asks for something you have not done or answered, do it or answer it. Otherwise the reviewer is not satisfied but has not said why, so reply asking what is still missing, and do not claim it as addressed again until the reviewer answers and you have changed what they ask for, because a claim with no change undoes their reopen. Ask the reviewer anything you need to know in a reply on the thread, because the reviewer works in Trunk and may never see your terminal."
    );
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "Leave your changes uncommitted. {UNCOMMITTED_DIFF} Delete any file your build or checks created that your change does not need, such as a bytecode cache, because it shows in that diff. {GIT_WRITE_BAN} {COMMIT_OVERRIDE} {GIT_READ_RULE}"
    );

    out
}

#[cfg(test)]
mod tests;
