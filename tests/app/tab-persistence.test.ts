import { fireEvent, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import {
	chipOf,
	laneOf,
	pickTab,
	selectedTab,
	strip,
} from "../../src/__tests__/helpers/tab-strip-parts.js";
import { work } from "../../src/__tests__/helpers/work-group.js";
import {
	launch,
	relaunch,
	restore,
	savedTabs,
	seedRepositories,
} from "./drivers/saved-tabs.js";
import { closeGroup, closeTab, openTabMenu } from "./drivers/tab-strip.js";
import { remount, setup, teardown } from "./harness/index.js";

const THREE = ["First", "Second", "Third"];

describe("the tab strip after a relaunch", () => {
	afterEach(teardown);

	it("selects the tab selected last", async () => {
		const app = await restore(THREE);
		await fireEvent.keyDown(window, { key: "2", metaKey: true });

		await relaunch(app);

		expect(selectedTab()).toBe("Second");
	});

	it("holds the tabs in the order a move left them", async () => {
		const app = await restore(THREE);
		await openTabMenu(app, "Second");
		app.contextMenu.choose("Move Right");
		await app.settled();

		await relaunch(app);

		expect(strip()).toEqual(["First", "Third", "Second"]);
	});

	it("holds a group under the name and color it was given", async () => {
		const app = await restore(THREE, [work]);
		await fireEvent.contextMenu(chipOf("work"));
		await fireEvent.input(screen.getByRole("textbox", { name: "Group name" }), {
			target: { value: "web" },
		});
		await fireEvent.click(screen.getByRole("button", { name: "Green" }));

		await relaunch(app);

		expect(strip()).toEqual(["First", "[web, 2 tabs]", "Second", "Third"]);
		expect(laneOf(chipOf("web"))).toBe("var(--lane-4)");
	});

	it("holds a closed group", async () => {
		const app = await setup();
		await app.settled();
		const tab = await seedRepositories(app, THREE);
		await launch(app, { open: THREE.map(tab), groups: [work] });
		await closeGroup(app, "work");

		await relaunch(app);

		expect(strip()).toEqual(["First", "[work, 2 tabs, closed]"]);
	});

	describe("when the window is replaced before its restore reaches native", () => {
		it("saves the live window's pick when the old restore arrives first", async () => {
			const app = await restore(["First", "Second"]);
			const oldRestore = app.holdNextCommand("prefs_open_tabs");
			await remount();
			await oldRestore.entered();
			const liveRestore = app.holdNextCommand("prefs_open_tabs");
			await remount();
			await liveRestore.entered();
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
			await oldRestore.entered();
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
		await earlierSelection.entered();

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
