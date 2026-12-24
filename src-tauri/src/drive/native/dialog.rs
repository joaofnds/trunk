//! The alert or sheet the app is showing.

use std::cell::OnceCell;
use std::ptr::NonNull;
use std::sync::{Mutex, mpsc};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{
    NSApplication, NSButton, NSTextField, NSView, NSWindowWillBeginSheetNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSOperationQueue};
use serde_json::{Value, json};

use super::main_thread::{MAIN_DEADLINE, on_main};
use crate::drive::Result;

/// Requests waiting for a dialog, released when a window begins a sheet.
static AWAITING_SHEET: Mutex<Vec<mpsc::Sender<()>>> = Mutex::new(Vec::new());

thread_local! {
    /// The observer that releases `AWAITING_SHEET`, registered on the main
    /// thread the first time a request waits, and kept for the app's life.
    static SHEET_OBSERVER: OnceCell<Retained<ProtocolObject<dyn NSObjectProtocol>>> =
        const { OnceCell::new() };
}

/// Returns once a dialog shows: at once when one is up, or else when a window
/// next begins a sheet, which is how the dialog plugin shows its message.
fn await_dialog() -> Result<()> {
    let (sender, receiver) = mpsc::channel();
    on_main(move |main| {
        if showing_dialog(main).is_ok() {
            let _ = sender.send(());
            return;
        }

        SHEET_OBSERVER.with(|observer| {
            observer.get_or_init(observe_sheets);
        });
        AWAITING_SHEET
            .lock()
            .expect("the sheet waiters lock")
            .push(sender);
    })?;
    receiver
        .recv_timeout(MAIN_DEADLINE)
        .map_err(|_| "no dialog showed".into())
}

fn observe_sheets() -> Retained<ProtocolObject<dyn NSObjectProtocol>> {
    let release = RcBlock::new(|_: NonNull<NSNotification>| {
        for waiting in AWAITING_SHEET
            .lock()
            .expect("the sheet waiters lock")
            .drain(..)
        {
            let _ = waiting.send(());
        }
    });
    // SAFETY: the name is AppKit's own constant, no object filters it, and the
    // block runs on the main queue, where it touches only the waiters' lock.
    unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSWindowWillBeginSheetNotification),
            None,
            Some(&NSOperationQueue::mainQueue()),
            &release,
        )
    }
}

/// The texts and button titles of the dialog the app is showing, or of the
/// one it shows next, waiting up to the main thread's deadline for it.
pub(crate) fn alert() -> Result<Value> {
    await_dialog()?;
    on_main(|main| {
        let content = showing_dialog(main)?;

        let mut texts = Vec::new();
        let mut buttons = Vec::new();
        for view in descendants(&content) {
            if let Some(button) = view.downcast_ref::<NSButton>() {
                buttons.push(button.title().to_string());
            } else if let Some(field) = view.downcast_ref::<NSTextField>() {
                texts.push(field.stringValue().to_string());
            }
        }
        Ok(json!({ "texts": texts, "buttons": buttons }))
    })?
}

/// Presses the showing dialog's button titled `title`.
pub(crate) fn press(title: String) -> Result<Value> {
    on_main(move |main| {
        let content = showing_dialog(main)?;

        let button = descendants(&content)
            .into_iter()
            .find_map(|view| {
                view.downcast_ref::<NSButton>()
                    .filter(|button| button.title().to_string() == title)
                    .map(Message::retain)
            })
            .ok_or_else(|| format!("no button titled {title}"))?;
        // SAFETY: a click with no sender is what a key equivalent sends.
        unsafe { button.performClick(None) };
        Ok(Value::Null)
    })?
}

/// The content of the dialog on screen: the window a modal loop runs, or else
/// a sheet attached to one of the app's windows, which is how the dialog
/// plugin's asynchronous message dialog shows without a modal loop.
fn showing_dialog(main: MainThreadMarker) -> Result<Retained<NSView>> {
    let app = NSApplication::sharedApplication(main);
    let window = app
        .modalWindow()
        .or_else(|| {
            app.windows()
                .iter()
                .find_map(|window| window.attachedSheet())
        })
        .ok_or("no dialog is showing")?;

    window
        .contentView()
        .ok_or_else(|| "the dialog is empty".into())
}

fn descendants(root: &NSView) -> Vec<Retained<NSView>> {
    let mut found = Vec::new();
    let mut pending = vec![root.retain()];
    while let Some(view) = pending.pop() {
        pending.extend(view.subviews().iter());
        found.push(view);
    }
    found
}
