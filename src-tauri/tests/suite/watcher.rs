mod ignored_artifacts;
mod published_graphs;
mod watches;

use std::path::Path;

use trunk_git::status::{Entries, dirty_status_options};
use trunk_git::test_repo::{DEADLINE, by, commit_index};
use trunk_lib::repo_changed::RepoChanged;

use crate::common::changed_files::files_in;
use crate::common::context::TestContext;
use ignored_artifacts::repo_with_an_ignored_artifact;
use published_graphs::{capture_graph, graph_was_invalidated};
use watches::{await_event_naming, deliver, named, repo_changed_events, watch_live, watching};

#[test]
fn watcher_names_the_repository_for_rapid_nested_writes() {
    let host = watching();
    let app = host.app();
    let handle = app.handle().clone();
    let events = repo_changed_events(&handle);
    let dir = tempfile::tempdir().unwrap();
    git2::Repository::init(dir.path()).unwrap();
    let nested_dir = dir.path().join("nested");
    std::fs::create_dir(&nested_dir).unwrap();
    watch_live(&events, dir.path(), handle);

    for index in 0..5 {
        std::fs::write(
            nested_dir.join(format!("rapid-{index}.txt")),
            format!("content {index}"),
        )
        .unwrap();
    }
    let payload = events
        .recv_timeout(DEADLINE)
        .expect("repo-changed should fire once the debounce window closes");
    let emitted: RepoChanged = serde_json::from_str(&payload).unwrap();

    assert_eq!(emitted.repo, named(dir.path()));
}

#[test]
fn watcher_names_the_written_file_relative_to_the_repository() {
    let host = watching();
    let app = host.app();
    let handle = app.handle().clone();
    let events = repo_changed_events(&handle);
    let dir = tempfile::tempdir().unwrap();
    git2::Repository::init(dir.path()).unwrap();
    let nested_dir = dir.path().join("nested");
    std::fs::create_dir(&nested_dir).unwrap();
    watch_live(&events, dir.path(), handle);

    std::fs::write(nested_dir.join("only.txt"), "content").unwrap();
    let emitted = await_event_naming(&events, "nested/only.txt");

    assert_eq!(emitted.repo, named(dir.path()));
}

#[test]
fn a_moved_head_emits_a_repository_change_where_the_worktree_ignores_its_git_directory() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    git2::Repository::init_opts(
        root.join("meta"),
        git2::RepositoryInitOptions::new()
            .no_dotgit_dir(true)
            .workdir_path(&root),
    )
    .unwrap();
    std::fs::write(root.join(".gitignore"), "meta/\n").unwrap();
    let host = watching();
    let app = host.app();
    let events = repo_changed_events(app.handle());

    deliver(app, &root, ["meta/HEAD"]);

    let emitted: RepoChanged = serde_json::from_str(&events.try_recv().unwrap()).unwrap();
    assert_eq!(files_in(&emitted), ["meta/HEAD"]);
}

#[test]
fn a_write_to_the_index_emits_a_repository_change_naming_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    git2::Repository::init(&root).unwrap();
    let host = watching();
    let app = host.app();
    let events = repo_changed_events(app.handle());

    deliver(app, &root, [".git/index"]);

    let emitted: RepoChanged = serde_json::from_str(&events.try_recv().unwrap()).unwrap();
    assert_eq!(files_in(&emitted), [".git/index"]);
}

#[test]
fn ignored_untracked_writes_emit_no_repository_change() {
    let context = repo_with_an_ignored_artifact();
    let host = watching();
    let app = host.app();
    let events = repo_changed_events(app.handle());
    capture_graph(app, context.repo_path());

    deliver(app, context.repo_path(), ["artifacts/probe.txt"]);

    assert_eq!(events.try_iter().count(), 0);
    assert!(!graph_was_invalidated(app, context.repo_path()));
}

#[test]
fn an_unreadable_index_reports_ignored_writes_and_invalidates_the_capture() {
    let context = repo_with_an_ignored_artifact();
    let host = watching();
    let app = host.app();
    let events = repo_changed_events(app.handle());
    capture_graph(app, context.repo_path());
    let index = context.repo().path().join("index");
    let readable = std::fs::read(&index).unwrap();
    std::fs::write(&index, "unreadable index").unwrap();

    deliver(app, context.repo_path(), ["artifacts/probe.txt"]);

    std::fs::write(index, readable).unwrap();
    let emitted: RepoChanged = serde_json::from_str(&events.try_recv().unwrap()).unwrap();
    assert_eq!(files_in(&emitted), ["artifacts/probe.txt"]);
    assert!(graph_was_invalidated(app, context.repo_path()));
}

#[test]
fn ignored_batch_preserves_tracked_paths_and_directory_notifications() {
    let context = TestContext::builder()
        .with_file("artifacts/tracked.txt", "tracked")
        .with_commit("initial")
        .build();
    let repo = context.repo();
    std::fs::write(context.repo_path().join(".gitignore"), "artifacts/\n").unwrap();
    std::fs::write(
        context.repo_path().join("artifacts/untracked.txt"),
        "ignored",
    )
    .unwrap();
    assert!(repo.is_path_ignored("artifacts/tracked.txt").unwrap());
    let host = watching();
    let app = host.app();
    let events = repo_changed_events(app.handle());

    deliver(
        app,
        context.repo_path(),
        [
            "artifacts/tracked.txt",
            "artifacts/untracked.txt",
            "artifacts",
        ],
    );

    let emitted: RepoChanged = serde_json::from_str(&events.try_recv().unwrap()).unwrap();
    assert_eq!(files_in(&emitted), ["artifacts", "artifacts/tracked.txt"]);
}

#[test]
fn ignored_conflict_paths_and_ignore_rules_remain_observable() {
    let context = TestContext::builder()
        .with_file("artifacts/conflict.txt", "tracked")
        .with_commit("initial")
        .build();
    let repo = context.repo();
    let mut index = repo.index().unwrap();
    let mut conflicted = index
        .get_path(Path::new("artifacts/conflict.txt"), 0)
        .unwrap();
    index
        .remove_path(Path::new("artifacts/conflict.txt"))
        .unwrap();
    conflicted.flags |= 1 << 12;
    index.add(&conflicted).unwrap();
    index.write().unwrap();
    std::fs::write(context.repo_path().join(".gitignore"), "artifacts/\n").unwrap();
    std::fs::write(context.repo_path().join("artifacts/.gitignore"), "*.log\n").unwrap();
    let host = watching();
    let app = host.app();
    let events = repo_changed_events(app.handle());

    deliver(
        app,
        context.repo_path(),
        ["artifacts/conflict.txt", "artifacts/.gitignore"],
    );

    let emitted: RepoChanged = serde_json::from_str(&events.try_recv().unwrap()).unwrap();
    assert_eq!(
        files_in(&emitted),
        ["artifacts/.gitignore", "artifacts/conflict.txt"]
    );
}

#[test]
fn ignored_submodule_children_still_report_parent_dirtiness() {
    let child = TestContext::builder()
        .with_file("src/a.rs", "original")
        .with_commit("initial")
        .build();
    let parent = TestContext::new_empty();
    let repo = parent.repo();
    let mut submodule = repo
        .submodule(child.path().as_str(), Path::new("vendor/lib"), true)
        .unwrap();
    let nested = submodule.clone(None).unwrap();
    submodule.add_finalize().unwrap();
    commit_index(&repo, &by("Mia", 1_000), "submodule");
    std::fs::write(parent.repo_path().join(".gitignore"), "vendor/\n").unwrap();
    std::fs::write(nested.workdir().unwrap().join("src/a.rs"), "modified").unwrap();
    let entries = Entries::read(&repo, &mut dirty_status_options()).unwrap();
    assert!(
        entries
            .iter()
            .any(|entry| entry.path_bytes() == b"vendor/lib"
                && entry.status().contains(git2::Status::WT_MODIFIED))
    );
    assert!(repo.is_path_ignored("vendor/lib/src/a.rs").unwrap());
    let host = watching();
    let app = host.app();
    let events = repo_changed_events(app.handle());

    deliver(app, parent.repo_path(), ["vendor/lib/src/a.rs"]);

    let emitted: RepoChanged = serde_json::from_str(&events.try_recv().unwrap()).unwrap();
    assert_eq!(files_in(&emitted), ["vendor/lib/src/a.rs"]);
}
