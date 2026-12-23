//! What the window gets for a `trunk-asset://` URL.

use std::borrow::Cow;

use tauri::http::header::{CONTENT_SECURITY_POLICY, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS};
use tauri::http::{Response, StatusCode};
use tauri::{AppHandle, Runtime};

use crate::{commands, machines};

/// Serve a `trunk-asset://` request from the repository the URL names.
///
/// The repository is on this machine or another. The webview asks for each one on
/// the main thread, so the read runs on the blocking pool and a large image never
/// holds up the interface.
///
/// # Panics
///
/// Panics when a lock on the open repositories or on the machines is poisoned.
#[must_use]
pub fn serve_trunk_asset<R: Runtime>(
    app: &AppHandle<R>,
    uri: &str,
) -> Response<Cow<'static, [u8]>> {
    let read = machines::asset(app, uri).map_or_else(
        || commands::markdown::resolve_trunk_asset(app, uri).ok(),
        Result::ok,
    );

    match read {
        Some((bytes, mime)) => Response::builder()
            .status(StatusCode::OK)
            .header(CONTENT_TYPE, mime)
            // Custom-protocol responses don't inherit the app CSP: pin the
            // declared MIME (no content sniffing) and neuter any script an
            // SVG might carry, so a served asset can't execute as a document.
            .header(X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(CONTENT_SECURITY_POLICY, "script-src 'none'; sandbox")
            .body(Cow::Owned(bytes))
            .expect("building a byte-body response cannot fail"),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Cow::Borrowed(&b""[..]))
            .expect("building an empty response cannot fail"),
    }
}
