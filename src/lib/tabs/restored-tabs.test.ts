import { describe, expect, it } from "vitest";
import {
	restoredFrom,
	savedTab,
} from "../../__tests__/helpers/tabs/restored-strip.js";
import { restoredTabs } from "./restored-tabs.js";

describe(restoredTabs, () => {
	it("selects the first tab when the saved selection is gone", () => {
		const { activeId } = restoredFrom(
			[savedTab("api", "/api"), savedTab("web", "/web")],
			"closed",
		);

		expect(activeId).toBe("api");
	});

	it("selects nothing when no tab was saved", () => {
		expect(restoredFrom([], null).activeId).toBeNull();
	});

	it("keeps the selected tab of a repository saved in two", () => {
		const { strip } = restoredFrom(
			[savedTab("first", "/api"), savedTab("second", "/api/")],
			"second",
		);

		expect(strip.tabs.map(({ id }) => id)).toEqual(["second"]);
	});

	it("keeps the first tab of a repository saved in two when neither is selected", () => {
		const { strip } = restoredFrom(
			[
				savedTab("first", "/api"),
				savedTab("second", "/api"),
				savedTab("web", "/web"),
			],
			"web",
		);

		expect(strip.tabs.map(({ id }) => id)).toEqual(["first", "web"]);
	});

	it("keeps every blank tab", () => {
		const { strip } = restoredFrom(
			[savedTab("first", null), savedTab("second", null)],
			"first",
		);

		expect(strip.tabs).toHaveLength(2);
	});
});
