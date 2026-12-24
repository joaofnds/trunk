//! What keeps the app from ever taking the user's focus.

use objc2::runtime::{Bool, Imp, Sel};
use objc2::{ClassType, sel};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

/// Refuses every change of the app's activation policy, so it stays the one a bare
/// executable starts with, which prohibits activation.
///
/// Setting a policy is not enough. tao sets its own as the app launches, and the dialog
/// plugin raises a prohibited app to an accessory for as long as a dialog shows, which
/// macOS can make active.
pub(crate) fn never_activate() {
    let set_policy = NSApplication::class()
        .instance_method(sel!(setActivationPolicy:))
        .expect("AppKit has had setActivationPolicy: since macOS 10.6");

    // SAFETY: `leave_the_policy` has the receiver, selector, argument and return type of
    // the method it replaces, and touches nothing.
    unsafe {
        set_policy.set_implementation(std::mem::transmute::<SetPolicy, Imp>(leave_the_policy));
    }
}

type SetPolicy = extern "C-unwind" fn(&NSApplication, Sel, NSApplicationActivationPolicy) -> Bool;

const extern "C-unwind" fn leave_the_policy(
    _app: &NSApplication,
    _selector: Sel,
    _policy: NSApplicationActivationPolicy,
) -> Bool {
    Bool::NO
}
