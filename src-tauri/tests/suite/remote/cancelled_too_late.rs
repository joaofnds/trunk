use trunk_git::error::Code;
use trunk_lib::remote::PullStrategy;

use crate::remote::fixtures::divergence::{
    diverged_on_file_txt, pushed, upstream_changes_file_txt,
};
use crate::remote::fixtures::remote::{bare_remote, remote_tip, track_upstream};
use crate::remote::fixtures::repo::{read, repo_on_main, write};
use crate::remote::fixtures::script_barrier::ScriptBarrier;
use crate::remote::fixtures::stops::a_merge_stopped_at;

#[test]
fn push_that_landed_succeeds() {
    let ctx = repo_on_main();
    track_upstream(&ctx, "origin", "main");
    let barrier = ScriptBarrier::new();
    barrier.write_script(&ctx.repo_path().join(".git/hooks/pre-push"), "");

    ctx.remote()
        .push_cancelled_too_late(barrier.wait_started(), || {
            barrier.release();
        })
        .unwrap();

    assert_eq!(
        remote_tip(&bare_remote(&ctx, "origin"), "main").to_string(),
        ctx.resolve_ref("main").unwrap()
    );
}

#[test]
fn pull_that_finished_succeeds() {
    let ctx = pushed("false");
    upstream_changes_file_txt(&ctx);
    let barrier = ScriptBarrier::new();
    barrier.hold_the_fetch(&ctx);

    ctx.remote()
        .pull_cancelled_too_late(PullStrategy::FfOnly, barrier.wait_started(), || {
            barrier.release();
        })
        .unwrap();

    assert_eq!(read(&ctx, "file.txt"), "remote content");
}

#[test]
fn pull_that_finished_reports_the_conflict_its_autostash_made() {
    let ctx = pushed("true");
    upstream_changes_file_txt(&ctx);
    write(&ctx, "file.txt", "local content");
    let barrier = ScriptBarrier::new();
    barrier.hold_the_fetch(&ctx);

    let err = ctx
        .remote()
        .pull_cancelled_too_late(PullStrategy::Rebase, barrier.wait_started(), || {
            barrier.release();
        })
        .unwrap_err();

    assert_eq!(err.code, Code::AutostashConflict);
}

#[test]
fn pull_that_stopped_on_a_conflict_names_it() {
    let ctx = diverged_on_file_txt("false");
    let barrier = ScriptBarrier::new();
    barrier.hold_the_fetch(&ctx);

    let pulled = ctx
        .remote()
        .pull_cancelled_too_late(PullStrategy::Ff, barrier.wait_started(), || {
            barrier.release();
        })
        .unwrap();

    assert_eq!(pulled.outcome, a_merge_stopped_at(&ctx, "origin/main"));
}
