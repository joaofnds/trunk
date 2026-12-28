use objc2::rc::Retained;
use objc2::{ClassType, MainThreadMarker, sel};
use objc2_foundation::NSUUID;
use objc2_web_kit::{WKWebViewConfiguration, WKWebsiteDataStore};
use tauri::utils::config::WindowConfig;

use crate::typed_text;
use crate::webkit_feature::WebKitFeature;

const FRAME_RATE_CAP: &str = "PreferPageRenderingUpdatesNear60FPSEnabled";
const SIRI_BUTTON_OVER_A_SELECTION: &str = "TextInputClientSelectionUpdatesEnabled";

pub(crate) fn configure_main_window(
    builder: tauri::Builder<tauri::Wry>,
    mut context: tauri::Context<tauri::Wry>,
) -> (tauri::Builder<tauri::Wry>, tauri::Context<tauri::Wry>) {
    let windows = defer_startup_windows(&mut context.config_mut().app.windows);
    if windows.is_empty() {
        return (builder, context);
    }

    let builder = builder.setup(move |app| {
        let main = MainThreadMarker::new().expect("Tauri creates windows on the main thread");
        typed_text::keep_as_typed();

        for window in &windows {
            let mut builder = tauri::WebviewWindowBuilder::from_config(app, window)?;

            if window.label == "main" {
                builder = builder.with_webview_configuration(native_configuration(main, window));
            }

            builder.build()?;
        }

        crate::application::set_up(app)
    });

    (builder, context)
}

fn defer_startup_windows(windows: &mut [WindowConfig]) -> Vec<WindowConfig> {
    if !windows
        .iter()
        .any(|window| window.label == "main" && window.create)
    {
        return Vec::new();
    }

    let mut deferred = Vec::new();
    for window in windows.iter_mut().filter(|window| window.create) {
        deferred.push(window.clone());
        window.create = false;
    }

    deferred
}

fn native_configuration(
    main: MainThreadMarker,
    window: &WindowConfig,
) -> Retained<WKWebViewConfiguration> {
    // SAFETY: the marker confines WebKit objects to the main thread. Wry skips
    // data-store selection when given a configuration, so it must be set here.
    let configuration = unsafe {
        let configuration = WKWebViewConfiguration::new(main);

        if window.incognito {
            configuration.setWebsiteDataStore(&WKWebsiteDataStore::nonPersistentDataStore(main));
        } else if let Some(identifier) = window.data_store_identifier
            && WKWebsiteDataStore::class()
                .class_method(sel!(dataStoreForIdentifier:))
                .is_some()
        {
            let identifier = NSUUID::from_bytes(identifier);
            configuration.setWebsiteDataStore(&WKWebsiteDataStore::dataStoreForIdentifier(
                &identifier,
                main,
            ));
        }

        configuration
    };

    // SAFETY: this retained configuration is live on the main thread. Its
    // preferences must be changed before WKWebView copies them at creation.
    let preferences = unsafe { configuration.preferences() };

    for name in [FRAME_RATE_CAP, SIRI_BUTTON_OVER_A_SELECTION] {
        if let Some(feature) = WebKitFeature::named(main, name) {
            feature.switch_off(&preferences);
        }
    }

    configuration
}

#[cfg(test)]
mod tests;
