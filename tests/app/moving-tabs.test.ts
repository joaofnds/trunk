import { screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import { choosing, pressing } from "./drivers/moving-tabs.js";
import { relaunch, restore } from "./drivers/saved-tabs.js";
import { openTabMenu, selectedTab, strip } from "./drivers/tab-strip.js";
import { teardown } from "./harness/index.js";

describe("moving a tab", () => {
	afterEach(teardown);

	it.each([
		{
			gesture: "Move Left",
			move: choosing("Move Left"),
			order: ["Second", "First", "Third"],
		},
		{
			gesture: "Move Right",
			move: choosing("Move Right"),
			order: ["First", "Third", "Second"],
		},
		{
			gesture: "Cmd+Shift+Left",
			move: pressing("ArrowLeft"),
			order: ["Second", "First", "Third"],
		},
		{
			gesture: "Cmd+Shift+Right",
			move: pressing("ArrowRight"),
			order: ["First", "Third", "Second"],
		},
	])(
		"puts the tab one place over with $gesture and restores that order",
		async ({ move, order }) => {
			const app = await restore(["First", "Second", "Third"]);

			await move(app, "Second");
			await app.settled();
			const moved = strip();
			await relaunch(app);

			expect({ moved, restored: strip() }).toEqual({
				moved: order,
				restored: order,
			});
		},
	);

	it.each([
		{ gesture: "Move Left", move: choosing("Move Left"), name: "Third" },
		{ gesture: "Move Right", move: choosing("Move Right"), name: "Second" },
		{ gesture: "Cmd+Shift+Left", move: pressing("ArrowLeft"), name: "Third" },
		{
			gesture: "Cmd+Shift+Right",
			move: pressing("ArrowRight"),
			name: "Second",
		},
	])(
		"keeps the selected repository when $gesture moves the $name tab",
		async ({ move, name }) => {
			const app = await restore(["First", "Second", "Third"]);

			await move(app, name);
			await app.settled();

			expect(selectedTab()).toBe("First");
		},
	);

	it("keeps the focus inside the selected repository when its tab moves", async () => {
		const app = await restore(["First", "Second", "Third"]);
		const [firstView] = screen.getAllByRole("button", {
			name: "Open Repository",
		});
		firstView.focus();

		await choosing("Move Right")(app, "First");
		await app.settled();

		expect(strip()).toEqual(["Second", "First", "Third"]);
		expect(document.activeElement).toBe(firstView);
	});

	it.each([
		{ name: "First", left: false, right: true },
		{ name: "Third", left: true, right: false },
	])(
		"offers only the moves the $name tab can make",
		async ({ name, left, right }) => {
			const app = await restore(["First", "Second", "Third"]);

			await openTabMenu(app, name);

			expect(
				app.contextMenu.items().filter(({ label }) => label.startsWith("Move")),
			).toEqual([
				{ label: "Move Left", enabled: left },
				{ label: "Move Right", enabled: right },
			]);
		},
	);
});
