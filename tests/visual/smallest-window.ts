import config from "../../src-tauri/tauri.conf.json" with { type: "json" };

export const SMALLEST_WINDOW = config.app.windows.map(
	({ minWidth, minHeight }) => ({ width: minWidth, height: minHeight }),
)[0];
