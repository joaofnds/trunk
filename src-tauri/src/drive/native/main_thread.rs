use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_foundation::NSOperationQueue;
use objc2_web_kit::WKWebView;

use crate::drive::Result;

/// How long a request may wait on the main thread before it is answered with a
/// failure, which is the answer a probe needs when the main thread is stuck.
pub(crate) const MAIN_DEADLINE: Duration = Duration::from_secs(10);

/// The page's `WKWebView`, as the address tauri reports. It lives as long as the
/// main window, which the app never closes while it runs.
#[derive(Clone, Copy)]
pub(crate) struct WebViewAddress(pub usize);

impl WebViewAddress {
    pub(super) const fn webview(self, _main: MainThreadMarker) -> &'static WKWebView {
        // SAFETY: the address is the live WKWebView, which outlives every
        // request, and AppKit objects are read on the main thread alone.
        unsafe { &*(self.0 as *const WKWebView) }
    }
}

pub(super) fn on_main<T: Send + 'static>(
    work: impl FnOnce(MainThreadMarker) -> T + Send + 'static,
) -> Result<T> {
    let (sender, receiver) = mpsc::channel();
    let work = Mutex::new(Some(work));
    // A request answered as failed must not run later, or a press the agent was
    // told failed would click the button after all.
    let abandoned = Arc::new(AtomicBool::new(false));
    let skip = Arc::clone(&abandoned);
    let block = RcBlock::new(move || {
        if skip.load(Ordering::SeqCst) {
            return;
        }
        let Some(work) = work.lock().expect("the work lock").take() else {
            return;
        };
        let main = MainThreadMarker::new().expect("the main queue runs on the main thread");
        let _ = sender.send(work(main));
    });

    // SAFETY: the block owns everything it touches and may run on any thread
    // the queue picks, which for the main queue is the main thread.
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&block) };
    receiver.recv_timeout(MAIN_DEADLINE).map_err(|_| {
        abandoned.store(true, Ordering::SeqCst);
        "the main thread did not run the request".into()
    })
}
