import { afterEach, describe, expect, it } from "vitest";
import {
	closedWork,
	missing,
	threeRepositories,
} from "./drivers/closed-tab-groups.js";
import { openContextMenu } from "./drivers/dom.js";
import {
	launch,
	relaunch,
	repositoryCommands,
	work,
} from "./drivers/saved-tabs.js";
import {
	closedChip,
	closeGroup,
	openTabMenu,
	selectedTab,
	strip,
} from "./drivers/tab-strip.js";
import { teardown } from "./harness/index.js";

describe("a closed tab group", () => {
	afterEach(teardown);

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
