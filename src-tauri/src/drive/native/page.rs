//! The page's own drawing: whether it draws while covered, and what it shows.

use std::path::Path;
use std::sync::{Mutex, mpsc};

use block2::RcBlock;
use objc2::runtime::NSObjectProtocol;
use objc2::{msg_send, sel};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSWindowOcclusionState};
use objc2_foundation::{NSDictionary, NSError};
use objc2_web_kit::WKWebView;
use serde_json::{Value, json};

use super::main_thread::{MAIN_DEADLINE, WebViewAddress, on_main};
use crate::drive::Result;

/// Keeps the page drawing while other windows cover the drive window, which is
/// where the drive window always sits. `WebKit` otherwise reports a covered page
/// hidden and runs no animation frame, so a transition never finishes: an
/// element entering is drawn at its first frame, one leaving stays on the page,
/// and a snapshot shows neither as the user would see it.
pub(crate) fn keep_drawing_when_covered(webview: &WKWebView) -> Result<()> {
    let switch = sel!(_setWindowOcclusionDetectionEnabled:);
    if !webview.respondsToSelector(switch) {
        return Err("this WebKit has no _setWindowOcclusionDetectionEnabled:".into());
    }

    // SAFETY: WKWebView answered that it responds to this selector, which takes
    // one BOOL and returns nothing.
    let () = unsafe { msg_send![webview, _setWindowOcclusionDetectionEnabled: false] };
    Ok(())
}

/// Whether the page keeps drawing while covered, which is false when
/// `keep_drawing_when_covered` failed, and whether other windows cover the
/// drive window now.
pub(crate) fn drawing(webview: WebViewAddress) -> Result<Value> {
    on_main(move |main| {
        let webview = webview.webview(main);
        let window = webview.window().ok_or("the page has no window")?;

        Ok(json!({
            "whileCovered": !detects_occlusion(webview)?,
            "covered": !window.occlusionState().contains(NSWindowOcclusionState::Visible),
        }))
    })?
}

fn detects_occlusion(webview: &WKWebView) -> Result<bool> {
    let reading = sel!(_windowOcclusionDetectionEnabled);
    if !webview.respondsToSelector(reading) {
        return Err("this WebKit has no _windowOcclusionDetectionEnabled".into());
    }

    // SAFETY: WKWebView answered that it responds to this selector, which takes
    // nothing and returns a BOOL.
    Ok(unsafe { msg_send![webview, _windowOcclusionDetectionEnabled] })
}

/// Writes a PNG of what the page shows to `path`, and answers its size.
pub(crate) fn snapshot(webview: WebViewAddress, path: &Path) -> Result<Value> {
    let (sender, receiver) = mpsc::channel();
    on_main(move |main| {
        let webview = webview.webview(main);
        let sender = Mutex::new(Some(sender));
        let done = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
            let Some(sender) = sender.lock().expect("the sender lock").take() else {
                return;
            };
            // SAFETY: WebKit passes either a live image or a live error.
            let result = match unsafe { (image.as_ref(), error.as_ref()) } {
                (Some(image), _) => png(image),
                (None, Some(error)) => Err(error.localizedDescription().to_string().into()),
                (None, None) => Err("WebKit returned no snapshot".into()),
            };
            let _ = sender.send(result);
        });
        // SAFETY: called on the main thread with a configuration of None, which
        // asks for the whole visible page.
        unsafe { webview.takeSnapshotWithConfiguration_completionHandler(None, &done) };
    })?;

    let (bytes, width, height) = receiver
        .recv_timeout(MAIN_DEADLINE)
        .map_err(|_| "WebKit did not finish the snapshot")??;
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(json!({ "path": path, "width": width, "height": height }))
}

fn png(image: &NSImage) -> Result<(Vec<u8>, isize, isize)> {
    let tiff = image
        .TIFFRepresentation()
        .ok_or("the snapshot has no bitmap")?;
    let bitmap = NSBitmapImageRep::imageRepWithData(&tiff).ok_or("the snapshot has no bitmap")?;
    // SAFETY: an empty property dictionary is a valid PNG encoding request.
    let data = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .ok_or("the snapshot did not encode as PNG")?;

    Ok((data.to_vec(), bitmap.pixelsWide(), bitmap.pixelsHigh()))
}
