//! The macOS traffic-light buttons, which Trunk centres in its own top bar.

#[cfg(target_os = "macos")]
mod macos;

/// Whether the application repositions the macOS traffic-light buttons.
///
/// The application test harness manages a disabled one. `WebviewWindow::ns_window()`
/// on `tauri::test::MockRuntime` builds its answer from a dangling `NSView*`, so
/// asking for the native window there segfaults the process, and the frontend asks
/// for the zoom on its very first render. Off, the command still runs; only the
/// `AppKit` call is skipped.
pub struct TrafficLights {
    enabled: bool,
}

impl Default for TrafficLights {
    fn default() -> Self {
        Self { enabled: true }
    }
}

impl TrafficLights {
    #[must_use]
    pub const fn disabled() -> Self {
        Self { enabled: false }
    }
}

/// Report the current webview zoom so the macOS traffic lights (fixed on-screen
/// size) stay centered in the zoom-scaled top bar.
#[tauri::command]
pub(crate) fn set_traffic_light_zoom<R: tauri::Runtime>(
    _activity: crate::activity::Activity,
    window: tauri::WebviewWindow<R>,
    zoom: f64,
    traffic_lights: tauri::State<'_, TrafficLights>,
) {
    if !traffic_lights.enabled {
        return;
    }

    #[cfg(target_os = "macos")]
    {
        macos::set_zoom(zoom);
        if let Ok(ns_window) = window.ns_window() {
            macos::reposition(ns_window);
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (window, zoom);
}

/// Reposition the macOS traffic lights when the title bar's layout changes.
///
/// Off macOS this observes nothing: there are no traffic lights to move.
#[cfg(target_os = "macos")]
pub(crate) fn reposition_on<R: tauri::Runtime>(
    window: &tauri::Window<R>,
    event: &tauri::WindowEvent,
) {
    use tauri::WindowEvent;

    if matches!(
        event,
        WindowEvent::ThemeChanged(_) | WindowEvent::ScaleFactorChanged { .. }
    ) && let Ok(ns_window) = window.ns_window()
    {
        macos::reposition(ns_window);
    }
}

/// Off macOS this observes nothing: there are no traffic lights to move.
#[cfg(not(target_os = "macos"))]
pub(crate) const fn reposition_on<R: tauri::Runtime>(
    _window: &tauri::Window<R>,
    _event: &tauri::WindowEvent,
) {
}

/// Place the buttons before the first paint, and again on every step of a live resize.
///
/// The frontend reports the restored zoom on mount through `set_traffic_light_zoom`, and
/// the other relayouts go through [`reposition_on`].
#[cfg(target_os = "macos")]
pub(crate) fn place<R: tauri::Runtime>(app: &tauri::App<R>) {
    use tauri::Manager;

    macos::observe_resize();
    if let Some(window) = app.get_webview_window("main")
        && let Ok(ns_window) = window.ns_window()
    {
        macos::reposition(ns_window);
    }
}

/// Off macOS there are no traffic lights to place.
#[cfg(not(target_os = "macos"))]
pub(crate) const fn place<R: tauri::Runtime>(_app: &tauri::App<R>) {}
