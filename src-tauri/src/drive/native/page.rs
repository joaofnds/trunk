use std::path::Path;
use std::sync::{Mutex, mpsc};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{AnyThread, msg_send, sel};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSWindowOcclusionState};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGImage, CGRectNull, CGWindowImageOption, CGWindowListOption};
use objc2_foundation::{NSDictionary, NSError};
use objc2_web_kit::WKWebView;
use serde_json::{Value, json};

use super::main_thread::{MAIN_DEADLINE, WebViewAddress, on_main};
use super::window::window_of;
use crate::drive::Result;
use crate::webkit_feature::WebKitFeature;

/// `WebKit` otherwise reports a covered page hidden and runs no animation frame, so a
/// transition never finishes: an element entering is drawn at its first frame, one
/// leaving stays on the page, and a snapshot shows neither as the user would see it.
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

pub(crate) fn drawing(webview: WebViewAddress) -> Result<Value> {
    on_main(move |main| {
        let webview = webview.webview(main);
        let window = window_of(webview)?;

        Ok(json!({
            "drawsWhileCovered": !detects_occlusion(webview)?,
            "covered": !window.occlusionState().contains(NSWindowOcclusionState::Visible),
        }))
    })?
}

/// Whether the page's `WebKit` has the feature of that name on, or null where it lists none.
pub(crate) fn feature(webview: WebViewAddress, name: String) -> Result<Value> {
    on_main(move |main| {
        // SAFETY: called on the main thread, on the live page's own view.
        let preferences = unsafe { webview.webview(main).configuration().preferences() };

        json!(WebKitFeature::named(main, &name).and_then(|feature| feature.is_on(&preferences)))
    })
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
                (Some(image), _) => bitmap(image).and_then(|bitmap| png(&bitmap)),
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
        .map_err(|error| format!("WebKit did not finish the snapshot: {error}"))??;
    std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;

    Ok(json!({ "path": path, "width": width, "height": height }))
}

/// The page as the window shows it now, pixels the page has not redrawn since they
/// went stale and the selection included. A snapshot draws the page anew and leaves
/// the selection out.
#[expect(
    deprecated,
    reason = "its successor, ScreenCaptureKit, needs the Screen Recording grant even for a window of one's own"
)]
pub(crate) fn capture(webview: WebViewAddress, path: &Path) -> Result<Value> {
    let (bytes, width, height) = on_main(move |main| {
        let view = webview.webview(main);
        let window = window_of(view)?;
        let number = u32::try_from(window.windowNumber())?;
        // SAFETY: a null rectangle asks for the window's own bounds.
        let image = unsafe {
            objc2_core_graphics::CGWindowListCreateImage(
                CGRectNull,
                CGWindowListOption::OptionIncludingWindow,
                number,
                CGWindowImageOption::BoundsIgnoreFraming | CGWindowImageOption::BestResolution,
            )
        }
        .ok_or("the window server gave no image of the window")?;

        let frame = window.frame();
        let page = view.convertRect_toView(view.bounds(), None);
        let scale = window.backingScaleFactor();
        let shown = CGRect::new(
            CGPoint::new(
                page.origin.x * scale,
                (frame.size.height - page.origin.y - page.size.height) * scale,
            ),
            CGSize::new(page.size.width * scale, page.size.height * scale),
        );
        let image = CGImage::with_image_in_rect(Some(&image), shown)
            .ok_or("the page is outside its window")?;

        png(&NSBitmapImageRep::initWithCGImage(
            NSBitmapImageRep::alloc(),
            &image,
        ))
    })??;

    std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;

    Ok(json!({ "path": path, "width": width, "height": height }))
}

fn bitmap(image: &NSImage) -> Result<Retained<NSBitmapImageRep>> {
    let tiff = image
        .TIFFRepresentation()
        .ok_or("the snapshot has no bitmap")?;
    NSBitmapImageRep::imageRepWithData(&tiff).ok_or_else(|| "the snapshot has no bitmap".into())
}

fn png(bitmap: &NSBitmapImageRep) -> Result<(Vec<u8>, isize, isize)> {
    // SAFETY: an empty property dictionary is a valid PNG encoding request.
    let data = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .ok_or("the image did not encode as PNG")?;

    Ok((data.to_vec(), bitmap.pixelsWide(), bitmap.pixelsHigh()))
}
