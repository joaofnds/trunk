//! The lines the harness and the host exchange.

use std::io::Write;
use std::sync::{Arc, Mutex};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::seed::RepoSpec;

#[derive(Deserialize)]
pub(crate) struct Request {
    pub(crate) id: u64,
    #[serde(flatten)]
    pub(crate) verb: Verb,
}

#[derive(Deserialize)]
#[serde(tag = "verb", rename_all = "camelCase")]
pub(crate) enum Verb {
    SeedRepo {
        spec: RepoSpec,
    },
    Invoke {
        cmd: String,
        args: Value,
    },
    Emit {
        event: String,
        payload: Value,
    },
    WorktreeChange {
        repo: String,
        paths: Vec<String>,
    },
    WatcherCount,
    Asset {
        url: String,
    },
    /// Update preparation begins, as `updates_prepare` begins it for an update
    /// that has been downloaded: ordinary work is no longer admitted. Answered
    /// with the preparation's token.
    PrepareUpdate,
    /// Every try at connecting to another machine being made now has gone on for
    /// longer than goes unsaid. Answered with how many were told so.
    ConnectGracePasses,
    /// The time a try at connecting to another machine may take runs out, for
    /// every try being made now, each of which runs out of grace first when it
    /// had not. Answered with how many tries that was.
    ConnectDeadlinePasses,
    /// Every link to another machine made now has carried nothing for as long as
    /// a link may, and is cut, which a link otherwise is by the clock. Answered
    /// with how many links that was.
    LinkSilenceRunsOut,
    /// The application quits: it does what it does as it exits, and the host ends.
    Shutdown,
}

/// The `id` of a line the typed parse rejected, read back off the raw JSON. The client
/// matches every reply by id, so a reply without one leaves the call pending for as long
/// as the test's timeout rather than failing with the parse error.
pub(crate) fn request_id(line: &str) -> u64 {
    serde_json::from_str::<Value>(line)
        .ok()
        .and_then(|value| value["id"].as_u64())
        .unwrap_or_default()
}

/// Serializes every line the host writes: a command answers on the thread that
/// finishes it and `listen_any` handlers run on the emitting thread, so they race for
/// stdout otherwise.
#[derive(Clone)]
pub(crate) struct Output(Arc<Mutex<std::io::Stdout>>);

impl Output {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(std::io::stdout())))
    }

    /// Answers the request `id` with the value a command or a verb gives, or with
    /// what a command rejected with.
    pub(crate) fn answer(&self, id: u64, answer: Result<Value, Value>) {
        self.send(&match answer {
            Ok(value) => json!({ "id": id, "ok": value }),
            Err(error) => json!({ "id": id, "err": error }),
        });
    }

    /// Answers the request `id` with why the host itself could not serve it.
    pub(crate) fn fail(&self, id: u64, failure: &str) {
        self.send(&json!({ "id": id, "hostError": failure }));
    }

    pub(crate) fn send(&self, line: &Value) {
        let mut out = self.0.lock().expect("the stdout lock");
        writeln!(out, "{line}").expect("write a protocol line");
        out.flush().expect("flush a protocol line");
    }

    /// Ends the host once no line is half written: a thread writing one finishes it
    /// first and none starts another. Returning from `main` ends those threads
    /// wherever they are, which leaves the reader part of a line.
    pub(crate) fn end(&self) -> ! {
        let _whole_lines = self.0.lock().expect("the stdout lock");
        std::process::exit(0)
    }
}
