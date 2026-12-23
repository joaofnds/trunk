import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, describe, expect, it } from "vitest";
import { relaunch, restore, savedTabs } from "./drivers/saved-tabs.js";
import { closeTab, pickTab, selectedTab, strip } from "./drivers/tab-strip.js";
import { remount, teardown } from "./harness/index.js";

describe("tab restoration", () => {
	afterEach(teardown);

	it.each([
		{ shortcut: "Cmd+2", key: { key: "2", metaKey: true }, name: "Second" },
		{
			shortcut: "Ctrl+Tab",
			key: { key: "Tab", ctrlKey: true },
			name: "Second",
		},
		{
			shortcut: "Ctrl+Shift+Tab",
			key: { key: "Tab", ctrlKey: true, shiftKey: true },
			name: "Third",
		},
	])("restores the tab chosen with $shortcut", async ({ key, name }) => {
		const app = await restore(["First", "Second", "Third"]);

		await fireEvent.keyDown(window, key);
		const chosen = selectedTab();
		await relaunch(app);

		expect({ chosen, restored: selectedTab() }).toEqual({
			chosen: name,
			restored: name,
		});
	});

	it("waits for a dispatched tab save when remounting", async () => {
		const app = await restore(["First", "Second"]);
		const opens = () =>
			app.invokes().filter(({ cmd }) => cmd === "prefs_open_tabs").length;
		const opensBefore = opens();
		const save = app.holdNextCommand("prefs_set_tabs");
		await pickTab("Second");
		await save.entered;

		await remount();
		await tick();
		const opensWhileSaving = opens();
		save.release();
		await app.settled();

		expect(opensWhileSaving).toBe(opensBefore);
		expect(selectedTab()).toBe("Second");
	});

	describe("when the window is replaced before its restore reaches native", () => {
		it("saves the live window's pick when the old restore arrives first", async () => {
			const app = await restore(["First", "Second"]);
			const oldRestore = app.holdNextCommand("prefs_open_tabs");
			await remount();
			await oldRestore.entered;
			const liveRestore = app.holdNextCommand("prefs_open_tabs");
			await remount();
			await liveRestore.entered;
			oldRestore.release();
			liveRestore.release();
			await app.settled();

			await pickTab("Second");
			await relaunch(app);

			expect(selectedTab()).toBe("Second");
		});

		it("saves the live window's pick when the old restore arrives last", async () => {
			const app = await restore(["First", "Second"]);
			const oldRestore = app.holdNextCommand("prefs_open_tabs");
			await remount();
			await oldRestore.entered;
			await remount();
			await screen.findByRole("tab", { name: "First", selected: true });
			oldRestore.release();
			await app.settled();

			await pickTab("Second");
			await relaunch(app);

			expect(selectedTab()).toBe("Second");
		});
	});

	it("keeps a tab closed when its earlier selection reaches the disk last", async () => {
		const stay = { id: "stay", repoPath: null, repoName: "Stay" };
		const app = await restore(["Stay", "Discard"]);
		const earlierSelection = app.holdNextCommand("prefs_set_tabs", {
			activeTabId: "discard",
		});
		await pickTab("Discard");
		await earlierSelection.entered;

		await closeTab(app, "Discard");
		const savedOnClose = await savedTabs(app);
		earlierSelection.release();
		await relaunch(app);

		const onlyStay = { tabs: [stay], active: stay.id };
		expect(savedOnClose).toEqual(onlyStay);
		expect(await savedTabs(app)).toEqual(onlyStay);
		expect(strip()).toEqual(["Stay"]);
		expect(selectedTab()).toBe("Stay");
	});
});
