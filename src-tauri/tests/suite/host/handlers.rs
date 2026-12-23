use serde_json::{Value, json};
use tauri::Manager;
use trunk_lib::headless;
use trunk_lib::state::RepoState;
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::common::context::TestContext;
use crate::host::fixtures::application::boot;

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
