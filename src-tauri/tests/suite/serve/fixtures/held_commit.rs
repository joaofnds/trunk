use serde_json::json;

use crate::common::context::TestContext;
use crate::common::hooks::PausedHook;
use crate::common::serve::server::Server;
use crate::common::serve::viewer::Viewer;
use crate::serve::fixtures::server::harness;

/// A server that was asked for a commit a `pre-commit` hook is now holding.
pub(crate) struct HeldCommit {
    pub hook: PausedHook,
    pub server: Server,
    pub viewer: Viewer,
    pub commit: u64,
}

pub(crate) fn hold_a_commit(repository: &TestContext) -> HeldCommit {
    let (server, mut viewer) = harness().serve();
    let (hook, commit) = commit_held_by_a_hook(&mut viewer, repository);

    HeldCommit {
        hook,
        server,
        viewer,
        commit,
    }
}

/// Ask `viewer` for a commit in `repository` that a `pre-commit` hook holds until it
/// is let go, and return the hook and the commit's request.
pub(crate) fn commit_held_by_a_hook(
    viewer: &mut Viewer,
    repository: &TestContext,
) -> (PausedHook, u64) {
    let hook = PausedHook::install(repository, "pre-commit");
    std::fs::write(repository.repo_path().join("staged.txt"), "staged").unwrap();
    viewer.call("open_repo", json!({ "path": repository.path() }));
    viewer.call(
        "stage_file",
        json!({ "path": repository.path(), "filePath": "staged.txt" }),
    );

    let commit = viewer.send(
        "create_commit",
        json!({ "path": repository.path(), "subject": "held by a hook" }),
    );
    hook.wait_until_started();

    (hook, commit)
}
