use std::borrow::Cow;

use tauri::http::header::{CONTENT_SECURITY_POLICY, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS};
use tauri::http::{Response, StatusCode};
use tauri::{AppHandle, Runtime};

use crate::{asset, machines};

/// The webview asks for each asset on the main thread, so the read runs on the blocking
/// pool.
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
        || asset::read(app, uri).map_err(|error| error.message),
        |there| there.map_err(|rejected| machines::said(&rejected)),
    );

    match read {
        Ok((bytes, mime)) => Response::builder()
            .status(StatusCode::OK)
            .header(CONTENT_TYPE, mime)
            // Custom-protocol responses don't inherit the app CSP: pin the declared
            // MIME and neuter any script an SVG might carry, so a served asset can't
            // execute as a document.
            .header(X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(CONTENT_SECURITY_POLICY, "script-src 'none'; sandbox")
            .body(Cow::Owned(bytes))
            .expect("building a byte-body response cannot fail"),
        Err(why) => {
            eprintln!("{uri} was not served: {why}");

            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header(CONTENT_TYPE, "text/plain")
                .body(Cow::Owned(why.into_bytes()))
                .expect("building a byte-body response cannot fail")
        }
    }
}
