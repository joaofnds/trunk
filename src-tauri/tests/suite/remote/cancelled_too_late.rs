use trunk_git::error::Code;
use trunk_lib::remote::PullStrategy;

use crate::remote::fixtures::divergence::{
    diverged_on_file_txt, pushed, upstream_changes_file_txt,
};
use crate::remote::fixtures::remote::{bare_remote, remote_tip, track_upstream};
use crate::remote::fixtures::repo::{read, repo_on_main};
use crate::remote::fixtures::script_barrier::ScriptBarrier;
use crate::remote::fixtures::stops::a_merge_stopped_at;

#[test]
fn push_that_landed_succeeds() {
    let context = repo_on_main();
    track_upstream(&context, "origin", "main");
    let barrier = ScriptBarrier::new();
    barrier.write_script(&context.repo_path().join(".git/hooks/pre-push"), "");

    context
        .remote()
        .push_cancelled_too_late(barrier.wait_started(), || {
            barrier.release();
        })
        .unwrap();

    assert_eq!(
        remote_tip(&bare_remote(&context, "origin"), "main").to_string(),
        context.resolve_ref("main").unwrap()
    );
}

#[test]
fn pull_that_finished_succeeds() {
    let context = pushed("false");
    upstream_changes_file_txt(&context);
    let barrier = ScriptBarrier::new();
    barrier.hold_the_fetch(&context);

    context
        .remote()
        .pull_cancelled_too_late(PullStrategy::FfOnly, barrier.wait_started(), || {
            barrier.release();
        })
        .unwrap();

    assert_eq!(read(&context, "file.txt"), "remote content");
}

#[test]
fn pull_that_finished_reports_the_conflict_its_autostash_made() {
    let context = pushed("true");
    upstream_changes_file_txt(&context);
    context.write("file.txt", "local content");
    let barrier = ScriptBarrier::new();
    barrier.hold_the_fetch(&context);

    let error = context
        .remote()
        .pull_cancelled_too_late(PullStrategy::Rebase, barrier.wait_started(), || {
            barrier.release();
        })
        .unwrap_err();

    assert_eq!(error.code, Code::AutostashConflict);
}

#[test]
fn pull_that_stopped_on_a_conflict_names_it() {
    let context = diverged_on_file_txt("false");
    let barrier = ScriptBarrier::new();
    barrier.hold_the_fetch(&context);

    let pulled = context
        .remote()
        .pull_cancelled_too_late(PullStrategy::Ff, barrier.wait_started(), || {
            barrier.release();
        })
        .unwrap();

    assert_eq!(pulled.outcome, a_merge_stopped_at(&context, "origin/main"));
}
