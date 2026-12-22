use std::sync::{Arc, Mutex};

use super::*;

#[test]
fn gits_bookkeeping_emits_no_repository_change() {
    let app = tauri::test::mock_builder()
        .manage(crate::activity::ActivityState::default())
        .manage(crate::state::CommitCache::new(
            crate::state::GraphCache::default(),
        ))
        .manage(crate::state::RunningOp(Mutex::new(
            crate::state::RemoteOps::default(),
        )))
        .manage(crate::state::RefVisibilityState::default())
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let events = Arc::new(Mutex::new(Vec::new()));
    let observed = Arc::clone(&events);
    tauri::Listener::listen(app.handle(), "repo-changed", move |event| {
        observed.lock().unwrap().push(event.payload().to_owned());
    });
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let git = GitDirs::of(&git2::Repository::init(&root).unwrap()).unwrap();
    let bookkeeping = Paths::of(
        [
            "FETCH_HEAD",
            "ORIG_HEAD",
            "objects/aa/pack",
            "logs/refs/remotes/origin/main",
            "refs/remotes/origin/main.lock",
            "worktrees/other/index",
        ]
        .map(|path| git.common().join(path)),
    )
    .unwrap();

    let routed = ChangeRouter::new(
        &root,
        Some(git),
        app.handle().clone(),
        RefReconciliations::default(),
    )
    .route(Changes::Paths(bookkeeping));

    assert!(matches!(routed, Routed::Nothing));
    assert!(events.lock().unwrap().is_empty());
}
