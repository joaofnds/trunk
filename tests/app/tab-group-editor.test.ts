import { fireEvent, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import { relaunch, restore, work } from "./drivers/saved-tabs.js";
import {
	chip,
	laneOf,
	openTabMenu,
	selectedTab,
	strip,
} from "./drivers/tab-strip.js";
import { teardown } from "./harness/index.js";

describe("the tab group editor", () => {
	afterEach(teardown);

	function nameField(): HTMLInputElement {
		return screen.getByRole<HTMLInputElement>("textbox", {
			name: "Group name",
		});
	}

	it("keeps repository shortcuts to itself", async () => {
		await restore(["First", "Second", "Third"], [work]);
		await fireEvent.contextMenu(chip("work"));

		await fireEvent.keyDown(nameField(), { key: "Tab", ctrlKey: true });
		await fireEvent.keyDown(nameField(), { key: "w", metaKey: true });

		expect({ strip: strip(), selected: selectedTab() }).toEqual({
			strip: ["First", "[work, 2 tabs]", "Second", "Third"],
			selected: "First",
		});
	});

	it("opens on a new group with its name ready to type", async () => {
		const app = await restore(["First", "Second"]);

		await openTabMenu(app, "Second");
		app.contextMenu.choose("Add to New Group");
		await app.settled();

		expect(document.activeElement).toBe(nameField());
	});

	it("keeps the name and color it gives the group across a relaunch", async () => {
		const app = await restore(["First", "Second", "Third"], [work]);
		await fireEvent.contextMenu(chip("work"));
		await fireEvent.input(nameField(), { target: { value: "web" } });
		await fireEvent.click(screen.getByRole("button", { name: "Green" }));

		await relaunch(app);

		expect({
			chip: chip("web").getAttribute("aria-label"),
			lane: laneOf(chip("web")),
		}).toEqual({ chip: "web, 2 tabs", lane: "var(--lane-4)" });
	});

	it.each([
		{
			button: "Move Left",
			order: ["[work, 2 tabs]", "Second", "Third", "First", "Fourth"],
		},
		{
			button: "Move Right",
			order: ["First", "Fourth", "[work, 2 tabs]", "Second", "Third"],
		},
	])(
		"keeps the place $button gives the group across a relaunch",
		async ({ button, order }) => {
			const app = await restore(["First", "Second", "Third", "Fourth"], [work]);
			await fireEvent.contextMenu(chip("work"));

			await fireEvent.click(screen.getByRole("button", { name: button }));
			await app.settled();
			const moved = strip();
			await relaunch(app);

			expect({ moved, restored: strip() }).toEqual({
				moved: order,
				restored: order,
			});
		},
	);

	it("leaves every tab open where it was on Ungroup", async () => {
		const app = await restore(["First", "Second", "Third"], [work]);
		await fireEvent.contextMenu(chip("work"));

		await fireEvent.click(screen.getByRole("button", { name: "Ungroup" }));
		await app.settled();

		expect(strip()).toEqual(["First", "Second", "Third"]);
	});
});
