//! The drive window's size, and its standing as the active window, which macOS
//! never gives it because the app never becomes active.

use std::sync::atomic::{AtomicBool, Ordering};

use objc2::rc::Retained;
use objc2::runtime::{Bool, Imp, Sel};
use objc2::{ClassType, sel};
use objc2_app_kit::{
    NSApplication, NSWindow, NSWindowDidBecomeKeyNotification, NSWindowDidResignKeyNotification,
};
use objc2_foundation::{NSNotificationCenter, NSSize};
use objc2_web_kit::WKWebView;
use serde_json::Value;

use super::main_thread::{WebViewAddress, on_main};
use crate::drive::Result;

static ACTIVE: AtomicBool = AtomicBool::new(true);

/// Has the app take its window for the active one, so the page has the focus,
/// draws its carets and hover states, and answers the pointer as it does for a
/// user in front of it, and so the Edit menu acts on it. The user's own active
/// window stays what it is.
pub(crate) fn stand_as_active() {
    let is_key = NSWindow::class()
        .instance_method(sel!(isKeyWindow))
        .expect("AppKit has always had isKeyWindow");
    let key = NSApplication::class()
        .instance_method(sel!(keyWindow))
        .expect("AppKit has always had keyWindow");

    // SAFETY: each replacement has the receiver, selector and return type of the
    // method it replaces, and runs where AppKit asks, on the main thread.
    unsafe {
        is_key.set_implementation(std::mem::transmute::<IsKeyWindow, Imp>(answer_key));
        key.set_implementation(std::mem::transmute::<KeyWindow, Imp>(active_window));
    }
}

type IsKeyWindow = extern "C-unwind" fn(&NSWindow, Sel) -> Bool;

extern "C-unwind" fn answer_key(window: &NSWindow, _selector: Sel) -> Bool {
    Bool::new(is_active() && !window.isSheet())
}

type KeyWindow = extern "C-unwind" fn(&NSApplication, Sel) -> *mut NSWindow;

extern "C-unwind" fn active_window(app: &NSApplication, _selector: Sel) -> *mut NSWindow {
    let active = app.windows().iter().find(|window| window.isKeyWindow());
    active.map_or(std::ptr::null_mut(), Retained::autorelease_return)
}

/// The page's window, refused while a dialog holds it, since no click or key a
/// user makes reaches the page then.
pub(super) fn open_window(view: &WKWebView) -> Result<Retained<NSWindow>> {
    let window = view.window().ok_or("the page has no window")?;
    if window.attachedSheet().is_some() {
        return Err(
            "a dialog holds the window; read it with alert and answer it with press".into(),
        );
    }
    Ok(window)
}

pub(crate) fn is_active() -> bool {
    ACTIVE.load(Ordering::SeqCst)
}

/// Brings the window forward or sends it behind another app's, as the page
/// knows it, and moves nothing on the screen.
pub(crate) fn set_active(webview: WebViewAddress, active: bool) -> Result<Value> {
    on_main(move |main| {
        let window = webview
            .webview(main)
            .window()
            .ok_or("the page has no window")?;
        ACTIVE.store(active, Ordering::SeqCst);

        // SAFETY: both names are AppKit's own constants, posted for the window
        // they are about, as AppKit posts them.
        unsafe {
            let name = if active {
                NSWindowDidBecomeKeyNotification
            } else {
                NSWindowDidResignKeyNotification
            };
            NSNotificationCenter::defaultCenter().postNotificationName_object(name, Some(&window));
        }
        Ok(Value::Null)
    })?
}

/// Gives the page `width` by `height` points, and refuses less than a user can
/// drag the window to.
pub(crate) fn resize(webview: WebViewAddress, width: f64, height: f64) -> Result<Value> {
    on_main(move |main| {
        let window = webview
            .webview(main)
            .window()
            .ok_or("the page has no window")?;
        let least = window.contentMinSize();
        if width < least.width || height < least.height {
            return Err(format!(
                "the window is never smaller than {} by {}",
                least.width, least.height
            )
            .into());
        }

        window.setContentSize(NSSize::new(width, height));
        Ok(Value::Null)
    })?
}
