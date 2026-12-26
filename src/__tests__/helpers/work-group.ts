import type { TabInfo } from "../../lib/tabs/tab-info.js";
import type { ClosedGroup, TabGroup } from "../../lib/tabs/tab-strip.js";

export const work: TabGroup = {
	id: "work",
	name: "work",
	color: 2,
	folded: false,
	members: ["second", "third"],
};

export function closedWork(...tabs: readonly TabInfo[]): ClosedGroup<TabInfo> {
	return { id: "work", name: "work", color: 2, after: "first", tabs };
}
