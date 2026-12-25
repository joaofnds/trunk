//! The drive route: a socket an agent's commands reach the running app through,
//! compiled only into the drive build (`just drive-build`) and never shipped.
//!
//! The instance owns one directory, named by `TRUNK_DRIVE_DIR`, which must be
//! private to the user. The socket lives there, and a peer whose uid is not the
//! user's is refused. Each connection carries one JSON request line and gets one
//! JSON reply, then closes. The page half, `src/drive.ts`, answers evaluations
//! and says when it is ready.

mod instance;
mod native;
mod page;
mod requests;

use std::sync::{Arc, Mutex};
use std::time::Instant;

use tauri::{AppHandle, Manager, Runtime, Webview, Window};
use trunk_git::environment::Environment;

pub(crate) use instance::let_go_at_exit;
use instance::{IDLE_LIMIT, INSTANCE_DIR};
pub(crate) use native::stand_apart;
use page::{Page, WEBVIEW};

use crate::idle::Idle;

/// The reply to a request is the only reader of a failure, and it reads the words, so a
/// failure needs no type of its own.
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// The drive route's plugin: it opens the socket at setup and keeps the window
/// behind every other one, so a launch never covers the user's work.
pub(crate) fn plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("trunk-drive")
        .setup(|app, _api| start(app).map_err(|error| error as Box<dyn std::error::Error>))
        .on_webview_ready(|webview| record_webview(&webview))
        .on_window_ready(|window| order_back(&window))
        .build()
}

#[expect(clippy::disallowed_methods, reason = "the instance starts here")]
fn start<R: Runtime>(app: &AppHandle<R>) -> Result<()> {
    let environment = app.state::<Environment>();
    let dir = instance::instance_dir(&environment)?;
    // Without it the prefs and review store fall back to the app data dir
    // under HOME, which every drive instance would share.
    if environment.value("TRUNK_DATA_DIR").is_none() {
        return Err(
            "the drive build needs TRUNK_DATA_DIR, the instance's own data directory".into(),
        );
    }

    let _ = INSTANCE_DIR.set(dir.clone());
    let page = Arc::new(Page::default());
    page::listen_to_page(app, &page);
    let idle = Arc::new(Mutex::new(Idle::new(IDLE_LIMIT, Instant::now())));
    requests::serve(app.clone(), &dir, page, Arc::clone(&idle))?;
    instance::quit_when_idle(app.clone(), idle);
    Ok(())
}

fn record_webview<R: Runtime>(webview: &Webview<R>) {
    let recorded = webview.with_webview(|platform| {
        // SAFETY: wry hands out its live WKWebView, and with_webview runs
        // this closure on the main thread AppKit requires.
        let view: &objc2_web_kit::WKWebView = unsafe { &*platform.inner().cast() };
        if let Err(e) = native::keep_drawing_when_covered(view) {
            eprintln!("drive: the page stops drawing while covered: {e}");
        }

        let _ = WEBVIEW.set(native::WebViewAddress(platform.inner() as usize));
    });
    if let Err(e) = recorded {
        eprintln!(
            "drive: the webview could not be reached, so snapshots fail and the page stops drawing while covered: {e}"
        );
    }
}

fn order_back<R: Runtime>(window: &Window<R>) {
    let target = window.clone();
    let ordered = window.run_on_main_thread(move || match target.ns_window() {
        Ok(ptr) => {
            // SAFETY: tauri hands out the window's live NSWindow, and this
            // closure runs on the main thread AppKit requires.
            let ns_window: &objc2_app_kit::NSWindow = unsafe { &*ptr.cast() };
            ns_window.orderBack(None);
        }
        Err(e) => eprintln!("drive: the window could not be ordered back: {e}"),
    });
    if let Err(e) = ordered {
        eprintln!("drive: the window could not be ordered back: {e}");
    }
}
