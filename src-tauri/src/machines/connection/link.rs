use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use serde_json::Value;

use super::waiting::Waiting;
use crate::machines::Answer;

/// The end requests are written to, and the requests not yet answered. Each has a
/// lock of its own, so an answer that arrives waits for no request being written.
/// Whoever holds both took the one on the requests first.
pub(super) struct Link {
    requests: Mutex<Requests>,
    unanswered: Mutex<HashMap<u64, Waiting>>,
    /// Set once the server's output has ended, after which nothing is answered, and
    /// once a line could not be written, after which the server hears nothing.
    ended: AtomicBool,
}

/// What requests are written to, held for as long as the stream takes to carry one.
pub(super) struct Requests {
    input: Box<dyn Write + Send>,
    next_id: u64,
}

impl Requests {
    pub(super) const fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;

        id
    }
}

impl Link {
    pub(super) fn over(input: impl Write + Send + 'static) -> Self {
        Self {
            requests: Mutex::new(Requests {
                input: Box::new(input),
                next_id: 1,
            }),
            unanswered: Mutex::default(),
            ended: AtomicBool::new(false),
        }
    }

    pub(super) fn has_ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }

    pub(super) fn requests(&self) -> MutexGuard<'_, Requests> {
        self.requests.lock().unwrap()
    }

    /// The requests not yet answered, held while one is admitted so the connection
    /// does not end in between.
    pub(super) fn unanswered(&self) -> MutexGuard<'_, HashMap<u64, Waiting>> {
        self.unanswered.lock().unwrap()
    }

    /// Write `line` to the server. The connection has ended when that fails, though
    /// its output may be read for a while yet, so the next request is not sent on it.
    pub(super) fn write(&self, requests: &mut Requests, line: &str) -> std::io::Result<()> {
        let written = requests.input.write_all(line.as_bytes());
        if written.is_err() {
            self.ended.store(true, Ordering::SeqCst);
        }

        written
    }

    /// Hand `answer` to the request `id` names, when one still waits.
    pub(super) fn answer(&self, id: u64, answer: Answer) {
        if let Some(waiting) = self.waiting_for(id) {
            waiting.answer(answer);
        }
    }

    /// Whether a request `id` names waits for its answer.
    pub(super) fn is_waited_for(&self, id: u64) -> bool {
        self.unanswered().contains_key(&id)
    }

    /// The request `id` names, which no longer waits once this has returned it.
    pub(super) fn waiting_for(&self, id: u64) -> Option<Waiting> {
        self.unanswered().remove(&id)
    }

    /// Mark the connection ended and reject every request still waiting on it. A
    /// request sent after this is rejected where it is sent, so none waits for an
    /// answer that cannot come.
    pub(super) fn end(&self, rejection: &Value) {
        let unanswered = {
            let mut unanswered = self.unanswered();
            self.ended.store(true, Ordering::SeqCst);
            std::mem::take(&mut *unanswered)
        };

        for waiting in unanswered.into_values() {
            waiting.answer(Err(rejection.clone()));
        }
    }
}
