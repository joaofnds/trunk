import { describe, expect, it } from "vitest";
import {
	savedTab,
	TabStripApp,
} from "./__tests__/helpers/app/tab-strip-app.js";
import {
	closedChipOf,
	selectedTab,
	strip,
} from "./__tests__/helpers/tab-strip-parts.js";
import { closedWork, work } from "./__tests__/helpers/work-group.js";
import App from "./App.svelte";

describe(App, () => {
	describe("a closed tab group", () => {
		it("closes every repository in the group on Close Group and keeps its chip in place", async () => {
			const app = await TabStripApp.of({
				open: ["First", "Second", "Third"],
				groups: [work],
				active: "Second",
			});
			await app.prepareNextRepository();

			await app.closeGroup("work");

			expect(strip()).toEqual(["First", "[work, 2 tabs, closed]"]);
			expect(selectedTab()).toBe("First");
			expect(app.paths("close_repo").toSorted()).toEqual(["/second", "/third"]);
		});

		it("is gone for good on Forget Group", async () => {
			const app = await TabStripApp.of({
				open: ["First"],
				closed: [closedWork(savedTab("Second"))],
			});

			await app.host.chooseOn(closedChipOf("work"), "Forget Group");
			await app.relaunch();

			expect(strip()).toEqual(["First"]);
		});

		it.each([
			{ gesture: "Close All", after: ["[work, 2 tabs, closed]", "New Tab"] },
			{ gesture: "Close Others", after: ["First", "[work, 2 tabs, closed]"] },
		])(
			"keeps each group $gesture empties closed",
			async ({ gesture, after }) => {
				const app = await TabStripApp.of({
					open: ["First", "Second", "Third"],
					groups: [{ ...work, folded: true }],
				});

				await app.chooseOnTab("First", gesture);

				expect(strip()).toEqual(after);
			},
		);
	});
});
