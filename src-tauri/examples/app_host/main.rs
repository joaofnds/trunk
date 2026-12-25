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
mod protocol;
mod seed;

use common::context::TestContext;
use common::deadlines::Deadlines;
use protocol::{Output, Request, Verb, request_id};
use seed::{RepoSpec, seed};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::error::Error;
use std::path::PathBuf;
use tauri::ipc::InvokeBody;
use tauri::{Emitter, Listener, Manager};
use trunk_git::environment::Environment;
use trunk_lib::activity::ActivityState;
use trunk_lib::background_fetch::BackgroundFetch;
use trunk_lib::headless::{self, Headless};
use trunk_lib::traffic_lights::TrafficLights;
use trunk_lib::watcher::{RepoChanged, WatchedRepository, WatcherState, publish_worktree_change};

const LISTEN_COMMAND: &str = "plugin:event|listen";

fn main() {
    if trunk_lib::fetch_worker::run_if_worker() {
        return;
    }
    let mut host = Host::boot();

    host.output.send(&json!({ "ready": true }));

    for line in std::io::stdin().lines() {
        let line = line.expect("read the next request");
        let request: Request = match serde_json::from_str(&line) {
            Ok(request) => request,
            Err(e) => {
                let failure = format!("unreadable request: {e}");
                host.output.fail(request_id(&line), &failure);
                continue;
            }
        };

        let stop = matches!(request.verb, Verb::Shutdown);
        host.serve(request);
        if stop {
            host.end();
        }
    }

    // Whatever read the answers has gone, so nothing waits for an orderly end.
    eprintln!("app_host: its input ended before it was asked to shut down");
    std::process::exit(1)
}

/// The application under test and what the harness gave it. A command is answered when
/// it finishes, as the webview's is, while the requests after it are served.
struct Host {
    application: Headless,
    connecting: Deadlines,
    output: Output,
    repos: Vec<TestContext>,
    forwarded_events: HashSet<String>,
}

impl Host {
    fn boot() -> Self {
        let connecting = Deadlines::default();

        Self {
            application: boot(&connecting),
            connecting,
            output: Output::new(),
            repos: Vec::new(),
            forwarded_events: HashSet::new(),
        }
    }

    fn serve(&mut self, Request { id, verb }: Request) {
        if let Err(failure) = self.answer(id, verb) {
            self.output.fail(id, &failure.to_string());
        }
    }

    fn answer(&mut self, id: u64, verb: Verb) -> Result<(), Box<dyn Error>> {
        let app = self.application.app();
        let answer = match verb {
            Verb::Invoke { cmd, args } => return self.invoke(id, &cmd, args),
            Verb::SeedRepo { spec } => Ok(self.seed_repo(spec)),
            Verb::Emit { event, payload } => {
                emit(&self.application, &event, payload)
                    .map_err(|e| format!("emit {event}: {e}"))?;
                Ok(Value::Null)
            }
            Verb::WorktreeChange { repo, paths } => {
                publish_worktree_change(app.handle(), &changed(&repo, &paths))
                    .map_err(|e| format!("emit repo-changed: {e}"))?;
                Ok(Value::Null)
            }
            Verb::WatcherCount => Ok(json!(watched(&self.application))),
            Verb::Asset { url } => Ok(asset(&self.application, &url)),
            Verb::PrepareUpdate => app
                .state::<ActivityState>()
                .begin_drain()
                .map(|permit| json!(permit))
                .map_err(|refused| json!(refused)),
            Verb::ConnectGracePasses => Ok(json!(self.connecting.grace_passes())),
            Verb::ConnectDeadlinePasses => Ok(json!(self.connecting.pass())),
            Verb::LinkSilenceRunsOut => Ok(json!(self.connecting.silence_passes())),
            Verb::Shutdown => Ok(Value::Null),
        };

        self.output.answer(id, answer);
        Ok(())
    }

    fn invoke(&mut self, id: u64, command: &str, args: Value) -> Result<(), Box<dyn Error>> {
        if command == LISTEN_COMMAND {
            self.forward_event(&args)?;
        }
        let output = self.output.clone();

        self.application
            .caller()
            .invoke(command, InvokeBody::Json(args), move |answer| {
                output.answer(id, common::calls::in_json(answer));
            });
        Ok(())
    }

    fn seed_repo(&mut self, spec: RepoSpec) -> Value {
        let context = seed(spec);
        let path = json!(context.path());
        self.repos.push(context);

        path
    }

    /// Tauri delivers an event to a webview by evaluating a script the harness
    /// cannot observe, so the host mirrors each listened-to event onto stdout and the
    /// harness dispatches from its own id map. The registration itself stays
    /// real: `plugin:event|listen` still reaches the command.
    fn forward_event(&mut self, args: &Value) -> Result<(), Box<dyn Error>> {
        let event = args["event"]
            .as_str()
            .ok_or_else(|| format!("{LISTEN_COMMAND} without an event name"))?
            .to_string();

        if !self.forwarded_events.insert(event.clone()) {
            return Ok(());
        }

        let output = self.output.clone();
        let pushed = event.clone();
        self.application.app().listen_any(event, move |received| {
            output.send(&json!({
                "push": "event",
                "event": pushed,
                "payload": received.payload(),
            }));
        });

        Ok(())
    }

    /// Ends as the application does when it quits, with the commands still running left
    /// unanswered.
    fn end(self) -> ! {
        drop(self.repos);
        drop(self.application);
        self.output.end()
    }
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
        root_forms: vec![root],
        repo: repo.into(),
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

fn watched(host: &Headless) -> usize {
    let watching = host.app().state::<WatcherState>();
    let watches = watching.watches.lock().unwrap();
    watches.live_repositories().len()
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
