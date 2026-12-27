import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { TabStripApp } from "./__tests__/helpers/app/tab-strip-app.js";
import {
	chipOf,
	laneOf,
	selectedTab,
	strip,
} from "./__tests__/helpers/tab-strip-parts.js";
import { work } from "./__tests__/helpers/work-group.js";
import App from "./App.svelte";

const THREE = ["First", "Second", "Third"];
const FOUR = [...THREE, "Fourth"];

describe(App, () => {
	describe("a tab group", () => {
		it("reads as unnamed when its name is only spaces", async () => {
			await TabStripApp.of({
				open: THREE,
				groups: [{ ...work, name: "   " }],
			});

			expect(strip()).toEqual([
				"First",
				"[Unnamed group, 2 tabs]",
				"Second",
				"Third",
			]);
			expect(chipOf("Unnamed group")).toHaveTextContent(/^Unnamed group$/);
		});

		it("goes when its last tab closes", async () => {
			const app = await TabStripApp.of({
				open: THREE,
				groups: [{ ...work, members: ["second"] }],
				active: "Second",
			});

			await app.press({ key: "w", metaKey: true });

			expect(strip()).toEqual(["First", "Third"]);
		});

		it("leaves its tabs open where they were on Ungroup", async () => {
			const app = await TabStripApp.of({ open: THREE, groups: [work] });
			await app.editGroup("work");

			await app.click(screen.getByRole("button", { name: "Ungroup" }));

			expect(strip()).toEqual(["First", "Second", "Third"]);
		});

		it("keeps the window's shortcuts out of its name field", async () => {
			const app = await TabStripApp.of({ open: THREE, groups: [work] });
			await app.editGroup("work");
			const name = screen.getByRole("textbox", { name: "Group name" });

			await fireEvent.keyDown(name, { key: "Tab", ctrlKey: true });
			await fireEvent.keyDown(name, { key: "w", metaKey: true });

			expect(strip()).toEqual(["First", "[work, 2 tabs]", "Second", "Third"]);
			expect(selectedTab()).toBe("First");
		});

		describe("as the window opens", () => {
			it("comes back with its name, color and fold", async () => {
				await TabStripApp.of({
					open: THREE,
					groups: [{ ...work, folded: true }],
				});

				expect(strip()).toEqual(["First", "[work, 2 tabs]"]);
				expect(laneOf(chipOf("work"))).toBe("var(--lane-2)");
			});

			it("unfolds over the selected tab", async () => {
				await TabStripApp.of({
					open: THREE,
					groups: [{ ...work, folded: true }],
					active: "Second",
				});

				expect(strip()).toEqual(["First", "[work, 2 tabs]", "Second", "Third"]);
				expect(selectedTab()).toBe("Second");
			});

			it("gathers tabs saved apart, without the ones gone", async () => {
				await TabStripApp.of({
					open: THREE,
					groups: [{ ...work, members: ["first", "gone", "third"] }],
				});

				expect(strip()).toEqual(["[work, 2 tabs]", "First", "Third", "Second"]);
			});
		});
	});

	describe("folding a tab group", () => {
		it("keeps every folded tab's repository open", async () => {
			const app = await TabStripApp.of({
				open: THREE,
				groups: [work],
				active: "Second",
			});

			await app.click(chipOf("work"));

			expect(strip()).toEqual(["First", "[work, 2 tabs]"]);
			expect(app.paths("close_repo")).toEqual([]);
		});

		it("selects the nearest tab outside it", async () => {
			const app = await TabStripApp.of({
				open: FOUR,
				groups: [work],
				active: "Second",
			});

			await app.click(chipOf("work"));

			expect(selectedTab()).toBe("Fourth");
		});

		it("keeps the selected tab in view when no tab is outside it", async () => {
			const app = await TabStripApp.of({
				open: ["First", "Second"],
				groups: [{ ...work, members: ["first", "second"] }],
			});

			await app.click(chipOf("work"));

			expect(strip()).toEqual(["[work, 2 tabs]", "First"]);
			expect(selectedTab()).toBe("First");
		});
	});

	describe("a folded tab group", () => {
		it("stays folded when the selected tab beside it closes", async () => {
			const app = await TabStripApp.of({
				open: FOUR,
				groups: [{ ...work, folded: true, members: ["third", "fourth"] }],
				active: "Second",
			});

			await app.press({ key: "w", metaKey: true });

			expect(strip()).toEqual(["First", "[work, 2 tabs]"]);
			expect(selectedTab()).toBe("First");
		});

		it("unfolds when the keys select one of its tabs", async () => {
			const app = await TabStripApp.of({
				open: THREE,
				groups: [{ ...work, folded: true }],
			});

			await app.press({ key: "2", metaKey: true });

			expect(strip()).toEqual(["First", "[work, 2 tabs]", "Second", "Third"]);
			expect(selectedTab()).toBe("Second");
		});
	});
});
