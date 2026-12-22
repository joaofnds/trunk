//! Integration tests: the real Trunk application, built on `tauri::test::MockRuntime`
//! and driven through the IPC boundary rather than through the `_inner` seams.

mod common;

use common::application::{ApplicationHarness, invoke};
use common::context::TestContext;
use serde_json::{Value, json};
use tauri::{App, Listener, Manager};
use trunk_lib::headless::{self, Caller, Headless};
use trunk_lib::state::{CommitCache, RepoState};
use trunk_lib::watcher::WatcherState;

struct CloseRepoOnDrop<'a> {
    caller: &'a Caller,
    path: &'a str,
}

impl Drop for CloseRepoOnDrop<'_> {
    fn drop(&mut self) {
        let _ = invoke(self.caller, "close_repo", json!({ "path": self.path }));
    }
}

fn boot(watcher: WatcherState) -> Headless {
    ApplicationHarness::setup(env!("CARGO_BIN_EXE_trunk"))
        .with_watcher(watcher)
        .boot()
}

#[test]
fn a_manual_installation_checks_the_injected_release_through_real_ipc() {
    let releases = trunk_lib::ReleaseSource::new(|| async {
        Ok(
            br#"{"tag_name":"v999.0.0","draft":false,"prerelease":false,"body":"A new release"}"#
                .to_vec(),
        )
    });
    let host = ApplicationHarness::setup(env!("CARGO_BIN_EXE_trunk"))
        .with_releases(releases)
        .boot();
    let caller = host.caller();

    let checked = invoke(caller, "updates_check", json!({})).unwrap();

    assert_eq!(checked["phase"], "available");
    assert_eq!(checked["version"], "999.0.0");
    assert_eq!(checked["notes"], "A new release");
    assert_eq!(checked["eligible"], false);
    assert_eq!(
        invoke(caller, "updates_status", json!({})).unwrap(),
        checked
    );
}

#[test]
fn the_real_handler_list_registers_on_a_mock_runtime() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let host = boot(WatcherState::disabled());
    let (app, caller) = (host.app(), host.caller());

    let response = invoke(caller, "open_repo", json!({ "path": ctx.path() }));

    assert_eq!(response, Ok(Value::Null));
    assert!(
        app.state::<RepoState>()
            .0
            .lock()
            .unwrap()
            .is_open(ctx.path()),
        "open_repo should register the repository in RepoState"
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn an_unchanged_background_fetch_preserves_the_cached_capture() {
    let source = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let remote_dir = tempfile::tempdir().unwrap();
    git2::Repository::init_bare(remote_dir.path()).unwrap();
    source
        .repo()
        .remote_anonymous(remote_dir.path().to_str().unwrap())
        .unwrap()
        .push(&["refs/heads/main:refs/heads/main"], None)
        .unwrap();
    let clone_dir = tempfile::tempdir().unwrap();
    git2::Repository::clone(remote_dir.path().to_str().unwrap(), clone_dir.path()).unwrap();
    let path = clone_dir.path().to_str().unwrap();
    let host = boot(WatcherState::default());
    let (app, caller) = (host.app(), host.caller());
    let (watching, live) = std::sync::mpsc::channel();
    let watching = std::sync::Mutex::new(Some(watching));
    let (sentinel, drained) = std::sync::mpsc::channel();
    let changes = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let recorded = std::sync::Arc::clone(&changes);
    let watched = path.to_owned();
    app.listen_any("repo-changed", move |event| {
        let change: trunk_lib::watcher::RepoChanged =
            serde_json::from_str(event.payload()).unwrap();
        if change == trunk_lib::watcher::RepoChanged::whole_repo(watched.clone())
            && let Some(watching) = watching.lock().unwrap().take()
        {
            let _ = watching.send(());
            return;
        }
        let is_sentinel = change
            .paths
            .iter()
            .any(|path| path == "watcher-drain-marker");
        recorded.lock().unwrap().push(change);
        if is_sentinel {
            sentinel.send(()).unwrap();
        }
    });
    trunk_watch::settled::file_events_settled();
    invoke(caller, "open_repo", json!({ "path": path })).unwrap();
    let _close = CloseRepoOnDrop { caller, path };
    // Registering the watch waits on fseventsd, which takes tens of seconds while it is
    // busy. The timeout only bounds a stalled test.
    live.recv_timeout(std::time::Duration::from_secs(90))
        .expect("the watch reports the whole repository once it is live");
    // That report clears the capture's ref inputs, and the first fetch afterwards
    // recaptures. Only a fetch after that one can show that an unchanged fetch keeps it.
    invoke(caller, "git_fetch_background", json!({ "path": path })).unwrap();
    changes.lock().unwrap().clear();
    let before = app.state::<CommitCache>().snapshot(path).unwrap();

    let outcome = invoke(caller, "git_fetch_background", json!({ "path": path })).unwrap();
    assert_eq!(outcome["outcome"], "unchanged");
    assert!(outcome["remotes"][0]["last_success_ms"].is_u64());
    // Observe the watcher's delivery after the fetch writes, rather than sleeping
    // longer than its debounce. The marker itself is an intentional local change.
    std::fs::write(clone_dir.path().join("watcher-drain-marker"), "marker").unwrap();
    drained
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("watcher must deliver the marker; timeout only bounds a stalled test");
    assert_eq!(
        *changes.lock().unwrap(),
        vec![trunk_lib::watcher::RepoChanged {
            repo: path.to_owned(),
            paths: vec!["watcher-drain-marker".to_owned()],
            graph_revision: None,
            refs_only: false,
            command_completed: false,
        }],
        "unchanged fetch bookkeeping must leave only the deliberate watcher marker"
    );

    let after = app.state::<CommitCache>().snapshot(path).unwrap();
    assert!(
        after.same_capture_as(&before),
        "an unchanged fetch must not recapture or lay out repository history"
    );
}

#[test]
fn get_rebase_todo_returns_the_wrapper_shape_over_ipc() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "a")
        .with_commit_at("First", 1_700_000_000)
        .with_file("b.txt", "b")
        .with_commit_at("Second", 1_700_086_400)
        .with_file("c.txt", "c")
        .with_commit_at("Third", 1_700_172_800)
        .with_file("d.txt", "d")
        .with_commit_at("Fourth", 1_700_259_200)
        .build();
    let root = oldest_commit_oid(&ctx);
    ctx.repo()
        .reference("refs/heads/base", root.parse().unwrap(), false, "")
        .unwrap();
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": ctx.path() })).expect("open the repository");

    let todo = invoke(
        caller,
        "get_rebase_todo",
        json!({ "path": ctx.path(), "target": { "kind": "branch", "refName": "refs/heads/base" } }),
    )
    .expect("list the rebase todo");

    assert_eq!(todo["base_oid"], json!(root));
    assert_eq!(todo["base_branch"], json!("base"));
    assert_eq!(
        todo["source"],
        json!({ "ref_name": "refs/heads/main", "tip_oid": ctx.repo().head().unwrap().target().unwrap().to_string() }),
    );
    let summaries: Vec<&str> = todo["items"]
        .as_array()
        .expect("items is an array")
        .iter()
        .map(|item| item["summary"].as_str().expect("a summary"))
        .collect();
    assert_eq!(summaries, vec!["Second", "Third", "Fourth"]);
}

/// The root commit, which is the base a four-commit listing rebases onto.
fn oldest_commit_oid(ctx: &TestContext) -> String {
    let repo = ctx.repo();
    let mut walk = repo.revwalk().unwrap();
    walk.push_head().unwrap();

    walk.last().unwrap().unwrap().to_string()
}

/// The harness fakes the clipboard on the JavaScript side (doc-20 §Scope), and the
/// plugin's `setup` calls `arboard::Clipboard::new()` inside `Builder::build()`,
/// which costs 9-17 s per process. `run()` adds it; `configure` must not.
#[test]
fn the_host_carries_no_clipboard_plugin() {
    let host = boot(WatcherState::disabled());
    let app = host.app();

    assert!(
        app.try_state::<tauri_plugin_clipboard_manager::Clipboard<headless::Runtime>>()
            .is_none(),
        "configure should leave the clipboard plugin to run()"
    );
}

/// `MockRuntime::window_handle()` returns an `AppKit` handle built from a dangling
/// `NSView*` (`tauri-2.11.5/src/test/mock_runtime.rs:846`), and
/// `WebviewWindow::ns_window()` dereferences it (`window/mod.rs:1639`). The
/// application asks for this command in a mount effect, so a host that
/// repositions the traffic lights segfaults on the boot path.
#[test]
fn set_traffic_light_zoom_survives_a_window_with_no_native_chrome() {
    let host = boot(WatcherState::disabled());
    let caller = host.caller();

    let response = invoke(caller, "set_traffic_light_zoom", json!({ "zoom": 1.25 }));

    assert_eq!(response, Ok(Value::Null));
}

/// `create_commit` inserts the rebuilt graph into `CommitCache` at
/// `commit.rs:109`, outside the blocking `_inner`, and `get_commit_graph` reads
/// only that cache. Reading the graph straight after the commit, with no
/// `repo-changed` refresh in between, is the one place the insert is the only
/// thing that could have delivered the new row.
#[test]
fn create_commit_puts_its_own_commit_in_the_graph_cache() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit_at("First", 1_700_000_000)
        .build();
    std::fs::write(ctx.repo_path().join("b.txt"), "b").expect("write an untracked file");
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": ctx.path() })).expect("open the repository");
    invoke(caller, "stage_all", json!({ "path": ctx.path() })).expect("stage everything");

    invoke(
        caller,
        "create_commit",
        json!({ "path": ctx.path(), "subject": "Add b", "body": null }),
    )
    .expect("commit the staged change");

    let graph = invoke(
        caller,
        "get_commit_graph",
        json!({ "path": ctx.path(), "offset": 0 }),
    )
    .expect("read the graph");
    let summaries: Vec<&str> = graph["commits"]
        .as_array()
        .expect("commits is an array")
        .iter()
        .map(|commit| commit["summary"].as_str().expect("a summary"))
        .collect();
    assert_eq!(summaries, vec!["Add b", "First"]);
}

#[test]
fn paging_through_a_hidden_branch_tip_returns_null() {
    let ctx = TestContext::builder()
        .with_file("root.txt", "root")
        .with_commit("root")
        .with_branch("topic")
        .checkout("topic")
        .with_file("topic.txt", "topic")
        .with_commit("topic tip")
        .checkout("main")
        .build();
    let topic = ctx.repo().refname_to_id("refs/heads/topic").unwrap();
    let root = ctx.repo().refname_to_id("refs/heads/main").unwrap();
    let host = boot(WatcherState::disabled());
    let (app, caller) = (host.app(), host.caller());
    invoke(caller, "open_repo", json!({ "path": ctx.path() })).unwrap();
    let filtered = invoke(
        caller,
        "set_ref_visibility",
        json!({
            "path": ctx.path(),
            "visibility": { "hiddenRefs": ["refs/heads/topic"] },
            "loaded": 200
        }),
    )
    .unwrap();
    let capture = app.state::<CommitCache>().snapshot(ctx.path()).unwrap();
    assert!(capture.captured_commits().contains_key(&topic));

    let targeted = invoke(
        caller,
        "get_commit_graph",
        json!({
            "path": ctx.path(),
            "offset": 0,
            "through": topic.to_string(),
            "revision": filtered["revision"]
        }),
    );
    let ordinary = invoke(
        caller,
        "get_commit_graph",
        json!({ "path": ctx.path(), "offset": 0, "revision": filtered["revision"] }),
    );

    assert_eq!(targeted, Ok(Value::Null));
    let ordinary = ordinary.unwrap();
    assert_eq!(ordinary["revision"], filtered["revision"]);
    let commits = ordinary["commits"].as_array().unwrap();
    assert_eq!(commits.len(), 1);
    assert_eq!(commits[0]["oid"], root.to_string());
}

#[test]
fn search_rejects_the_revision_from_before_a_branch_was_hidden() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("root")
        .with_branch("topic")
        .checkout("topic")
        .with_file("topic.txt", "topic")
        .with_commit("exclusive change")
        .checkout("main")
        .build();
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": ctx.path() })).unwrap();
    let shown = invoke(
        caller,
        "get_commit_graph",
        json!({ "path": ctx.path(), "offset": 0 }),
    )
    .unwrap();
    let search = |revision: &Value| {
        invoke(
            caller,
            "search_commits",
            json!({ "path": ctx.path(), "query": "exclusive", "revision": revision }),
        )
    };
    assert_eq!(
        search(&shown["revision"])
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let replacement = invoke(
        caller,
        "set_ref_visibility",
        json!({
            "path": ctx.path(),
            "visibility": { "hiddenRefs": ["refs/heads/topic"] },
            "loaded": 200
        }),
    )
    .unwrap();
    let obsolete = search(&shown["revision"]);

    assert_ne!(shown["revision"], replacement["revision"]);
    assert_eq!(obsolete.unwrap_err()["code"], "graph_changed");
    assert_eq!(search(&replacement["revision"]), Ok(json!([])));
}

/// The compare surface end to end over IPC (TRUNK-1): camelCase args map onto
/// the commands, the file listing crosses divergent branches with no ancestry,
/// and the single-file diff carries hunks in Base → Target direction.
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn compare_commands_answer_over_ipc() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\n")
        .with_commit_at("root", 1_700_000_000)
        .with_branch("feature")
        .checkout("feature")
        .with_file("f.txt", "feat\n")
        .with_commit_at("feature adds f.txt", 1_700_086_400)
        .checkout("main")
        .with_file("a.txt", "two\n")
        .with_commit_at("main edits a.txt", 1_700_172_800)
        .build();
    let (main_tip, feature_tip) = {
        let repo = ctx.repo();
        let tip = |name: &str| {
            repo.revparse_single(name)
                .unwrap()
                .peel_to_commit()
                .unwrap()
                .id()
                .to_string()
        };
        (tip("main"), tip("feature"))
    };
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": ctx.path() })).expect("open the repository");

    let files = invoke(
        caller,
        "list_compare_files",
        json!({ "path": ctx.path(), "baseOid": main_tip, "targetOid": feature_tip }),
    )
    .expect("list the compare files");
    let mut paths: Vec<&str> = files
        .as_array()
        .expect("files is an array")
        .iter()
        .map(|f| f["path"].as_str().expect("a path"))
        .collect();
    paths.sort_unstable();
    assert_eq!(paths, vec!["a.txt", "f.txt"]);

    let diff = invoke(
        caller,
        "diff_compare_file",
        json!({
            "path": ctx.path(),
            "baseOid": main_tip,
            "targetOid": feature_tip,
            "filePath": "a.txt",
            "options": { "contextLines": 3, "ignoreWhitespace": false, "showFullFile": false },
        }),
    )
    .expect("diff one compared file");
    let lines = &diff[0]["hunks"][0]["lines"];
    let contents: Vec<(&str, &str)> = lines
        .as_array()
        .expect("lines is an array")
        .iter()
        .map(|l| {
            (
                l["origin"].as_str().expect("an origin"),
                l["content"].as_str().expect("content"),
            )
        })
        .collect();
    assert!(contents.contains(&("Delete", "two\n")), "{contents:?}");
    assert!(contents.contains(&("Add", "one\n")), "{contents:?}");
}

#[test]
fn update_preparation_rejects_ordinary_ipc_even_with_a_flush_permit() {
    let host = boot(WatcherState::disabled());
    let (app, caller) = (host.app(), host.caller());
    let token = app
        .state::<trunk_lib::activity::ActivityState>()
        .begin_prepare()
        .unwrap();

    let response = invoke(
        caller,
        "render_comment_preview",
        json!({ "text": "hello", "__updatePermit": token }),
    );

    assert_eq!(response.unwrap_err()["code"], "update_busy");
}

#[test]
fn update_preparation_admits_only_the_matching_flush_permit_through_ipc() {
    let host = boot(WatcherState::disabled());
    let (app, caller) = (host.app(), host.caller());
    let state = app.state::<trunk_lib::activity::ActivityState>();
    let token = state.begin_prepare().unwrap();

    let blocked = invoke(
        caller,
        "get_draft",
        json!({ "path": "/closed", "__updatePermit": "stale" }),
    );
    let admitted = invoke(
        caller,
        "get_draft",
        json!({ "path": "/closed", "__updatePermit": token }),
    );

    assert_eq!(blocked.unwrap_err()["code"], "update_busy");
    assert_eq!(admitted.unwrap_err()["code"], "not_open");
    assert!(state.cancel_prepare(&token).is_ok());
}

#[cfg(not(feature = "drive"))]
#[test]
fn the_webview_cannot_bypass_preparation_through_window_state_persistence() {
    let host = boot(WatcherState::disabled());
    let caller = host.caller();

    let response = invoke(
        caller,
        "plugin:window-state|save_window_state",
        json!({ "flags": "invalid flags prevent a write if authorization regresses" }),
    );

    assert!(
        response
            .unwrap_err()
            .as_str()
            .unwrap()
            .contains("not allowed")
    );
}

#[test]
fn reopening_after_preparation_invalidates_graphs_and_refreshes_reviews() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let host = boot(WatcherState::disabled());
    let (app, caller) = (host.app(), host.caller());
    invoke(caller, "open_repo", json!({ "path": ctx.path() })).unwrap();
    let activity = app.state::<trunk_lib::activity::ActivityState>();
    // The open leaves the other worktree state's layout running, and preparation
    // waits for it.
    let token = activity.begin_drain().unwrap();
    invoke(caller, "updates_drained", json!({ "token": token })).unwrap();
    let cache = app.state::<CommitCache>();
    assert!(
        trunk_lib::watcher::RepoChanged::completed(ctx.path(), &cache)
            .graph_revision
            .is_some()
    );
    let (repo_events, repositories) = std::sync::mpsc::channel();
    app.listen_any("repo-changed", move |event| {
        repo_events
            .send(serde_json::from_str::<trunk_lib::watcher::RepoChanged>(event.payload()).unwrap())
            .unwrap();
    });
    let (review_events, reviews) = std::sync::mpsc::channel();
    app.listen_any("reviews-changed", move |_| {
        review_events.send(()).unwrap();
    });

    assert!(trunk_lib::activity::resume_after_update(app.handle()).is_err());
    activity.cancel_prepare(&token).unwrap();
    trunk_lib::activity::resume_after_update(app.handle()).unwrap();

    assert_eq!(
        trunk_lib::watcher::RepoChanged::completed(ctx.path(), &cache).graph_revision,
        None
    );
    assert_eq!(
        repositories.try_recv().unwrap(),
        trunk_lib::watcher::RepoChanged::whole_repo(ctx.path())
    );
    assert_eq!(reviews.try_recv(), Ok(()));
}

/// A repository with one commit its remote lacks, so `git_push` has work to do.
#[cfg(unix)]
fn ahead_of_origin() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("First")
        .with_remote("origin")
        .with_tracking("origin", "main")
        .with_pushed("origin", "main")
        .with_file("b.txt", "two")
        .with_commit("Second")
        .build()
}

/// A repository whose remote has a commit it lacks, so `git_pull` and `git_fetch` have
/// work to do.
#[cfg(unix)]
fn behind_origin() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("First")
        .with_remote("origin")
        .with_tracking("origin", "main")
        .with_pushed("origin", "main")
        .with_remote_commit("origin", "main", "b.txt", "two", "Second")
        .build()
}

/// Starts `command`, runs `close` once the `hook` it reaches has started, and returns
/// the command's answer.
#[cfg(unix)]
fn closed_while_running(
    ctx: &TestContext,
    command: &str,
    hook: &str,
    close: &str,
) -> Result<Value, Value> {
    let hook = common::hooks::PausedHook::install(ctx, hook);
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": ctx.path() })).expect("open the repository");

    std::thread::scope(|scope| {
        let running = scope.spawn(|| invoke(caller, command, json!({ "path": ctx.path() })));
        hook.wait_until_started();
        invoke(caller, close, json!({ "path": ctx.path() })).expect("close it");
        hook.let_go_if_still_running();
        running.join().unwrap()
    })
}

#[cfg(unix)]
fn push_closed_by(ctx: &TestContext, close: &str) -> Result<Value, Value> {
    closed_while_running(ctx, "git_push", "pre-push", close)
}

#[cfg(unix)]
fn origin_main(ctx: &TestContext) -> git2::Oid {
    git2::Repository::open(ctx.repo_path().join("origin.git"))
        .unwrap()
        .refname_to_id("refs/heads/main")
        .unwrap()
}

/// Closing a tab is not a cancel: the push the user started still reaches the remote.
/// A pull stopped partway can leave a rebase half done, so only a force close stops one.
#[cfg(unix)]
#[test]
fn closing_a_repository_lets_the_push_it_started_finish() {
    let ctx = ahead_of_origin();

    let pushed = push_closed_by(&ctx, "close_repo");

    assert_eq!(
        Some(origin_main(&ctx)),
        ctx.repo().head().unwrap().target(),
        "the command answered {pushed:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_push_that_lands_after_its_repository_closed_answers_that_it_landed() {
    let ctx = ahead_of_origin();

    let pushed = push_closed_by(&ctx, "close_repo");

    assert_eq!(pushed, Ok(Value::Null));
}

#[cfg(unix)]
#[test]
fn a_pull_that_lands_after_its_repository_closed_answers_that_it_landed() {
    let ctx = behind_origin();

    let pulled = closed_while_running(&ctx, "git_pull", "post-merge", "close_repo");

    assert_eq!(pulled, Ok(Value::Null));
    assert_eq!(
        std::fs::read_to_string(ctx.repo_path().join("b.txt")).unwrap(),
        "two"
    );
}

#[cfg(unix)]
#[test]
fn a_pull_with_an_unknown_strategy_is_refused_before_it_runs() {
    let ctx = behind_origin();
    let before = ctx.repo().head().unwrap().target();
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": ctx.path() })).expect("open the repository");

    let pulled = invoke(
        caller,
        "git_pull",
        json!({ "path": ctx.path(), "strategy": "octopus" }),
    );

    assert!(pulled.is_err(), "the pull ran and answered {pulled:?}");
    assert_eq!(ctx.repo().head().unwrap().target(), before);
}

#[cfg(unix)]
#[test]
fn a_fetch_that_lands_after_its_repository_closed_answers_that_it_landed() {
    let ctx = behind_origin();

    let fetched = closed_while_running(&ctx, "git_fetch", "reference-transaction", "close_repo");

    assert_eq!(fetched, Ok(Value::Null));
}

#[cfg(unix)]
#[test]
fn force_closing_a_repository_stops_the_push_it_started() {
    let ctx = ahead_of_origin();
    let before = origin_main(&ctx);

    let pushed = push_closed_by(&ctx, "force_close_repo");

    assert_eq!(origin_main(&ctx), before, "the command answered {pushed:?}");
    assert_eq!(pushed.unwrap_err()["code"], "cancelled");
}

fn graph_revision(app: &App<headless::Runtime>, ctx: &TestContext) -> Option<u64> {
    let cache = app.state::<CommitCache>();
    trunk_lib::watcher::RepoChanged::completed(ctx.path(), &cache).graph_revision
}

/// A repository whose `side` branch changes the line `main` also changed.
fn diverged_on_one_line() -> (TestContext, String) {
    let ctx = TestContext::builder()
        .with_file("f.txt", "base\n")
        .with_commit("Base")
        .with_branch("side")
        .checkout("side")
        .with_file("f.txt", "side\n")
        .with_commit("Side change")
        .checkout("main")
        .with_file("f.txt", "main\n")
        .with_commit("Main change")
        .build();
    let side = ctx.repo().revparse_single("side").unwrap().id().to_string();
    (ctx, side)
}

#[test]
fn continuing_a_resolved_pick_asks_for_its_message_without_rebuilding_the_graph() {
    let (ctx, side) = diverged_on_one_line();
    let host = boot(WatcherState::disabled());
    let (app, caller) = (host.app(), host.caller());
    invoke(caller, "open_repo", json!({ "path": ctx.path() })).unwrap();
    invoke(
        caller,
        "cherry_pick",
        json!({ "path": ctx.path(), "oid": side }),
    )
    .unwrap_err();
    std::fs::write(ctx.repo_path().join("f.txt"), "resolved\n").unwrap();
    ctx.mark_resolved("f.txt").unwrap();
    let before = graph_revision(app, &ctx);

    let conclusion = invoke(
        caller,
        "cherry_pick_continue",
        json!({ "path": ctx.path(), "message": null }),
    );

    assert_eq!(conclusion, Ok(json!("needs_message")));
    assert_eq!(graph_revision(app, &ctx), before);
}

#[test]
fn continuing_a_staged_revert_asks_for_its_message_without_rebuilding_the_graph() {
    let ctx = TestContext::builder()
        .with_file("f.txt", "one\n")
        .with_commit("First")
        .with_file("f.txt", "two\n")
        .with_commit("Second")
        .build();
    let second = ctx.resolve_ref("HEAD").unwrap();
    let host = boot(WatcherState::disabled());
    let (app, caller) = (host.app(), host.caller());
    invoke(caller, "open_repo", json!({ "path": ctx.path() })).unwrap();
    invoke(
        caller,
        "revert_commit_begin",
        json!({ "path": ctx.path(), "oid": second }),
    )
    .unwrap();
    let before = graph_revision(app, &ctx);

    let conclusion = invoke(
        caller,
        "revert_continue",
        json!({ "path": ctx.path(), "message": null }),
    );

    assert_eq!(conclusion, Ok(json!("needs_message")));
    assert_eq!(graph_revision(app, &ctx), before);
}
