import type { EventPayloads } from "../../../src/lib/event-payloads.js";

export interface HeardEvents extends EventPayloads {
	readonly "tauri://focus": null;
	readonly "tauri://blur": null;
}
