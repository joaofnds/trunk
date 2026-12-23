use trunk_git::error::Code;
use trunk_lib::remote::PullStrategy;

use crate::remote::fixtures::divergence::diverged_on_file_txt;
use crate::remote::fixtures::repo::{read, set_config, write};
use crate::remote::fixtures::safety_copy::{COPY, blob_at, pull_safety_copy_tree, stash_names};
use crate::remote::fixtures::script_barrier::ScriptBarrier;

#[cfg(unix)]
#[test]
fn pull_cancelled_during_its_fetch_leaves_the_stash_list_and_the_tree_as_they_were() {
    let ctx = diverged_on_file_txt("true");
    write(&ctx, "notes.txt", "uncommitted notes");
    let barrier = ScriptBarrier::new();
    let upload_pack = barrier.dir.path().join("upload-pack");
    barrier.write_script(&upload_pack, "exec git-upload-pack \"$@\"\n");
    set_config(
        &ctx,
        &[(
            "remote.origin.uploadpack",
            &upload_pack.display().to_string(),
        )],
    );

    let err = ctx
        .remote()
        .pull_cancelled_once(Some(PullStrategy::Rebase), barrier.wait_started())
        .unwrap_err();

    assert_eq!(err.code, Code::Cancelled);
    assert_eq!(err.pull_safety_copy, None);
    assert_eq!(stash_names(&ctx), Vec::<String>::new());
    assert_eq!(read(&ctx, "notes.txt"), "uncommitted notes");
}

#[cfg(unix)]
#[test]
fn pull_cancelled_after_git_took_its_autostash_keeps_the_copy() {
    let ctx = diverged_on_file_txt("true");
    write(&ctx, "notes.txt", "uncommitted notes");
    let barrier = ScriptBarrier::new();
    barrier.write_script(&ctx.repo_path().join(".git/hooks/pre-rebase"), "");

    let err = ctx
        .remote()
        .pull_cancelled_once(Some(PullStrategy::Rebase), barrier.wait_started())
        .unwrap_err();

    assert_eq!(err.code, Code::Cancelled);
    assert_eq!(err.pull_safety_copy.as_deref(), COPY);
    let rebase_dir: Vec<_> = std::fs::read_dir(ctx.repo_path().join(".git/rebase-merge"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(rebase_dir, ["autostash"]);
    let copy = pull_safety_copy_tree(&ctx).expect("the cancelled pull keeps the copy");
    assert_eq!(blob_at(&ctx, copy, "notes.txt"), "uncommitted notes");
}
