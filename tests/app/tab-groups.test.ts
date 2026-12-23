import { fireEvent } from "@testing-library/svelte";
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

describe("tab groups", () => {
	afterEach(teardown);

	it("draws a group named only in spaces as unnamed", async () => {
		await restore(["First", "Second", "Third"], [{ ...work, name: "   " }]);

		expect({
			strip: strip(),
			chip: chip("Unnamed group").textContent?.trim(),
		}).toEqual({
			strip: ["First", "[Unnamed group, 2 tabs]", "Second", "Third"],
			chip: "Unnamed group",
		});
	});

	it("removes the group whose last tab closes", async () => {
		const lone = { ...work, members: ["second"] };
		const app = await restore(["First", "Second", "Third"], [lone], "Second");

		await fireEvent.keyDown(window, { key: "w", metaKey: true });
		await app.settled();

		expect(strip()).toEqual(["First", "Third"]);
	});

	describe("across a relaunch", () => {
		it("brings back each group's name, color and fold", async () => {
			const folded = { ...work, folded: true };
			const app = await restore(["First", "Second", "Third"], [folded]);

			await relaunch(app);

			expect({ strip: strip(), lane: laneOf(chip("work")) }).toEqual({
				strip: ["First", "[work, 2 tabs]"],
				lane: "var(--lane-2)",
			});
		});

		it("brings back a folded group's tabs in their order", async () => {
			const folded = { ...work, folded: true, members: ["third", "second"] };
			const app = await restore(["First", "Third", "Second"], [folded]);
			await relaunch(app);

			await fireEvent.click(chip("work"));
			await app.settled();

			expect(strip()).toEqual(["First", "[work, 2 tabs]", "Third", "Second"]);
		});

		it("unfolds a group saved folded over the selected tab", async () => {
			const folded = { ...work, folded: true };

			await restore(["First", "Second", "Third"], [folded], "Second");

			expect({ strip: strip(), selected: selectedTab() }).toEqual({
				strip: ["First", "[work, 2 tabs]", "Second", "Third"],
				selected: "Second",
			});
		});

		it("keeps a group made from the tab menu", async () => {
			const app = await restore(["First", "Second"]);
			await openTabMenu(app, "Second");
			app.contextMenu.choose("Add to New Group");

			await relaunch(app);

			expect(strip()).toEqual(["First", "[Unnamed group, 1 tab]", "Second"]);
		});

		it("gathers a group whose tabs were saved apart, without the ones gone", async () => {
			const scattered = { ...work, members: ["first", "gone", "third"] };
			await restore(["First", "Second", "Third"], [scattered]);

			expect(strip()).toEqual(["[work, 2 tabs]", "First", "Third", "Second"]);
		});
	});
});
