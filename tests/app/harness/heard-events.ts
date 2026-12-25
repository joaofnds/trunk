import type { EventPayloads } from "../../../src/lib/event-payloads.js";

/** The backend's events, and the two Tauri sends a window whose focus moves. */
export interface HeardEvents extends EventPayloads {
	readonly "tauri://focus": null;
	readonly "tauri://blur": null;
}
