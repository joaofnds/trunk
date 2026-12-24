//! The lines the harness and the host exchange.

use std::error::Error;
use std::io::Write;
use std::sync::{Arc, Mutex};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::seed::RepoSpec;

#[derive(Deserialize)]
#[serde(tag = "verb", rename_all = "camelCase")]
pub(crate) enum Request {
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

impl Request {
    pub(crate) const fn id(&self) -> u64 {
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

/// `Ok` carries the verb's answer, `Err` a command's rejection forwarded
/// verbatim, and a panic-free host failure travels as `hostError`.
pub(crate) type Reply = Result<Result<Value, Value>, Box<dyn Error>>;

pub(crate) fn reply_line(id: u64, reply: Reply) -> Value {
    match reply {
        Ok(Ok(value)) => json!({ "id": id, "ok": value }),
        Ok(Err(error)) => json!({ "id": id, "err": error }),
        Err(failure) => json!({ "id": id, "hostError": failure.to_string() }),
    }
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

/// Serializes every line the host writes: `listen_any` handlers run on the
/// emitting thread, so pushes and replies race for stdout otherwise.
#[derive(Clone)]
pub(crate) struct Output(Arc<Mutex<std::io::Stdout>>);

impl Output {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(std::io::stdout())))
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
