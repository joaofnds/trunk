//! Where the window may go: Trunk's own pages, and nowhere else.

#[cfg(not(feature = "drive"))]
use tauri_plugin_opener::OpenerExt;

/// Navigation guard: any off-origin link (a rendered-markdown `<a href>`, say) is
/// cancelled in-app and handed to the OS browser via the opener. This is the
/// authoritative link boundary: even if the sanitizer ever let a dangerous href
/// through, the webview still can't be navigated away from the app.
pub(crate) fn guard<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("navigation-guard")
        .on_navigation(|webview, url| {
            if is_internal_url(url) {
                return true;
            }
            if matches!(url.scheme(), "http" | "https" | "mailto" | "tel") {
                open_outside(webview, url);
            }
            false
        })
        .build()
}

#[cfg(not(feature = "drive"))]
fn open_outside<R: tauri::Runtime>(webview: &tauri::Webview<R>, url: &tauri::Url) {
    let _ = webview.opener().open_url(url.to_string(), None::<&str>);
}

/// A drive instance never reaches the user's browser. A link the page handled
/// itself is read with the client's `links`, and one that got past it is a
/// defect, so it says so.
#[cfg(feature = "drive")]
fn open_outside<R: tauri::Runtime>(_webview: &tauri::Webview<R>, url: &tauri::Url) {
    eprintln!("drive: the page let a link to {url} navigate");
}

/// Internal origins the webview may navigate to in-app: the Tauri/IPC schemes
/// and the dev/prod localhost origins. `trunk-asset` is intentionally excluded, because
/// it is a fetchable image subresource, never a navigable document (a top-level
/// nav to an `.svg` would otherwise execute its embedded script outside the CSP).
fn is_internal_url(url: &tauri::Url) -> bool {
    match url.scheme() {
        "tauri" | "ipc" => true,
        "http" | "https" => matches!(
            url.host_str(),
            Some("localhost" | "tauri.localhost" | "ipc.localhost")
        ),
        _ => false,
    }
}
