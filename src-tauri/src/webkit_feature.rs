use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObjectProtocol};
use objc2::{ClassType, MainThreadMarker, msg_send, sel};
use objc2_foundation::{NSArray, NSObject, NSString};
use objc2_web_kit::WKPreferences;

/// A switch `WebKit` lists by name and keeps out of its public headers.
pub(crate) struct WebKitFeature(Retained<NSObject>);

impl WebKitFeature {
    /// `None` where this `WebKit` lists no feature under the name. `WebKit` crashes when
    /// another thread asks for its features.
    pub(crate) fn named(_main: MainThreadMarker, name: &str) -> Option<Self> {
        available_features(WKPreferences::class())?
            .iter()
            .find(|feature| key(feature).is_some_and(|key| key.to_string() == name))
            .map(Self)
    }

    pub(crate) fn switch_off(&self, preferences: &WKPreferences) {
        if !preferences.respondsToSelector(sel!(_setEnabled:forFeature:)) {
            return;
        }

        // SAFETY: the preferences answered that they respond to this selector, which
        // takes a BOOL and one of the feature objects the same WebKit class lists.
        let () = unsafe { msg_send![preferences, _setEnabled: false, forFeature: &*self.0] };
    }

    /// `None` where this `WebKit` does not say.
    #[cfg(feature = "drive")]
    pub(crate) fn is_on(&self, preferences: &WKPreferences) -> Option<bool> {
        if !preferences.respondsToSelector(sel!(_isEnabledForFeature:)) {
            return None;
        }

        // SAFETY: the preferences answered that they respond to this selector, which
        // takes one of the feature objects the same WebKit class lists.
        Some(unsafe { msg_send![preferences, _isEnabledForFeature: &*self.0] })
    }
}

fn available_features(preferences_class: &AnyClass) -> Option<Retained<NSArray<NSObject>>> {
    preferences_class.class_method(sel!(_features))?;

    // SAFETY: WebKit's checked class selector returns an NSArray of NSObject
    // subclasses. Classes without the selector return before sending a message.
    unsafe { msg_send![preferences_class, _features] }
}

fn key(feature: &NSObject) -> Option<Retained<NSString>> {
    if !feature.respondsToSelector(sel!(key)) {
        return None;
    }

    // SAFETY: WebKit's feature key selector returns an NSString.
    unsafe { msg_send![feature, key] }
}

#[cfg(test)]
mod tests;
