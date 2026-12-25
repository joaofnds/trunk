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
    SeedRepo { spec: RepoSpec },
    Invoke { cmd: String, args: Value },
    Emit { event: String, payload: Value },
    WorktreeChange { repo: String, paths: Vec<String> },
    WatcherCount,
    Asset { url: String },
    PrepareUpdate,
    ConnectGracePasses,
    ConnectDeadlinePasses,
    LinkSilenceRunsOut,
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

    pub(crate) fn answer(&self, id: u64, answer: Result<Value, Value>) {
        self.send(&match answer {
            Ok(value) => json!({ "id": id, "ok": value }),
            Err(error) => json!({ "id": id, "err": error }),
        });
    }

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
