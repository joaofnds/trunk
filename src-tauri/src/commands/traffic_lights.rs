use tauri::{Runtime, State, WebviewWindow};

use crate::traffic_lights::{TrafficLights, set_zoom};

#[tauri::command]
pub(crate) fn set_traffic_light_zoom<R: Runtime>(
    _activity: crate::activity::Activity,
    window: WebviewWindow<R>,
    zoom: f64,
    traffic_lights: State<'_, TrafficLights>,
) {
    if traffic_lights.enabled() {
        set_zoom(&window, zoom);
    }
}
