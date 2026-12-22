use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use super::waiting::Waiting;
use crate::machines::Answer;

/// The end requests are written to, and the requests written and not yet answered.
pub(super) struct Link {
    pub(super) input: Box<dyn Write + Send>,
    pub(super) next_id: u64,
    pub(super) unanswered: HashMap<u64, Waiting>,
    /// Set once the server's output has ended, after which nothing is answered.
    pub(super) ended: Arc<AtomicBool>,
}

impl Link {
    pub(super) fn over(input: impl Write + Send + 'static) -> Self {
        Self {
            input: Box::new(input),
            next_id: 1,
            unanswered: HashMap::new(),
            ended: Arc::default(),
        }
    }
}

/// Hand `answer` to the request `id` names, when one still waits.
pub(super) fn answer(link: &Mutex<Link>, id: u64, answer: Answer) {
    if let Some(waiting) = waiting_for(link, id) {
        waiting.answer(answer);
    }
}

/// Whether a request `id` names waits for its answer.
pub(super) fn is_waited_for(link: &Mutex<Link>, id: u64) -> bool {
    link.lock().unwrap().unanswered.contains_key(&id)
}

/// The request `id` names, which no longer waits once this has returned it.
pub(super) fn waiting_for(link: &Mutex<Link>, id: u64) -> Option<Waiting> {
    link.lock().unwrap().unanswered.remove(&id)
}

/// Mark the connection ended and reject every request still waiting on it. A request
/// sent after this is rejected where it is sent, so none waits for an answer that
/// cannot come.
pub(super) fn end(link: &Mutex<Link>, rejection: &Value) {
    let unanswered = {
        let mut link = link.lock().unwrap();
        link.ended.store(true, Ordering::SeqCst);
        std::mem::take(&mut link.unanswered)
    };

    for waiting in unanswered.into_values() {
        waiting.answer(Err(rejection.clone()));
    }
}
