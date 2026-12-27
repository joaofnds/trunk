import { fireEvent } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { TabStripApp } from "./__tests__/helpers/app/tab-strip-app.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import {
	selectedTab,
	strip,
	tabNamed,
} from "./__tests__/helpers/tab-strip-parts.js";
import { work } from "./__tests__/helpers/work-group.js";
import App from "./App.svelte";

describe(App, () => {
	describe("moving a tab", () => {
		let app: TabStripApp;

		beforeEach(async () => {
			app = await TabStripApp.of({ open: ["First", "Second", "Third"] });
		});

		it.each([
			{ item: "Move Left", order: ["Second", "First", "Third"] },
			{ item: "Move Right", order: ["First", "Third", "Second"] },
		])("puts it one place over with $item", async ({ item, order }) => {
			await app.chooseOnTab("Second", item);

			expect(strip()).toEqual(order);
		});

		it.each([
			{ key: "ArrowLeft", order: ["Second", "First", "Third"] },
			{ key: "ArrowRight", order: ["First", "Third", "Second"] },
		])("puts it one place over with Cmd+Shift+$key", async ({ key, order }) => {
			await fireEvent.keyDown(tabNamed("Second"), {
				key,
				metaKey: true,
				shiftKey: true,
			});
			await repliesShown();

			expect(strip()).toEqual(order);
		});

		it("leaves the selection on its repository", async () => {
			await app.chooseOnTab("Third", "Move Left");

			expect(selectedTab()).toBe("First");
		});

		it("keeps the focus inside the selected repository when its tab moves", async () => {
			const commits = app.commitList();
			commits.focus();

			await app.chooseOnTab("First", "Move Right");

			expect(strip()).toEqual(["Second", "First", "Third"]);
			expect(commits).toHaveFocus();
		});

		it.each([
			{ name: "First", left: false, right: true },
			{ name: "Third", left: true, right: false },
		])(
			"offers only the moves the $name tab can make",
			async ({ name, left, right }) => {
				await app.host.openMenuOn(tabNamed(name));

				expect(
					app.host.contextMenu
						.items()
						.filter(({ label }) => label.startsWith("Move")),
				).toEqual([
					{ label: "Move Left", enabled: left },
					{ label: "Move Right", enabled: right },
				]);
			},
		);
	});

	describe("moving a tab at the edge of its group", () => {
		it.each([
			{
				item: "Move Left",
				name: "Second",
				after: ["First", "Second", "[work, 1 tab]", "Third"],
			},
			{
				item: "Move Right",
				name: "Third",
				after: ["First", "[work, 1 tab]", "Second", "Third"],
			},
		])(
			"takes the $name tab out of the group in place on $item",
			async ({ item, name, after }) => {
				const app = await TabStripApp.of({
					open: ["First", "Second", "Third"],
					groups: [work],
				});

				await app.chooseOnTab(name, item);

				expect(strip()).toEqual(after);
			},
		);
	});
});
