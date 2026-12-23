import { afterEach, describe, expect, it } from "vitest";
import { restore, work } from "./drivers/saved-tabs.js";
import { openTabMenu, strip } from "./drivers/tab-strip.js";
import { teardown } from "./harness/index.js";

describe("a tab's group menu", () => {
	afterEach(teardown);

	it("puts the tab under a new chip on Add to New Group", async () => {
		const app = await restore(["First", "Second", "Third"]);

		await openTabMenu(app, "Second");
		app.contextMenu.choose("Add to New Group");
		await app.settled();

		expect(strip()).toEqual([
			"First",
			"[Unnamed group, 1 tab]",
			"Second",
			"Third",
		]);
	});

	it("offers each open group but the tab's own", async () => {
		const play = { ...work, id: "play", name: "play", members: ["fourth"] };
		const app = await restore(
			["First", "Second", "Third", "Fourth"],
			[work, play],
		);

		await openTabMenu(app, "Second");

		expect(
			app.contextMenu
				.items()
				.map(({ label }) => label)
				.filter((label) => label.startsWith("Add to")),
		).toEqual(["Add to New Group", 'Add to Group "play"']);
	});

	it("names a group without a name by its first tab and how many follow", async () => {
		const unnamed = { ...work, id: "unnamed", name: "" };
		const blank = { ...work, id: "blank", name: "   ", members: ["fourth"] };
		const app = await restore(
			["First", "Second", "Third", "Fourth"],
			[unnamed, blank],
		);

		await openTabMenu(app, "First");

		expect(
			app.contextMenu
				.items()
				.map(({ label }) => label)
				.filter((label) => label.startsWith("Add to")),
		).toEqual([
			"Add to New Group",
			'Add to Group "Second" and 1 Other Tab',
			'Add to Group "Fourth"',
		]);
	});

	it("moves the tab to the end of the group it is added to", async () => {
		const app = await restore(["First", "Second", "Third", "Fourth"], [work]);

		await openTabMenu(app, "First");
		app.contextMenu.choose('Add to Group "work"');
		await app.settled();

		expect(strip()).toEqual([
			"[work, 3 tabs]",
			"Second",
			"Third",
			"First",
			"Fourth",
		]);
	});

	it.each([
		{
			gesture: "Move Left",
			name: "Second",
			after: ["First", "Second", "[work, 1 tab]", "Third"],
		},
		{
			gesture: "Move Right",
			name: "Third",
			after: ["First", "[work, 1 tab]", "Second", "Third"],
		},
	])(
		"takes the $name tab out of its group in place on $gesture",
		async ({ gesture, name, after }) => {
			const app = await restore(["First", "Second", "Third"], [work]);

			await openTabMenu(app, name);
			app.contextMenu.choose(gesture);
			await app.settled();

			expect(strip()).toEqual(after);
		},
	);
});
