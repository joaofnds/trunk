mod instance;
mod native;
mod page;
mod requests;

use std::sync::{Arc, Mutex};
use std::time::Instant;

use tauri::{AppHandle, Manager, Runtime, Webview, Window};
use trunk_git::environment::Environment;

use crate::idle::Idle;
use instance::{IDLE_LIMIT, INSTANCE_DIR};
use page::{Page, WEBVIEW};

pub(crate) use instance::let_go_at_exit;
pub(crate) use native::stand_apart;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub(crate) fn plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("trunk-drive")
        .setup(|app, _api| start(app).map_err(|error| -> Box<dyn std::error::Error> { error }))
        .on_webview_ready(|webview| record_webview(&webview))
        .on_window_ready(|window| keep_clear_of_the_user(&window))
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
        if let Err(error) = native::keep_drawing_when_covered(view) {
            eprintln!("drive: the page stops drawing while covered: {error}");
        }

        let _ = WEBVIEW.set(native::WebViewAddress(platform.inner().expose_provenance()));
    });
    if let Err(error) = recorded {
        eprintln!(
            "drive: the webview could not be reached, so snapshots fail and the page stops drawing while covered: {error}"
        );
    }
}

fn keep_clear_of_the_user<R: Runtime>(window: &Window<R>) {
    let target = window.clone();
    let kept = window.run_on_main_thread(move || match target.ns_window() {
        Ok(pointer) => {
            // SAFETY: tauri hands out the window's live NSWindow, and this
            // closure runs on the main thread AppKit requires.
            let ns_window: &objc2_app_kit::NSWindow = unsafe { &*pointer.cast() };
            ns_window.orderBack(None);
            ns_window.setIgnoresMouseEvents(true);
        }
        Err(error) => eprintln!("drive: the window could not be kept clear of the user: {error}"),
    });
    if let Err(error) = kept {
        eprintln!("drive: the window could not be kept clear of the user: {error}");
    }
}
