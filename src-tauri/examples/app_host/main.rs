//! The application test harness's host.
//!
//! Builds the real Trunk application on `tauri::test::MockRuntime` with the real
//! capability set, then speaks newline-delimited JSON over stdio so a JavaScript
//! test runner can drive `#[tauri::command]` functions against a real git
//! repository. One host process is one application is one test: the harness gives
//! each process a fresh tempdir `HOME`, so every managed state and the resolved
//! `app_data_dir` isolate for free.
//!
//! The host never calls `run()` or `run_iteration()`: that executes `.setup()`,
//! which dereferences a dangling `NSView*` under `MockRuntime` on macOS.

#[path = "../../tests/common/mod.rs"]
#[expect(
    dead_code,
    reason = "the host takes the context and the clock its tests drive"
)]
mod common;
mod input;
mod protocol;
mod seed;

use common::context::TestContext;
use common::deadlines::Deadlines;
use input::{Unanswered, requests};
use protocol::{Output, Reply, Request, reply_line, request_id};
use seed::seed;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::error::Error;
use std::path::PathBuf;
use tauri::{Emitter, Listener, Manager};
use trunk_git::environment::Environment;
use trunk_lib::background_fetch::BackgroundFetch;
use trunk_lib::headless::{self, Headless};
use trunk_lib::traffic_lights::TrafficLights;
use trunk_lib::watcher::{RepoChanged, WatchedRepository, WatcherState, publish_worktree_change};

const LISTEN_COMMAND: &str = "plugin:event|listen";

fn main() {
    if trunk_lib::fetch_worker::run_if_worker() {
        return;
    }
    let output = Output::new();
    let connecting = Deadlines::default();
    let host = boot(&connecting);
    let mut repos: Vec<TestContext> = Vec::new();
    let mut forwarded_events: HashSet<String> = HashSet::new();

    let unanswered = Unanswered::default();
    let answer = |id: u64, reply: Reply| {
        unanswered.one_fewer();
        output.send(&reply_line(id, reply));
    };

    output.send(&json!({ "ready": true }));

    for line in requests(&output, &connecting, &unanswered) {
        let request: Request = match serde_json::from_str(&line) {
            Ok(request) => request,
            Err(e) => {
                answer(
                    request_id(&line),
                    Err(format!("unreadable request: {e}").into()),
                );
                continue;
            }
        };

        let id = request.id();
        let stop = matches!(request, Request::Shutdown { .. });
        let reply = serve(request, &host, &output, &mut repos, &mut forwarded_events);

        answer(id, reply);
        if stop {
            break;
        }
    }

    drop(repos);
    drop(host);
    output.end();
}

/// The real application on `MockRuntime`, with the watcher off: `open_repo` runs
/// unchanged while no filesystem watch is created. A try at connecting to
/// another machine is out of grace, and has had its time, and a link to one is cut
/// for its silence, when `connecting` says so, and never by the clock.
#[expect(clippy::disallowed_methods, reason = "the test host starts here")]
fn boot(connecting: &Deadlines) -> Headless {
    let builder = trunk_lib::configure(
        headless::builder(),
        trunk_lib::Backend {
            environment: Environment::of_this_process(),
            watcher: WatcherState::disabled(),
            traffic_lights: TrafficLights::disabled(),
            background_fetch: BackgroundFetch::default(),
            releases: trunk_lib::ReleaseSource::new(|| async {
                Ok(
                    br#"{"tag_name":"v0.0.0","draft":false,"prerelease":false,"body":null}"#
                        .to_vec(),
                )
            }),
        },
        connecting.deadline(),
    );

    Headless::boot(builder).expect("boot the application on the mock runtime")
}

fn changed(repo: &str, paths: &[String]) -> RepoChanged {
    let root = PathBuf::from(repo);
    let changed: Vec<PathBuf> = paths.iter().map(|path| root.join(path)).collect();
    let repository = WatchedRepository {
        root_forms: vec![root.clone()],
        path: root,
    };

    RepoChanged::scoped_to(&repository, &changed)
}

#[expect(
    clippy::disallowed_methods,
    reason = "the test names the event and says what it carries"
)]
fn emit(host: &Headless, event: &str, payload: Value) -> tauri::Result<()> {
    host.app().emit(event, payload)
}

fn serve(
    request: Request,
    host: &Headless,
    output: &Output,
    repos: &mut Vec<TestContext>,
    forwarded_events: &mut HashSet<String>,
) -> Reply {
    match request {
        Request::SeedRepo { spec, .. } => {
            let ctx = seed(spec);
            let path = json!(ctx.path());
            repos.push(ctx);
            Ok(Ok(path))
        }

        Request::Invoke { cmd, args, .. } => {
            if cmd == LISTEN_COMMAND {
                forward_event(host, output, forwarded_events, &args)?;
            }
            Ok(common::application::invoke(host.caller(), &cmd, args))
        }

        Request::Emit { event, payload, .. } => {
            emit(host, &event, payload).map_err(|e| format!("emit {event}: {e}"))?;
            Ok(Ok(Value::Null))
        }

        Request::WorktreeChange { repo, paths, .. } => {
            publish_worktree_change(host.app().handle(), &changed(&repo, &paths))
                .map_err(|e| format!("emit repo-changed: {e}"))?;
            Ok(Ok(Value::Null))
        }

        Request::WatcherCount { .. } => {
            let count = host
                .app()
                .state::<WatcherState>()
                .watches
                .lock()
                .unwrap()
                .live_repositories()
                .len();
            Ok(Ok(json!(count)))
        }

        Request::Asset { url, .. } => Ok(Ok(asset(host, &url))),

        Request::PrepareUpdate { .. } => Ok(host
            .app()
            .state::<trunk_lib::activity::ActivityState>()
            .begin_drain()
            .map(|permit| json!(permit))
            .map_err(|refused| json!(refused))),

        Request::Shutdown { .. } => Ok(Ok(Value::Null)),
    }
}

/// What the webview is answered with when it asks for the picture at `url`, from
/// the function the asset protocol answers it with.
fn asset(host: &Headless, url: &str) -> Value {
    let response = trunk_lib::serve_trunk_asset(host.app().handle(), url);
    let headers: serde_json::Map<String, Value> = response
        .headers()
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_str().unwrap_or_default().into()))
        .collect();

    json!({
        "status": response.status().as_u16(),
        "headers": headers,
        "bytes": response.body().as_ref(),
    })
}

/// Tauri delivers an event to a webview by evaluating a script the harness
/// cannot observe, so the host mirrors each listened-to event onto stdout and the
/// harness dispatches from its own id map. The registration itself stays
/// real: `plugin:event|listen` still reaches the command.
fn forward_event(
    host: &Headless,
    output: &Output,
    forwarded_events: &mut HashSet<String>,
    args: &Value,
) -> Result<(), Box<dyn Error>> {
    let event = args["event"]
        .as_str()
        .ok_or_else(|| format!("{LISTEN_COMMAND} without an event name"))?
        .to_string();

    if !forwarded_events.insert(event.clone()) {
        return Ok(());
    }

    let output = output.clone();
    let pushed = event.clone();
    host.app().listen_any(event, move |received| {
        output.send(&json!({
            "push": "event",
            "event": pushed,
            "payload": received.payload(),
        }));
    });

    Ok(())
}
