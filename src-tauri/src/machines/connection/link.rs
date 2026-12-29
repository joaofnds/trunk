use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use serde_json::Value;

use super::waiting::Waiting;
use crate::machines::Answer;
use crate::serve::wire::RequestId;

/// The end requests are written to and the requests not yet answered each have a lock of
/// their own, so an answer that arrives waits for no request being written. Whoever holds
/// both took the one on the requests first.
pub(super) struct Link {
    requests: Mutex<Requests>,
    unanswered: Mutex<HashMap<RequestId, Waiting>>,
    ended: AtomicBool,
}

pub(super) struct Requests {
    input: Box<dyn Write + Send>,
    next_id: u64,
}

impl Requests {
    pub(super) const fn take_id(&mut self) -> RequestId {
        let id = RequestId(self.next_id);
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

    /// Held while a request is admitted, so the connection does not end in between.
    pub(super) fn unanswered(&self) -> MutexGuard<'_, HashMap<RequestId, Waiting>> {
        self.unanswered.lock().unwrap()
    }

    /// The connection has ended when this fails, though its output may be read for a
    /// while yet, so the next request is not sent on it.
    pub(super) fn write(&self, requests: &mut Requests, line: &str) -> std::io::Result<()> {
        let written = requests.input.write_all(line.as_bytes());
        if written.is_err() {
            self.ended.store(true, Ordering::SeqCst);
        }

        written
    }

    pub(super) fn answer(&self, id: RequestId, answer: Answer) {
        if let Some(waiting) = self.waiting_for(id) {
            waiting.answer(answer);
        }
    }

    pub(super) fn is_waited_for(&self, id: RequestId) -> bool {
        self.unanswered().contains_key(&id)
    }

    pub(super) fn waiting_for(&self, id: RequestId) -> Option<Waiting> {
        self.unanswered().remove(&id)
    }

    /// A request sent after this is rejected where it is sent, so none waits for an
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
