import { describe, expect, it } from "vitest";
import { NO_MACHINES } from "./machine-groups.js";
import { restoredTabs } from "./restored-tabs.js";
import type { PersistedTab } from "./tab-types.js";

function saved(tabs: PersistedTab[], activeTabId: string | null) {
	return { tabs, activeTabId, groups: [], closed: [], machines: NO_MACHINES };
}

function tab(id: string, repoPath: string | null): PersistedTab {
	return { id, repoPath, repoName: id };
}

describe(restoredTabs, () => {
	it("selects the first tab when the saved selection is gone", () => {
		const { activeId } = restoredTabs(
			saved([tab("api", "/api"), tab("web", "/web")], "closed"),
			true,
		);

		expect(activeId).toBe("api");
	});

	it("selects nothing when no tab was saved", () => {
		expect(restoredTabs(saved([], null), true).activeId).toBeNull();
	});

	it("keeps the selected tab of a repository saved in two", () => {
		const { strip } = restoredTabs(
			saved([tab("first", "/api"), tab("second", "/api/")], "second"),
			true,
		);

		expect(strip.tabs.map(({ id }) => id)).toEqual(["second"]);
	});

	it("keeps the first tab of a repository saved in two when neither is selected", () => {
		const { strip } = restoredTabs(
			saved(
				[tab("first", "/api"), tab("second", "/api"), tab("web", "/web")],
				"web",
			),
			true,
		);

		expect(strip.tabs.map(({ id }) => id)).toEqual(["first", "web"]);
	});

	it("keeps every blank tab", () => {
		const { strip } = restoredTabs(
			saved([tab("first", null), tab("second", null)], "first"),
			true,
		);

		expect(strip.tabs).toHaveLength(2);
	});
});
