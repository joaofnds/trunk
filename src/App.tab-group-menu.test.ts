import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { TabStripApp } from "./__tests__/helpers/app/tab-strip-app.js";
import { strip } from "./__tests__/helpers/tab-strip-parts.js";
import { work } from "./__tests__/helpers/work-group.js";
import App from "./App.svelte";

const THREE = ["First", "Second", "Third"];
const FOUR = [...THREE, "Fourth"];

describe(App, () => {
	describe("a tab's group menu", () => {
		it("puts the tab under a new chip, its name ready to type, on Add to New Group", async () => {
			const app = await TabStripApp.of({ open: THREE });

			await app.chooseOnTab("Second", "Add to New Group");

			expect(strip()).toEqual([
				"First",
				"[Unnamed group, 1 tab]",
				"Second",
				"Third",
			]);
			expect(screen.getByRole("textbox", { name: "Group name" })).toHaveFocus();
		});

		it("moves the tab to the end of the group it is added to", async () => {
			const app = await TabStripApp.of({ open: FOUR, groups: [work] });

			await app.chooseOnTab("First", 'Add to Group "work"');

			expect(strip()).toEqual([
				"[work, 3 tabs]",
				"Second",
				"Third",
				"First",
				"Fourth",
			]);
		});

		it("offers each open group but the tab's own", async () => {
			const play = { ...work, id: "play", name: "play", members: ["fourth"] };
			const app = await TabStripApp.of({ open: FOUR, groups: [work, play] });

			expect(await app.groupsOffered("Second")).toEqual([
				"Add to New Group",
				'Add to Group "play"',
			]);
		});

		it("names a group without a name by its first tab and how many follow", async () => {
			const unnamed = { ...work, id: "unnamed", name: "" };
			const blank = { ...work, id: "blank", name: "   ", members: ["fourth"] };
			const app = await TabStripApp.of({
				open: FOUR,
				groups: [unnamed, blank],
			});

			expect(await app.groupsOffered("First")).toEqual([
				"Add to New Group",
				'Add to Group "Second" and 1 Other Tab',
				'Add to Group "Fourth"',
			]);
		});
	});
});
