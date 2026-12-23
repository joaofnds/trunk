import type { TabGroup } from "../../src/lib/tabs/tab-strip.js";
import { RESTORED_TAB_ID } from "./app-page.js";

/** An open group named "work" that holds the restored tab. */
export function workGroup(changes: Partial<TabGroup> = {}): TabGroup {
	return {
		id: "work",
		name: "work",
		color: 4,
		folded: false,
		members: [RESTORED_TAB_ID],
		...changes,
	};
}
