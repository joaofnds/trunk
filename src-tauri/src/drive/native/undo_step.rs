//! The steps Undo takes.

use std::cell::Cell;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::mpsc;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSPoint, NSUndoManager,
    NSUndoManagerDidCloseUndoGroupNotification,
};

use super::main_thread::{MAIN_DEADLINE, WebViewAddress, on_main};
use crate::drive::Result;

/// Waits until the edits so far are a step of their own. `AppKit` closes a step
/// after an event of the app's queue, where the drive's keys never are, so it is
/// given an empty one. Several keys pressed in a row would otherwise be undone
/// as one.
pub(super) fn end_the_undo_step(webview: WebViewAddress) -> Result<()> {
    let closing = on_main(move |main| {
        let steps = webview.webview(main).undoManager()?;
        if steps.groupingLevel() == 0 {
            return None;
        }

        let closed = closing_of(&steps);
        post_an_empty_event(main);
        Some(closed)
    })?;

    let Some(closed) = closing else {
        return Ok(());
    };
    closed
        .recv_timeout(MAIN_DEADLINE)
        .map_err(|_| "AppKit never closed the last step of Undo".into())
}

/// Hears once when the open step of `steps` closes, then stops listening.
fn closing_of(steps: &NSUndoManager) -> mpsc::Receiver<()> {
    let (sender, closed) = mpsc::channel();
    let observer = Rc::new(Cell::new(None));
    let own = Rc::clone(&observer);
    let heard = RcBlock::new(move |_: NonNull<NSNotification>| {
        let _ = sender.send(());
        if let Some(observer) = own.take() {
            stop_observing(observer);
        }
    });

    // SAFETY: the name is Foundation's own constant, and AppKit closes the
    // steps of a view on the main thread, where this runs and the block stays.
    let listening = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSUndoManagerDidCloseUndoGroupNotification),
            Some(steps),
            None,
            &heard,
        )
    };
    observer.set(Some(listening));
    closed
}

fn stop_observing(observer: Retained<ProtocolObject<dyn NSObjectProtocol>>) {
    let observer: Retained<AnyObject> = observer.into();
    // SAFETY: it is an observer the default center itself handed out.
    unsafe { NSNotificationCenter::defaultCenter().removeObserver(&observer) };
}

fn post_an_empty_event(main: MainThreadMarker) {
    let empty = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
        NSEventType::ApplicationDefined,
        NSPoint::ZERO,
        NSEventModifierFlags::empty(),
        0.0,
        0,
        None,
        0,
        0,
        0,
    );
    if let Some(empty) = empty {
        NSApplication::sharedApplication(main).postEvent_atStart(&empty, false);
    }
}
