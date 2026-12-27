import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	savedTab,
	TabStripApp,
} from "./__tests__/helpers/app/tab-strip-app.js";
import { messagesShown } from "./__tests__/helpers/shown-toasts.js";
import {
	closedChipOf,
	selectedTab,
	strip,
} from "./__tests__/helpers/tab-strip-parts.js";
import { closedWork, work } from "./__tests__/helpers/work-group.js";
import App from "./App.svelte";

describe(App, () => {
	describe("reopening a tab group", () => {
		it("opens its tabs in their order and selects the first", async () => {
			const app = await TabStripApp.of({
				open: ["First"],
				closed: [closedWork(savedTab("Second"), savedTab("Third"))],
			});

			await app.click(closedChipOf("work"));

			expect(strip()).toEqual(["First", "[work, 2 tabs]", "Second", "Third"]);
			expect(selectedTab()).toBe("Second");
		});

		it("moves a repository open in another tab into the group", async () => {
			const closedSecond = { ...savedTab("Second"), id: "second-before" };
			const app = await TabStripApp.of({
				open: ["First", "Third", "Second"],
				closed: [closedWork(closedSecond, savedTab("Third"))],
			});

			await app.click(closedChipOf("work"));

			expect(strip()).toEqual(["First", "[work, 2 tabs]", "Second", "Third"]);
		});

		describe("when it was the last one open", () => {
			it("takes away the blank tab its closing left, after a relaunch too", async () => {
				const app = await TabStripApp.of({
					open: ["Second", "Third"],
					groups: [work],
				});
				await app.closeGroup("work");
				await app.relaunch();
				expect(strip()).toEqual(["[work, 2 tabs, closed]", "New Tab"]);

				await app.click(closedChipOf("work"));

				expect(strip()).toEqual(["[work, 2 tabs]", "Second", "Third"]);
				expect(selectedTab()).toBe("Second");
			});

			it("keeps a blank tab the user asked for", async () => {
				const app = await TabStripApp.of({
					open: ["Second", "Third"],
					groups: [work],
				});
				await app.click(screen.getByLabelText("New tab"));
				await app.closeGroup("work");
				await app.relaunch();

				await app.click(closedChipOf("work"));

				expect(strip()).toEqual([
					"[work, 2 tabs]",
					"Second",
					"Third",
					"New Tab",
				]);
			});

			it("takes away the blank tab beside a folded group", async () => {
				const personal = {
					...work,
					id: "personal",
					name: "personal",
					folded: true,
					members: ["first"],
				};
				const app = await TabStripApp.of({
					open: ["First", "Second", "Third"],
					groups: [personal, work],
					active: "Second",
				});
				await app.closeGroup("work");
				expect(selectedTab()).toBe("New Tab");

				await app.click(closedChipOf("work"));

				expect(strip()).toEqual([
					"[personal, 1 tab]",
					"[work, 2 tabs]",
					"Second",
					"Third",
				]);
			});
		});

		describe("when a repository no longer opens", () => {
			it("leaves it out of the group and says so", async () => {
				const app = await TabStripApp.of({
					open: ["First"],
					closed: [closedWork(savedTab("Gone"), savedTab("Second"))],
					gone: ["Gone"],
				});

				await app.click(closedChipOf("work"));

				expect(strip()).toEqual(["First", "[work, 1 tab]", "Second"]);
				expect(messagesShown()).toEqual([expect.stringContaining("Gone")]);
			});

			it("stays closed with every repository when none opens", async () => {
				const app = await TabStripApp.of({
					open: ["First"],
					closed: [closedWork(savedTab("Gone"), savedTab("Lost"))],
					gone: ["Gone", "Lost"],
				});

				await app.click(closedChipOf("work"));

				expect(strip()).toEqual(["First", "[work, 2 tabs, closed]"]);
			});
		});
	});
});
