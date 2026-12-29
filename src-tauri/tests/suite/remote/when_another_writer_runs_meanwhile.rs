use std::sync::mpsc;

use trunk_git::error::Code;

use crate::remote::fixtures::divergence::{pushed, upstream_changes_file_txt};
use crate::remote::fixtures::repo::read;
use crate::remote::fixtures::safety_copy::stash_names;
use crate::remote::fixtures::script_barrier::ScriptBarrier;

#[test]
fn pull_waiting_for_the_other_writer_leaves_only_its_file_staged() {
    let context = pushed("true");
    upstream_changes_file_txt(&context);

    context
        .act_while_another_writer_stages("a.txt", || context.remote().pull(None))
        .expect("pull failed");

    assert_eq!(read(&context, "file.txt"), "remote content");
    assert_eq!(context.paths_staged_over_head(), ["a.txt"]);
}

#[cfg(unix)]
#[test]
fn a_stage_started_while_the_pull_fetches_waits_for_the_pull() {
    let context = pushed("true");
    upstream_changes_file_txt(&context);
    let barrier = ScriptBarrier::new();
    let upload_pack = barrier.dir.path().join("upload-pack");
    barrier.write_script(&upload_pack, "exec git-upload-pack \"$@\"\n");
    context.set_config(&[(
        "remote.origin.uploadpack",
        &upload_pack.display().to_string(),
    )]);
    context.write("a.txt", "a");
    let (stage_waits_or_ends, first) = mpsc::channel();
    let waits = stage_waits_or_ends.clone();
    trunk_git::write_gate::on_next_wait(&context.repo(), move || {
        let _ = waits.send("waited");
    });

    let (pulled, staged) = std::thread::scope(|scope| {
        let pull = scope.spawn(|| context.remote().pull(None));
        barrier.wait_started()();
        let stage = scope.spawn(|| {
            let staged = context.stage_file("a.txt");
            let _ = stage_waits_or_ends.send("ended");

            staged
        });
        let stage_first = first.recv().unwrap();
        barrier.release();
        assert_eq!(stage_first, "waited", "the stage ran while git pulled");

        (pull.join().unwrap(), stage.join().unwrap())
    });

    pulled.expect("pull failed");
    staged.expect("stage_file failed");
    assert_eq!(read(&context, "file.txt"), "remote content");
    assert_eq!(context.paths_staged_over_head(), ["a.txt"]);
}

/// Without the cancel reaching the wait, the pull waits for a writer that frees the
/// gate only once the pull returns, so the test fails by never ending.
#[test]
fn pull_cancelled_while_it_waits_for_its_turn_runs_no_git() {
    let context = pushed("true");
    upstream_changes_file_txt(&context);
    context.write("notes.txt", "uncommitted notes");
    let (holding_sender, holding) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    let (queued_sender, queued) = mpsc::channel();

    let pulled = std::thread::scope(|scope| {
        let location = context.repo_path().to_path_buf();
        scope.spawn(move || {
            let repo = git2::Repository::open(location).unwrap();
            trunk_git::write_gate::hold(&repo, |_| {
                holding_sender.send(()).unwrap();
                let _ = released.recv();

                Ok(())
            })
            .unwrap();
        });
        holding.recv().unwrap();
        trunk_git::write_gate::on_next_wait(&context.repo(), move || {
            let _ = queued_sender.send(());
        });
        let pulled = context
            .remote()
            .pull_cancelled_once(None, move || queued.recv().unwrap());
        drop(release);

        pulled
    });

    assert_eq!(pulled.unwrap_err().code, Code::Cancelled);
    assert_eq!(read(&context, "file.txt"), "base");
    assert_eq!(stash_names(&context), Vec::<String>::new());
    assert_eq!(read(&context, "notes.txt"), "uncommitted notes");
}

#[test]
fn pull_settles_its_safety_copy_before_the_next_writer_runs() {
    let context = pushed("true");
    upstream_changes_file_txt(&context);
    context.write("notes.txt", "uncommitted notes");
    let location = context.repo_path().to_path_buf();
    let (stashes_sender, stashes_at_release) = mpsc::channel();
    trunk_git::write_gate::on_next_release(&context.repo(), move || {
        let repo = git2::Repository::open(location).unwrap();
        let _ = stashes_sender.send(trunk_git::stash::list(&repo).unwrap());
    });

    context.remote().pull(None).unwrap();

    assert_eq!(stashes_at_release.recv().unwrap(), []);
    assert_eq!(read(&context, "notes.txt"), "uncommitted notes");
}
