//! Turns of the mouse wheel over the page.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{msg_send, sel};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSWindow};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGEvent, CGScrollEventUnit};
use objc2_foundation::NSProcessInfo;
use serde::Deserialize;
use serde_json::Value;

use super::main_thread::{WebViewAddress, on_main};
use super::mouse::in_window;
use super::window::open_window;
use crate::drive::Result;

/// A turn at a point of the page, in CSS pixels from its top left, by the pixels
/// the page under it scrolls right and down.
#[derive(Clone, Copy, Deserialize)]
pub(crate) struct Turn {
    x: f64,
    y: f64,
    dx: i32,
    dy: i32,
}

/// Turns the wheel over the page. `WebKit` tells the page of it later, so the
/// caller waits for the page to say it heard.
pub(crate) fn turn_wheel(webview: WebViewAddress, turn: Turn) -> Result<Value> {
    on_main(move |main| {
        let view = webview.webview(main);
        let window = open_window(view)?;
        let at = in_window(view, turn.x, turn.y);
        let wheel = event(&window, at, turn)?;

        view.scrollWheel(&wheel);
        Ok(Value::Null)
    })?
}

fn event(window: &NSWindow, at: CGPoint, turn: Turn) -> Result<Retained<NSEvent>> {
    let wheel =
        CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 2, -turn.dy, -turn.dx, 0)
            .ok_or("CoreGraphics made no wheel event")?;
    CGEvent::set_location(Some(&wheel), on_screen(window, at)?);

    let wheel = NSEvent::eventWithCGEvent(&wheel).ok_or("AppKit made no wheel event")?;
    let relative = sel!(_eventRelativeToWindow:);
    if !wheel.respondsToSelector(relative) {
        return Err("this AppKit has no _eventRelativeToWindow:".into());
    }
    // SAFETY: NSEvent answered that it responds to this selector, which takes a
    // window and returns the event with its location in that window.
    let wheel: Option<Retained<NSEvent>> =
        unsafe { msg_send![&wheel, _eventRelativeToWindow: window as &AnyObject] };
    wheel.ok_or_else(|| "the wheel event is in no window".into())
}

/// Where a point of the window is on the screen as `CoreGraphics` counts it, read
/// off a mouse event `AppKit` places there.
fn on_screen(window: &NSWindow, at: CGPoint) -> Result<CGPoint> {
    let placed = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        NSEventType::MouseMoved,
        at,
        NSEventModifierFlags::empty(),
        NSProcessInfo::processInfo().systemUptime(),
        window.windowNumber(),
        None,
        0,
        0,
        0.0,
    )
    .ok_or("AppKit made no mouse event")?;
    let placed = placed.CGEvent().ok_or("the mouse event has no CGEvent")?;

    Ok(CGEvent::location(Some(&placed)))
}
