import { fireEvent, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import type { ClosedGroup } from "../../src/lib/tabs/tab-strip.js";
import type { PersistedTab } from "../../src/lib/tabs/tab-types.js";
import { openContextMenu } from "./drivers/dom.js";
import type { AppDriver } from "./drivers/index.js";
import {
	launch,
	relaunch,
	repositoryCommands,
	seedRepositories,
	work,
} from "./drivers/saved-tabs.js";
import {
	closedChip,
	closeGroup,
	openTabMenu,
	selectedTab,
	strip,
} from "./drivers/tab-strip.js";
import { setup, teardown } from "./harness/index.js";

describe("a closed tab group", () => {
	afterEach(teardown);

	const closedWork = (...tabs: PersistedTab[]): ClosedGroup<PersistedTab> => ({
		id: "work",
		name: "work",
		color: 2,
		after: "first",
		tabs,
	});

	async function threeRepositories() {
		const app = await setup();
		await app.settled();
		const tab = await seedRepositories(app, ["First", "Second", "Third"]);
		return { app, tab };
	}

	/** A saved tab on a repository that is not there. */
	function missing(app: AppDriver, repoName: string): PersistedTab {
		return {
			id: repoName.toLowerCase(),
			repoPath: `${app.home}/${repoName}`,
			repoName,
		};
	}

	it("closes every repository in the group on Close Group and keeps its chip in place", async () => {
		const { app, tab } = await threeRepositories();
		await launch(app, {
			open: [tab("First"), tab("Second"), tab("Third")],
			groups: [work],
			active: "second",
		});
		const before = repositoryCommands(app).length;

		await closeGroup(app, "work");

		expect({
			strip: strip(),
			selected: selectedTab(),
			closes: repositoryCommands(app)
				.slice(before)
				.filter((cmd) => cmd === "close_repo"),
		}).toEqual({
			strip: ["First", "[work, 2 tabs, closed]"],
			selected: "First",
			closes: ["close_repo", "close_repo"],
		});
	});

	it("stays closed across a relaunch after Close Group", async () => {
		const { app, tab } = await threeRepositories();
		await launch(app, {
			open: [tab("First"), tab("Second"), tab("Third")],
			groups: [work],
		});
		await closeGroup(app, "work");

		await relaunch(app);

		expect(strip()).toEqual(["First", "[work, 2 tabs, closed]"]);
	});

	it("drops the automatic blank on reopening the last group after a restart", async () => {
		const { app, tab } = await threeRepositories();
		await launch(app, {
			open: [tab("Second"), tab("Third")],
			groups: [work],
		});
		await closeGroup(app, "work");
		await relaunch(app);
		expect(strip()).toEqual(["[work, 2 tabs, closed]", "New Tab"]);

		await fireEvent.click(closedChip("work"));
		await app.settled();

		expect(strip()).toEqual(["[work, 2 tabs]", "Second", "Third"]);
		expect(selectedTab()).toBe("Second");
	});

	it("keeps a requested blank on reopening the last group after a restart", async () => {
		const { app, tab } = await threeRepositories();
		await launch(app, {
			open: [tab("Second"), tab("Third")],
			groups: [work],
		});
		await fireEvent.click(screen.getByLabelText("New tab"));
		await closeGroup(app, "work");
		await relaunch(app);

		await fireEvent.click(closedChip("work"));
		await app.settled();

		expect(strip()).toEqual(["[work, 2 tabs]", "Second", "Third", "New Tab"]);
	});

	it("drops the automatic blank when the other open group was folded", async () => {
		const { app, tab } = await threeRepositories();
		const personal = {
			...work,
			id: "personal",
			name: "personal",
			folded: true,
			members: ["first"],
		};
		await launch(app, {
			open: [tab("First"), tab("Second"), tab("Third")],
			groups: [personal, work],
			active: "second",
		});
		await closeGroup(app, "work");
		expect(selectedTab()).toBe("New Tab");

		await fireEvent.click(closedChip("work"));
		await app.settled();

		expect(strip()).toEqual([
			"[personal, 1 tab]",
			"[work, 2 tabs]",
			"Second",
			"Third",
		]);
	});

	it("reopens on a click with its tabs in their order, the first selected", async () => {
		const { app, tab } = await threeRepositories();
		await launch(app, {
			open: [tab("First")],
			closed: [closedWork(tab("Second"), tab("Third"))],
		});

		await fireEvent.click(closedChip("work"));
		await app.settled();

		expect({ strip: strip(), selected: selectedTab() }).toEqual({
			strip: ["First", "[work, 2 tabs]", "Second", "Third"],
			selected: "Second",
		});
	});

	it("moves a repository open in another tab into the group as it reopens", async () => {
		const { app, tab } = await threeRepositories();
		const closedSecond = { ...tab("Second"), id: "second-before" };
		await launch(app, {
			open: [tab("First"), tab("Third"), tab("Second")],
			closed: [closedWork(closedSecond, tab("Third"))],
		});

		await fireEvent.click(closedChip("work"));
		await app.settled();

		expect(strip()).toEqual(["First", "[work, 2 tabs]", "Second", "Third"]);
	});

	it("is gone for good on Forget Group", async () => {
		const { app, tab } = await threeRepositories();
		await launch(app, {
			open: [tab("First")],
			closed: [closedWork(tab("Second"))],
		});
		await openContextMenu(
			closedChip("work"),
			app.contextMenu,
			"the closed work chip",
		);
		app.contextMenu.choose("Forget Group");

		await relaunch(app);

		expect(strip()).toEqual(["First"]);
	});

	it.each([
		{ gesture: "Close All", after: ["[work, 2 tabs, closed]", "New Tab"] },
		{ gesture: "Close Others", after: ["First", "[work, 2 tabs, closed]"] },
	])("keeps each group $gesture empties closed", async ({ gesture, after }) => {
		const { app, tab } = await threeRepositories();
		await launch(app, {
			open: [tab("First"), tab("Second"), tab("Third")],
			groups: [{ ...work, folded: true }],
		});
		await openTabMenu(app, "First");

		app.contextMenu.choose(gesture);
		await app.settled();

		expect(strip()).toEqual(after);
	});

	it("closes a repository that fails to reopen and leaves it out of the group", async () => {
		const { app, tab } = await threeRepositories();
		await launch(app, {
			open: [tab("First")],
			closed: [closedWork(missing(app, "Gone"), tab("Second"))],
		});

		await fireEvent.click(closedChip("work"));
		await app.settled();

		expect({
			strip: strip(),
			toast: app.toasts().some((text) => text.includes("Gone")),
		}).toEqual({ strip: ["First", "[work, 1 tab]", "Second"], toast: true });
	});

	it("stays closed with every repository when none of them reopens", async () => {
		const { app, tab } = await threeRepositories();
		await launch(app, {
			open: [tab("First")],
			closed: [closedWork(missing(app, "Gone"), missing(app, "Lost"))],
		});

		await fireEvent.click(closedChip("work"));
		await app.settled();
		await relaunch(app);

		expect(strip()).toEqual(["First", "[work, 2 tabs, closed]"]);
	});

	it("closes a group at launch when none of its repositories opens", async () => {
		const { app, tab } = await threeRepositories();
		const gone = missing(app, "Gone");

		await launch(app, {
			open: [tab("First"), gone],
			groups: [{ ...work, members: [gone.id] }],
		});

		expect(strip()).toEqual(["First", "[work, 1 tab, closed]"]);
	});

	it("comes back after a relaunch", async () => {
		const { app, tab } = await threeRepositories();
		await launch(app, {
			open: [tab("First")],
			closed: [closedWork(tab("Second"), tab("Third"))],
		});

		await relaunch(app);

		expect(strip()).toEqual(["First", "[work, 2 tabs, closed]"]);
	});
});
