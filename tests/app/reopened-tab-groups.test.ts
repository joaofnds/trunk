import { fireEvent, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import {
	closedWork,
	missing,
	threeRepositories,
} from "./drivers/closed-tab-groups.js";
import { launch, relaunch, work } from "./drivers/saved-tabs.js";
import {
	closedChip,
	closeGroup,
	selectedTab,
	strip,
} from "./drivers/tab-strip.js";
import { teardown } from "./harness/index.js";

describe("a reopened tab group", () => {
	afterEach(teardown);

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
});
