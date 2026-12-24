//! The page half of the route, `src/drive.ts`: when it is ready, and what it answers.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, mpsc};
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;
use tauri::{AppHandle, Listener, Manager, Runtime};

use super::Result;
use super::native::{MAIN_DEADLINE, WebViewAddress};

const READY_EVENT: &str = "trunk-drive:ready";
const REPLY_EVENT: &str = "trunk-drive:reply";
/// Carries the type of an event the page has handled.
const HEARD_EVENT: &str = "trunk-drive:heard";
/// How long an evaluation may wait, once for the page to say it is ready and once
/// for its answer, before it is answered with a failure. Both waits together stay
/// under the client's 60s (scripts/drive/drive.ts), so the page never runs an
/// evaluation whose caller was already told it failed.
pub(super) const PAGE_DEADLINE: Duration = Duration::from_secs(25);

/// The main window's `WKWebView`, recorded once tauri creates it.
pub(super) static WEBVIEW: OnceLock<WebViewAddress> = OnceLock::new();

/// What the server knows of the page: whether it has said it is ready, and the
/// evaluations still waiting on its answer.
#[derive(Default)]
pub(super) struct Page {
    ready: Mutex<bool>,
    became_ready: Condvar,
    pending: Mutex<HashMap<u64, mpsc::Sender<PageReply>>>,
    next_id: AtomicU64,
    listening: Mutex<Vec<(&'static str, mpsc::Sender<()>)>>,
}

impl Page {
    /// Does `act`, then waits until the page has handled an event of type
    /// `event`, which the page tells of outside an evaluation, since an
    /// evaluation never runs while a dialog the event opened is showing.
    pub(super) fn hearing(
        &self,
        event: &'static str,
        act: impl FnOnce() -> Result<Value>,
    ) -> Result<Value> {
        let (sender, heard) = mpsc::channel();
        self.listening
            .lock()
            .expect("the listening lock")
            .push((event, sender));
        let value = act()?;

        heard
            .recv_timeout(MAIN_DEADLINE)
            .map_err(|_| format!("the page heard no {event}"))?;
        Ok(value)
    }

    fn tell(&self, event: &str) {
        self.listening
            .lock()
            .expect("the listening lock")
            .extract_if(.., |(awaited, _)| *awaited == event)
            .for_each(|(_, heard)| {
                let _ = heard.send(());
            });
    }

    fn mark_ready(&self) {
        *self.ready.lock().expect("the ready lock") = true;
        self.became_ready.notify_all();
    }

    fn wait_ready(&self) -> Result<()> {
        let ready = *self
            .became_ready
            .wait_timeout_while(
                self.ready.lock().expect("the ready lock"),
                PAGE_DEADLINE,
                |ready| !*ready,
            )
            .expect("the ready lock")
            .0;

        if ready {
            Ok(())
        } else {
            Err("the page never said it was ready".into())
        }
    }

    fn expect_reply(&self) -> (u64, mpsc::Receiver<PageReply>) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = mpsc::channel();
        self.pending
            .lock()
            .expect("the pending lock")
            .insert(id, sender);
        (id, receiver)
    }

    fn forget(&self, id: u64) {
        self.pending.lock().expect("the pending lock").remove(&id);
    }

    fn deliver(&self, reply: PageReply) {
        let sender = self
            .pending
            .lock()
            .expect("the pending lock")
            .remove(&reply.id);
        if let Some(sender) = sender {
            let _ = sender.send(reply);
        }
    }
}

pub(super) fn listen_to_page<R: Runtime>(app: &AppHandle<R>, page: &Arc<Page>) {
    let ready = Arc::clone(page);
    app.listen_any(READY_EVENT, move |_| ready.mark_ready());

    let hearing = Arc::clone(page);
    app.listen_any(HEARD_EVENT, move |event| {
        match serde_json::from_str::<String>(event.payload()) {
            Ok(event) => hearing.tell(&event),
            Err(e) => eprintln!("drive: the page heard something unreadable: {e}"),
        }
    });

    let replies = Arc::clone(page);
    app.listen_any(REPLY_EVENT, move |event| {
        match serde_json::from_str::<PageReply>(event.payload()) {
            Ok(reply) => replies.deliver(reply),
            Err(e) => eprintln!("drive: an unreadable page reply: {e}"),
        }
    });
}

/// The page's webview once the page is ready, since a request sent right after
/// launch arrives before the webview exists.
pub(super) fn loaded_webview(page: &Page) -> Result<WebViewAddress> {
    page.wait_ready()?;
    WEBVIEW
        .get()
        .copied()
        .ok_or_else(|| "the page is ready but its webview was never recorded".into())
}

/// Runs `js`, an expression, in the page and waits for the page to report its
/// awaited value, since the webview's own completion handler cannot carry a
/// Promise's result.
pub(super) fn evaluate<R: Runtime>(app: &AppHandle<R>, page: &Page, js: &str) -> Result<Value> {
    page.wait_ready()?;
    let webview = app
        .get_webview_window("main")
        .ok_or("the main window is gone")?;

    let (id, reply) = page.expect_reply();
    let source = serde_json::to_string(js).expect("a string serializes");
    if let Err(e) = webview.eval(format!("window.__trunkDrive.run({id}, {source})")) {
        page.forget(id);
        return Err(format!("eval: {e}").into());
    }

    let reply = reply.recv_timeout(PAGE_DEADLINE).map_err(|_| {
        page.forget(id);
        format!("the page did not answer in {}s", PAGE_DEADLINE.as_secs())
    })?;
    if reply.ok {
        Ok(reply.value)
    } else {
        Err(reply.error.into())
    }
}

#[derive(Deserialize)]
struct PageReply {
    id: u64,
    ok: bool,
    #[serde(default)]
    value: Value,
    #[serde(default)]
    error: String,
}
