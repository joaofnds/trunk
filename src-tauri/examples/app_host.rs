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

#[path = "../tests/common/mod.rs"]
mod common;

use common::context::TestContext;
use common::deadlines::Deadlines;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Listener, Manager};
use trunk_git::environment::Environment;
use trunk_lib::headless::{self, Headless};
use trunk_lib::state::TrafficLights;
use trunk_lib::watcher::{RepoChanged, WatcherState, publish_worktree_change};

const LISTEN_COMMAND: &str = "plugin:event|listen";

#[derive(Deserialize)]
#[serde(tag = "verb", rename_all = "camelCase")]
enum Request {
    SeedRepo {
        id: u64,
        spec: RepoSpec,
    },
    Invoke {
        id: u64,
        cmd: String,
        args: Value,
    },
    Emit {
        id: u64,
        event: String,
        payload: Value,
    },
    WorktreeChange {
        id: u64,
        repo: String,
        paths: Vec<String>,
    },
    WatcherCount {
        id: u64,
    },
    Asset {
        id: u64,
        url: String,
    },
    /// Update preparation begins, as `updates_prepare` begins it for an update
    /// that has been downloaded: ordinary work is no longer admitted. Answered
    /// with the preparation's token.
    PrepareUpdate {
        id: u64,
    },
    /// The application quits: it does what it does as it exits, and the host ends.
    Shutdown {
        id: u64,
    },
}

/// A request answered by the thread that reads it, while the application may
/// still be at an earlier one.
#[derive(Deserialize)]
#[serde(tag = "verb", rename_all = "camelCase")]
enum Aside {
    /// Every try at connecting to another machine being made now has gone on for
    /// longer than goes unsaid. A command that waits for such a try is unanswered
    /// until this arrives or the try is over, and requests are served one at a
    /// time.
    ConnectGracePasses { id: u64 },
    /// The time a try at connecting to another machine may take runs out, for
    /// every try being made now, each of which runs out of grace first when it
    /// had not. The command that waits for such a try is unanswered until this
    /// arrives, and requests are served one at a time.
    ConnectDeadlinePasses { id: u64 },
    /// Every link to another machine made now has carried nothing for as long as
    /// a link may, and is cut, which a link otherwise is by the clock.
    LinkSilenceRunsOut { id: u64 },
}

impl Aside {
    /// What the thread that reads the request answers it with: how many tries
    /// `connecting` told.
    fn answered(&self, connecting: &Deadlines) -> Value {
        let (id, told) = match self {
            Self::ConnectGracePasses { id } => (*id, connecting.grace_passes()),
            Self::ConnectDeadlinePasses { id } => (*id, connecting.pass()),
            Self::LinkSilenceRunsOut { id } => (*id, connecting.silence_passes()),
        };

        reply_line(id, Ok(Ok(json!(told))))
    }
}

impl Request {
    const fn id(&self) -> u64 {
        match self {
            Self::SeedRepo { id, .. }
            | Self::Invoke { id, .. }
            | Self::Emit { id, .. }
            | Self::WorktreeChange { id, .. }
            | Self::WatcherCount { id }
            | Self::Asset { id, .. }
            | Self::PrepareUpdate { id }
            | Self::Shutdown { id } => *id,
        }
    }
}

#[derive(Deserialize)]
struct RepoSpec {
    steps: Vec<SpecStep>,
}

/// The builder vocabulary the protocol exposes, one variant per
/// `TestContextBuilder` verb the suite needs.
#[derive(Deserialize)]
#[serde(tag = "step", rename_all = "camelCase")]
enum SpecStep {
    File {
        path: String,
        content: String,
    },
    /// A file whose bytes are no text, such as a picture.
    BinaryFile {
        path: String,
        bytes: Vec<u8>,
    },
    /// Delete a tracked file. Paired with a `File` step under a new name, this
    /// is how a spec states a rename for git to detect by content similarity.
    RemoveFile {
        path: String,
    },
    /// `at` pins the commit's timestamp; without it the builder's own day
    /// spacing applies, which is what keeps the graph's `TOPOLOGICAL | TIME`
    /// sort from resolving by tie-break.
    Commit {
        message: String,
        at: Option<i64>,
    },
    Branch {
        name: String,
    },
    Tag {
        name: String,
    },
    Checkout {
        name: String,
    },
    /// Merge a branch into HEAD with a merge commit, even when it could fast-forward.
    Merge {
        branch: String,
    },
    Remote {
        name: String,
    },
    TrackUpstream {
        remote: String,
        branch: String,
    },
    Push {
        remote: String,
        branch: String,
    },
    RemoteCommit {
        remote: String,
        branch: String,
        path: String,
        content: String,
        message: String,
    },
    /// A linked worktree checked out on an existing branch, added once the repository
    /// is built.
    Worktree {
        name: String,
        branch: String,
    },
    /// Write a file into a linked worktree an earlier step added, leaving it uncommitted.
    WorktreeFile {
        worktree: String,
        path: String,
        content: String,
    },
}

/// Serializes every line the host writes: `listen_any` handlers run on the
/// emitting thread, so pushes and replies race for stdout otherwise.
#[derive(Clone)]
struct Output(Arc<Mutex<std::io::Stdout>>);

impl Output {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(std::io::stdout())))
    }

    fn send(&self, line: &Value) {
        let mut out = self.0.lock().expect("the stdout lock");
        writeln!(out, "{line}").expect("write a protocol line");
        out.flush().expect("flush a protocol line");
    }

    /// Ends the host once no line is half written: a thread writing one finishes it
    /// first and none starts another. Returning from `main` ends those threads
    /// wherever they are, which leaves the reader part of a line.
    fn end(&self) -> ! {
        let _whole_lines = self.0.lock().expect("the stdout lock");
        std::process::exit(0)
    }
}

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
                answer(request_id(&line), Err(format!("unreadable request: {e}")));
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

/// How many of the requests handed to the application it has not answered yet. One
/// counts as answered from just before its answer is written, so whoever has read
/// every answer finds none here.
#[derive(Clone, Default)]
struct Unanswered(Arc<AtomicUsize>);

impl Unanswered {
    fn one_more(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }

    fn one_fewer(&self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }

    fn more_than_one(&self) -> bool {
        self.0.load(Ordering::SeqCst) > 1
    }
}

/// Each line read from standard input that asks something of the application, in
/// the order read. A line that is an `Aside` is answered by the thread that reads
/// them and never handed on. Input that ends before a request to shut down ends
/// the host where it stands, since the application may be at a request it never
/// answers, and whatever read the answers has gone. So does input that ends after
/// one while another request is `unanswered`. With that request alone unanswered,
/// the application shuts down in order.
fn requests(
    output: &Output,
    connecting: &Deadlines,
    unanswered: &Unanswered,
) -> std::sync::mpsc::Receiver<String> {
    let (read, lines) = std::sync::mpsc::channel();
    let (output, connecting, unanswered) = (output.clone(), connecting.clone(), unanswered.clone());

    std::thread::spawn(move || {
        let mut asked_to_shut_down = false;

        for line in std::io::stdin().lock().lines() {
            let line =
                line.unwrap_or_else(|e| end_where_it_stands(&format!("read its input: {e}")));
            if let Ok(aside) = serde_json::from_str::<Aside>(&line) {
                output.send(&aside.answered(&connecting));
                continue;
            }

            if asks_to_shut_down(&line) {
                asked_to_shut_down = true;
            }
            unanswered.one_more();
            if read.send(line).is_err() {
                return;
            }
        }

        if !asked_to_shut_down {
            end_where_it_stands("its input ended before it was asked to shut down");
        }
        if unanswered.more_than_one() {
            end_where_it_stands(
                "its input ended with a request before the one to shut down unanswered",
            );
        }
    });

    lines
}

fn asks_to_shut_down(line: &str) -> bool {
    matches!(serde_json::from_str(line), Ok(Request::Shutdown { .. }))
}

fn end_where_it_stands(why: &str) -> ! {
    eprintln!("app_host: {why}");
    std::process::exit(1)
}

/// The real application on `MockRuntime`, with the watcher off: `open_repo` runs
/// unchanged while no filesystem watch is created (D2). A try at connecting to
/// another machine is out of grace, and has had its time, and a link to one is cut
/// for its silence, when `connecting` says so, and never by the clock.
#[expect(clippy::disallowed_methods, reason = "the test host starts here")]
fn boot(connecting: &Deadlines) -> Headless {
    let builder = trunk_lib::configure(
        headless::builder(),
        Environment::of_this_process(),
        WatcherState::disabled(),
        TrafficLights::disabled(),
        trunk_lib::ReleaseSource::new(|| async {
            Ok(br#"{"tag_name":"v0.0.0","draft":false,"prerelease":false,"body":null}"#.to_vec())
        }),
        connecting.deadline(),
    );

    Headless::boot(builder).expect("boot the application on the mock runtime")
}

/// `Ok` carries the verb's answer, `Err` a command's rejection forwarded
/// verbatim, and a panic-free host failure travels as `hostError`.
type Reply = Result<Result<Value, Value>, String>;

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
            host.app()
                .emit(&event, payload)
                .map_err(|e| format!("emit {event}: {e}"))?;
            Ok(Ok(Value::Null))
        }

        Request::WorktreeChange { repo, paths, .. } => {
            let root = PathBuf::from(&repo);
            let changed: Vec<PathBuf> = paths.iter().map(|path| root.join(path)).collect();
            publish_worktree_change(
                host.app().handle(),
                RepoChanged::scoped_to(&root, std::slice::from_ref(&root), &changed),
            )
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
                .live_count();
            Ok(Ok(json!(count)))
        }

        Request::Asset { url, .. } => Ok(Ok(asset(host, &url))),

        Request::PrepareUpdate { .. } => Ok(host
            .app()
            .state::<trunk_lib::activity::ActivityState>()
            .begin_drain()
            .map(Value::from)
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

/// The `id` of a line the typed parse rejected, read back off the raw JSON. The client
/// matches every reply by id, so a reply without one leaves the call pending for as long
/// as the test's timeout rather than failing with the parse error.
fn request_id(line: &str) -> u64 {
    serde_json::from_str::<Value>(line)
        .ok()
        .and_then(|value| value["id"].as_u64())
        .unwrap_or_default()
}

fn reply_line(id: u64, reply: Reply) -> Value {
    match reply {
        Ok(Ok(value)) => json!({ "id": id, "ok": value }),
        Ok(Err(error)) => json!({ "id": id, "err": error }),
        Err(message) => json!({ "id": id, "hostError": message }),
    }
}

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn seed(spec: RepoSpec) -> TestContext {
    let mut builder = TestContext::builder();
    builder.packed();
    let mut worktree_steps = Vec::new();

    for step in spec.steps {
        match step {
            SpecStep::Worktree { .. } | SpecStep::WorktreeFile { .. } => {
                worktree_steps.push(step);
                continue;
            }
            SpecStep::File { path, content } => builder.with_file(&path, &content),
            SpecStep::BinaryFile { path, bytes } => builder.with_binary_file(&path, &bytes),
            SpecStep::RemoveFile { path } => builder.with_removed_file(&path),
            SpecStep::Commit {
                message,
                at: Some(secs),
            } => builder.with_commit_at(&message, secs),
            SpecStep::Commit { message, at: None } => builder.with_commit(&message),
            SpecStep::Branch { name } => builder.with_branch(&name),
            SpecStep::Tag { name } => builder.with_tag(&name),
            SpecStep::Checkout { name } => builder.checkout(&name),
            SpecStep::Merge { branch } => builder.merge(&branch),
            SpecStep::Remote { name } => builder.with_remote(&name),
            SpecStep::TrackUpstream { remote, branch } => builder.with_tracking(&remote, &branch),
            SpecStep::Push { remote, branch } => builder.with_pushed(&remote, &branch),
            SpecStep::RemoteCommit {
                remote,
                branch,
                path,
                content,
                message,
            } => builder.with_remote_commit(&remote, &branch, &path, &content, &message),
        };
    }

    let ctx = builder.build();
    let mut worktrees = std::collections::HashMap::new();
    for step in worktree_steps {
        match step {
            SpecStep::Worktree { name, branch } => {
                let path = ctx.add_linked_worktree(&name, &branch);
                worktrees.insert(name, path);
            }
            SpecStep::WorktreeFile {
                worktree,
                path,
                content,
            } => std::fs::write(worktrees[&worktree].join(path), content)
                .expect("failed to write into the worktree"),
            _ => unreachable!("only worktree steps are deferred"),
        }
    }
    ctx
}

/// Tauri delivers an event to a webview by evaluating a script the harness
/// cannot observe, so the host mirrors each listened-to event onto stdout and the
/// harness dispatches from its own id map (D5). The registration itself stays
/// real: `plugin:event|listen` still reaches the command.
fn forward_event(
    host: &Headless,
    output: &Output,
    forwarded_events: &mut HashSet<String>,
    args: &Value,
) -> Result<(), String> {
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
