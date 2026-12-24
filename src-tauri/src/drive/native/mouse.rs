//! Mouse events given to the page, which meets them as it meets a real mouse:
//! trusted, aimed at whatever is drawn under the point, and with the page's
//! hover state following them. The user's own pointer never moves.

use std::ffi::c_float;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, mpsc};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, Imp, NSObjectProtocol, Sel};
use objc2::{ClassType, msg_send, sel};
use objc2_app_kit::{NSEvent, NSEventType, NSWindow};
use objc2_core_graphics::{CGEvent, CGEventField};
use objc2_foundation::{NSPoint, NSProcessInfo, NSUInteger};
use objc2_web_kit::WKWebView;
use serde::Deserialize;
use serde_json::Value;

use super::key::held_flags;
use super::main_thread::{MAIN_DEADLINE, WebViewAddress, on_main};
use super::window::open_window;
use crate::drive::Result;
use crate::drive_key::Held;

/// One mouse event, at a point of the page in CSS pixels from its top left.
#[derive(Clone, Copy, Deserialize)]
pub(crate) struct MouseStep {
    #[serde(flatten)]
    act: Act,
    x: f64,
    y: f64,
    #[serde(default)]
    held: Held,
}

/// `clicks` counts the presses of one multiple click, so the second press of a
/// double click carries 2.
#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "act", rename_all = "kebab-case")]
enum Act {
    Move,
    Down { button: Button, clicks: isize },
    Drag { button: Button },
    Up { button: Button, clicks: isize },
}

impl Act {
    const fn button(self) -> Option<Button> {
        match self {
            Self::Move => None,
            Self::Down { button, .. } | Self::Drag { button } | Self::Up { button, .. } => {
                Some(button)
            }
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Button {
    Left,
    Middle,
}

impl Button {
    /// Its bit in `+[NSEvent pressedMouseButtons]`.
    const fn bit(self) -> usize {
        match self {
            Self::Left => 1,
            Self::Middle => 1 << 2,
        }
    }
}

/// Its button number in `NSEvent`.
const MIDDLE_BUTTON: i64 = 2;

/// Gives the page each step, the next once the page has handled the one before.
pub(crate) fn mouse(webview: WebViewAddress, steps: Vec<MouseStep>) -> Result<Value> {
    for step in steps {
        if let Err(e) = give(webview, step) {
            HELD.store(0, Ordering::SeqCst);
            return Err(e);
        }
    }
    Ok(Value::Null)
}

fn give(webview: WebViewAddress, step: MouseStep) -> Result<()> {
    let (sender, handled) = mpsc::channel();
    on_main(move |main| {
        let view = webview.webview(main);
        let window = open_window(view)?;
        let event = event(view, &window, step)?;

        send(view, step.act, &event)?;
        after_pending_mouse_events(view, sender)
    })??;

    handled
        .recv_timeout(MAIN_DEADLINE)
        .map_err(|_| "the page did not handle the mouse event".into())
}

fn send(view: &WKWebView, act: Act, event: &NSEvent) -> Result<()> {
    match act {
        Act::Move => simulate_move(view, event)?,
        Act::Down { button, .. } => {
            HELD.fetch_or(button.bit(), Ordering::SeqCst);
            match button {
                Button::Left => view.mouseDown(event),
                Button::Middle => view.otherMouseDown(event),
            }
        }
        Act::Drag { button } => match button {
            Button::Left => view.mouseDragged(event),
            Button::Middle => view.otherMouseDragged(event),
        },
        Act::Up { button, .. } => {
            HELD.fetch_and(!button.bit(), Ordering::SeqCst);
            match button {
                Button::Left => view.mouseUp(event),
                Button::Middle => view.otherMouseUp(event),
            }
        }
    }
    Ok(())
}

/// `mouseMoved:` leaves the page without the move, since the view hears moves
/// from its own tracking of the real pointer. `WebKit` keeps this selector for
/// tests that move a pointer of their own.
fn simulate_move(view: &WKWebView, event: &NSEvent) -> Result<()> {
    let simulate = sel!(_simulateMouseMove:);
    if !view.respondsToSelector(simulate) {
        return Err("this WebKit has no _simulateMouseMove:".into());
    }

    // SAFETY: WKWebView answered that it responds to this selector, which takes
    // one NSEvent and returns nothing.
    let () = unsafe { msg_send![view, _simulateMouseMove: event] };
    Ok(())
}

fn after_pending_mouse_events(view: &WKWebView, handled: mpsc::Sender<()>) -> Result<()> {
    let wait = sel!(_doAfterProcessingAllPendingMouseEvents:);
    if !view.respondsToSelector(wait) {
        return Err("this WebKit has no _doAfterProcessingAllPendingMouseEvents:".into());
    }

    let handled = Mutex::new(handled);
    let done = RcBlock::new(move || {
        let _ = handled.lock().expect("the handled lock").send(());
    });
    // SAFETY: WKWebView answered that it responds to this selector, which takes
    // a block of no arguments and copies it.
    let () = unsafe { msg_send![view, _doAfterProcessingAllPendingMouseEvents: &*done] };
    Ok(())
}

fn event(view: &WKWebView, window: &NSWindow, step: MouseStep) -> Result<Retained<NSEvent>> {
    let (kind, clicks) = match step.act {
        Act::Move => (NSEventType::MouseMoved, 0),
        Act::Down { button, clicks } => match button {
            Button::Left => (NSEventType::LeftMouseDown, clicks),
            Button::Middle => (NSEventType::OtherMouseDown, clicks),
        },
        Act::Drag { button } => match button {
            Button::Left => (NSEventType::LeftMouseDragged, 1),
            Button::Middle => (NSEventType::OtherMouseDragged, 1),
        },
        Act::Up { button, clicks } => match button {
            Button::Left => (NSEventType::LeftMouseUp, clicks),
            Button::Middle => (NSEventType::OtherMouseUp, clicks),
        },
    };
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind,
        in_window(view, step.x, step.y),
        held_flags(step.held),
        NSProcessInfo::processInfo().systemUptime(),
        window.windowNumber(),
        None,
        0,
        clicks,
        PRESSED_FULLY,
    )
    .ok_or("AppKit made no mouse event")?;

    match step.act.button() {
        Some(Button::Middle) => middle(&event),
        Some(Button::Left) | None => Ok(event),
    }
}

/// Where a point of the page, in CSS pixels from its top left, is in its window.
pub(super) fn in_window(view: &WKWebView, x: f64, y: f64) -> NSPoint {
    // SAFETY: read on the main thread, where every caller holds the view.
    let zoom = unsafe { view.pageZoom() };
    view.convertPoint_toView(NSPoint::new(x * zoom, y * zoom), None)
}

const PRESSED_FULLY: c_float = 1.0;

/// `event` as one of the middle button, whose number `NSEvent` has no way to
/// set.
fn middle(event: &NSEvent) -> Result<Retained<NSEvent>> {
    let core = event.CGEvent().ok_or("the mouse event has no CGEvent")?;
    CGEvent::set_integer_value_field(
        Some(&core),
        CGEventField::MouseEventButtonNumber,
        MIDDLE_BUTTON,
    );

    NSEvent::eventWithCGEvent(&core).ok_or_else(|| "AppKit made no middle button event".into())
}

/// The buttons the drive holds down, as `+[NSEvent pressedMouseButtons]` counts
/// them.
static HELD: AtomicUsize = AtomicUsize::new(0);

/// Has the app read the drive's own buttons as the ones held, where `WebKit`
/// would otherwise give the page the real mouse's in every event's `buttons`.
pub(crate) fn hold_own_buttons() {
    let pressed = NSEvent::class()
        .class_method(sel!(pressedMouseButtons))
        .expect("AppKit has had pressedMouseButtons since macOS 10.6");

    // SAFETY: `held_buttons` has the receiver, selector and return type of the
    // method it replaces, and reads one atomic.
    unsafe {
        pressed.set_implementation(std::mem::transmute::<PressedButtons, Imp>(held_buttons));
    }
}

type PressedButtons = extern "C-unwind" fn(&AnyClass, Sel) -> NSUInteger;

extern "C-unwind" fn held_buttons(_class: &AnyClass, _selector: Sel) -> NSUInteger {
    HELD.load(Ordering::SeqCst)
}
