import { basename } from "node:path";
import { fireEvent, screen, within } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import {
	type MachineMemory,
	NO_MACHINES,
} from "../../src/lib/machine-groups.js";
import type { ClosedGroup, TabGroup } from "../../src/lib/tab-groups.js";
import type { PersistedTab } from "../../src/lib/tab-types.js";
import { openContextMenu } from "./drivers/dom.js";
import type { AppDriver } from "./drivers/index.js";
import type { RepoSpec } from "./harness/host-client.js";
import { remount, setup, teardown } from "./harness/index.js";

const work: TabGroup = {
	id: "work",
	name: "work",
	color: 2,
	folded: false,
	members: ["second", "third"],
};

const ONE_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "README.md", content: "hello\n" },
		{ step: "commit", message: "Add readme" },
	],
};

/** Restores saved tabs named for their ids, and the groups saved with them. */
async function restore(
	names: string[],
	groups: readonly TabGroup[] = [],
	active = names[0],
) {
	const app = await setup();
	await app.settled();
	await app.seedPref(
		"open_tabs",
		names.map((repoName) => ({
			id: repoName.toLowerCase(),
			repoPath: null,
			repoName,
		})),
	);
	await app.seedPref("tab_groups", { groups });
	await app.seedPref("active_tab_id", active.toLowerCase());
	await remount();
	await app.settled();
	return app;
}

interface Session {
	readonly open: readonly PersistedTab[];
	readonly groups?: readonly TabGroup[];
	readonly closed?: readonly ClosedGroup<PersistedTab>[];
	readonly active?: string;
	/** Absent, as in a file written before machines had groups. */
	readonly machines?: MachineMemory;
}

/** Seeds a repository for each name and returns the saved tab of each, by
 *  name, its id the name in lowercase. */
async function seedRepositories(app: AppDriver, names: readonly string[]) {
	const tabs = new Map<string, PersistedTab>();
	for (const repoName of names) {
		const repoPath = await app.seedRepo(ONE_COMMIT);
		tabs.set(repoName, { id: repoName.toLowerCase(), repoPath, repoName });
	}
	return (name: string): PersistedTab => {
		const tab = tabs.get(name);
		if (tab === undefined) throw new Error(`no repository named ${name}`);
		return tab;
	};
}

/** Saves the tabs and groups of a session and launches the app on them. */
async function launch(app: AppDriver, session: Session) {
	await app.seedPref("open_tabs", session.open);
	await app.seedPref("tab_groups", {
		groups: session.groups ?? [],
		closed: session.closed ?? [],
		...(session.machines && { machines: session.machines }),
	});
	await app.seedPref("active_tab_id", session.active ?? session.open[0]?.id);
	await relaunch(app);
}

async function relaunch(app: AppDriver) {
	await app.settled();
	await remount();
	await app.settled();
}

function tabStrip(): HTMLElement {
	return screen.getByRole("tablist", { name: "Repository tabs" });
}

/** The strip's tabs and chips as it draws them, a chip by its name. */
function strip(): string[] {
	const list = tabStrip();
	return [
		...list.querySelectorAll<HTMLElement>(
			'[role="tab"], [data-kind="chip"] > button, [data-kind="closed"] > button',
		),
	].map((item) =>
		item.role === "tab"
			? (item.textContent?.trim() ?? "")
			: `[${item.getAttribute("aria-label")}]`,
	);
}

/** The lane color a chip's group is drawn in. */
function laneOf(element: HTMLElement): string | undefined {
	return element
		.closest<HTMLElement>("[data-kind]")
		?.style.getPropertyValue("--lane");
}

/** The commands that opened or closed a repository, in order. */
function repositoryCommands(app: AppDriver): string[] {
	return app
		.invokes()
		.map(({ cmd }) => cmd)
		.filter((cmd) => /^(open|close|force_close)_repo$/.test(cmd));
}

/** The selected tab in the strip, which an open repository's own tabs, such
 *  as the commit form's, do not count toward. */
function selectedTab(): string | undefined {
	return within(tabStrip())
		.getByRole("tab", { selected: true })
		.textContent?.trim();
}

function chip(name: string): HTMLElement {
	return screen.getByRole("button", { name: new RegExp(`^${name},`) });
}

async function openTabMenu(app: AppDriver, name: string) {
	await openContextMenu(
		screen.getByRole("tab", { name }),
		app.contextMenu,
		`the ${name} tab`,
	);
}

describe("tab groups", () => {
	afterEach(teardown);

	describe("from a tab's menu", () => {
		it("puts the tab under a new chip on Add to New Group", async () => {
			const app = await restore(["First", "Second", "Third"]);

			await openTabMenu(app, "Second");
			app.contextMenu.choose("Add to New Group");
			await app.settled();

			expect(strip()).toEqual([
				"First",
				"[Unnamed group, 1 tab]",
				"Second",
				"Third",
			]);
		});

		it("offers each open group but the tab's own", async () => {
			const play = { ...work, id: "play", name: "play", members: ["fourth"] };
			const app = await restore(
				["First", "Second", "Third", "Fourth"],
				[work, play],
			);

			await openTabMenu(app, "Second");

			expect(
				app.contextMenu
					.items()
					.map(({ label }) => label)
					.filter((label) => label.startsWith("Add to")),
			).toEqual(["Add to New Group", 'Add to Group "play"']);
		});

		it("names a group without a name by its first tab and how many follow", async () => {
			const unnamed = { ...work, id: "unnamed", name: "" };
			const blank = { ...work, id: "blank", name: "   ", members: ["fourth"] };
			const app = await restore(
				["First", "Second", "Third", "Fourth"],
				[unnamed, blank],
			);

			await openTabMenu(app, "First");

			expect(
				app.contextMenu
					.items()
					.map(({ label }) => label)
					.filter((label) => label.startsWith("Add to")),
			).toEqual([
				"Add to New Group",
				'Add to Group "Second" and 1 Other Tab',
				'Add to Group "Fourth"',
			]);
		});

		it("moves the tab to the end of the group it is added to", async () => {
			const app = await restore(["First", "Second", "Third", "Fourth"], [work]);

			await openTabMenu(app, "First");
			app.contextMenu.choose('Add to Group "work"');
			await app.settled();

			expect(strip()).toEqual([
				"[work, 3 tabs]",
				"Second",
				"Third",
				"First",
				"Fourth",
			]);
		});

		it.each([
			{
				gesture: "Move Left",
				name: "Second",
				after: ["First", "Second", "[work, 1 tab]", "Third"],
			},
			{
				gesture: "Move Right",
				name: "Third",
				after: ["First", "[work, 1 tab]", "Second", "Third"],
			},
		])(
			"takes the $name tab out of its group in place on $gesture",
			async ({ gesture, name, after }) => {
				const app = await restore(["First", "Second", "Third"], [work]);

				await openTabMenu(app, name);
				app.contextMenu.choose(gesture);
				await app.settled();

				expect(strip()).toEqual(after);
			},
		);
	});

	describe("in its editor", () => {
		function nameField(): HTMLInputElement {
			return screen.getByRole<HTMLInputElement>("textbox", {
				name: "Group name",
			});
		}

		it("keeps repository shortcuts out of the group editor", async () => {
			await restore(["First", "Second", "Third"], [work]);
			await fireEvent.contextMenu(chip("work"));
			await fireEvent.keyDown(nameField(), { key: "Tab", ctrlKey: true });
			await fireEvent.keyDown(nameField(), { key: "w", metaKey: true });
			expect(strip()).toEqual(["First", "[work, 2 tabs]", "Second", "Third"]);
			expect(selectedTab()).toBe("First");
		});

		it("opens on a new group with its name ready to type", async () => {
			const app = await restore(["First", "Second"]);

			await openTabMenu(app, "Second");
			app.contextMenu.choose("Add to New Group");
			await app.settled();

			expect(document.activeElement).toBe(nameField());
		});

		it("keeps the name and color it gives the group across a relaunch", async () => {
			const app = await restore(["First", "Second", "Third"], [work]);
			await fireEvent.contextMenu(chip("work"));
			await fireEvent.input(nameField(), { target: { value: "web" } });
			await fireEvent.click(screen.getByRole("button", { name: "Green" }));

			await relaunch(app);

			expect({
				chip: chip("web").getAttribute("aria-label"),
				lane: laneOf(chip("web")),
			}).toEqual({ chip: "web, 2 tabs", lane: "var(--lane-4)" });
		});

		it("leaves every tab open where it was on Ungroup", async () => {
			const app = await restore(["First", "Second", "Third"], [work]);
			await fireEvent.contextMenu(chip("work"));

			await fireEvent.click(screen.getByRole("button", { name: "Ungroup" }));
			await app.settled();

			expect(strip()).toEqual(["First", "Second", "Third"]);
		});
	});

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

	describe("folding", () => {
		it("keeps every folded tab's repository open", async () => {
			const app = await setup({ repo: ONE_COMMIT });
			await app.settled();
			await app.seedPref("open_tabs", [
				{ id: "first", repoPath: null, repoName: "First" },
				{ id: "second", repoPath: app.repo.path, repoName: "Second" },
				{ id: "third", repoPath: null, repoName: "Third" },
			]);
			await app.seedPref("tab_groups", { groups: [work] });
			await app.seedPref("active_tab_id", "second");
			await remount();
			await app.settled();

			await fireEvent.click(chip("work"));
			await app.settled();

			expect({
				strip: strip(),
				commands: repositoryCommands(app),
			}).toEqual({
				strip: ["First", "[work, 2 tabs]"],
				commands: ["open_repo"],
			});
		});

		it("selects the nearest tab to the right outside the folded group", async () => {
			const app = await restore(
				["First", "Second", "Third", "Fourth"],
				[work],
				"Second",
			);

			await fireEvent.click(chip("work"));
			await app.settled();

			expect(selectedTab()).toBe("Fourth");
		});

		it("selects the nearest tab to the left when none is to the right", async () => {
			const app = await restore(["First", "Second", "Third"], [work], "Third");

			await fireEvent.click(chip("work"));
			await app.settled();

			expect(selectedTab()).toBe("First");
		});

		it("keeps the active repository visible when folding the last open group", async () => {
			const all = { ...work, members: ["first", "second"] };
			const app = await restore(["First", "Second"], [all]);

			await fireEvent.click(chip("work"));
			await app.settled();

			expect({ strip: strip(), selected: selectedTab() }).toEqual({
				strip: ["[work, 2 tabs]", "First"],
				selected: "First",
			});
		});

		it("stays folded when the selected tab beside it closes", async () => {
			const folded = { ...work, folded: true, members: ["third", "fourth"] };
			const app = await restore(
				["First", "Second", "Third", "Fourth"],
				[folded],
				"Second",
			);

			await fireEvent.keyDown(window, { key: "w", metaKey: true });
			await app.settled();

			expect({ strip: strip(), selected: selectedTab() }).toEqual({
				strip: ["First", "[work, 2 tabs]"],
				selected: "First",
			});
		});

		it("unfolds the group of a tab the keys select", async () => {
			const folded = { ...work, folded: true };
			const app = await restore(["First", "Second", "Third"], [folded]);

			await fireEvent.keyDown(window, { key: "2", metaKey: true });
			await app.settled();

			expect({ strip: strip(), selected: selectedTab() }).toEqual({
				strip: ["First", "[work, 2 tabs]", "Second", "Third"],
				selected: "Second",
			});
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

	describe("closed", () => {
		const closedWork = (
			...tabs: PersistedTab[]
		): ClosedGroup<PersistedTab> => ({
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

		it("closes every repository in the group on Close Group and keeps its chip in place", async () => {
			const { app, tab } = await threeRepositories();
			await launch(app, {
				open: [tab("First"), tab("Second"), tab("Third")],
				groups: [work],
				active: "second",
			});
			const before = repositoryCommands(app).length;
			await fireEvent.contextMenu(chip("work"));

			await fireEvent.click(
				screen.getByRole("button", { name: "Close Group" }),
			);
			await app.settled();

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

		function closedChip(name: string): HTMLElement {
			return screen.getByRole("button", {
				name: new RegExp(`^${name}, .*, closed$`),
			});
		}

		/** A saved tab on a repository that is not there. */
		function missing(app: AppDriver, repoName: string): PersistedTab {
			return {
				id: repoName.toLowerCase(),
				repoPath: `${app.home}/${repoName}`,
				repoName,
			};
		}

		it("stays closed across a relaunch after Close Group", async () => {
			const { app, tab } = await threeRepositories();
			await launch(app, {
				open: [tab("First"), tab("Second"), tab("Third")],
				groups: [work],
			});
			await fireEvent.contextMenu(chip("work"));
			await fireEvent.click(
				screen.getByRole("button", { name: "Close Group" }),
			);

			await relaunch(app);

			expect(strip()).toEqual(["First", "[work, 2 tabs, closed]"]);
		});

		it("drops the automatic blank on reopening the last group after a restart", async () => {
			const { app, tab } = await threeRepositories();
			await launch(app, {
				open: [tab("Second"), tab("Third")],
				groups: [work],
			});
			await fireEvent.contextMenu(chip("work"));
			await fireEvent.click(
				screen.getByRole("button", { name: "Close Group" }),
			);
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
			await fireEvent.contextMenu(chip("work"));
			await fireEvent.click(
				screen.getByRole("button", { name: "Close Group" }),
			);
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
			await fireEvent.contextMenu(chip("work"));
			await fireEvent.click(
				screen.getByRole("button", { name: "Close Group" }),
			);
			await app.settled();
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
		])(
			"keeps each group $gesture empties closed",
			async ({ gesture, after }) => {
				const { app, tab } = await threeRepositories();
				await launch(app, {
					open: [tab("First"), tab("Second"), tab("Third")],
					groups: [{ ...work, folded: true }],
				});
				await openTabMenu(app, "First");

				app.contextMenu.choose(gesture);
				await app.settled();

				expect(strip()).toEqual(after);
			},
		);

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
	describe("a machine's group", () => {
		/** Seeds a repository for each name, the first on this machine and the
		 *  rest on delta. Returns the saved tab of each by name, and the labels
		 *  the strip draws a remote one with: its folder alone inside delta's
		 *  group, whose chip names the machine, and its folder and its machine
		 *  outside it. */
		async function onDelta(names: readonly string[]) {
			const app = await setup({ otherMachines: true });
			await app.settled();
			const seeded = await seedRepositories(app, names);
			const tabs = new Map<string, PersistedTab>();
			for (const [index, name] of names.entries()) {
				const tab = seeded(name);
				const repoPath =
					index === 0 ? tab.repoPath : `tailnet://delta${tab.repoPath}`;
				tabs.set(name, { ...tab, repoPath });
			}
			const tab = (name: string) => tabs.get(name) ?? seeded(name);
			const folder = (name: string) => basename(seeded(name).repoPath ?? "");
			const alone = (name: string) => `${folder(name)} delta`;
			return { app, tab, folder, alone };
		}

		const deltaTabs: TabGroup = {
			id: "delta-tabs",
			name: "delta",
			color: 3,
			folded: false,
			members: ["second"],
		};
		const remembered: MachineMemory = {
			...NO_MACHINES,
			groups: [{ machine: "delta", group: "delta-tabs", color: 3 }],
		};

		/** The tab the strip shows with this text. */
		function shownTab(label: string): HTMLElement | undefined {
			return within(tabStrip())
				.queryAllByRole("tab")
				.find((tab) => tab.textContent?.trim() === label);
		}

		async function openShownTabMenu(app: AppDriver, label: string) {
			const tab = shownTab(label);
			if (tab === undefined) throw new Error(`no tab shows ${label}`);
			await openContextMenu(tab, app.contextMenu, `the ${label} tab`);
		}

		/** Opens a saved tab's repository in a new tab and waits for its label. */
		async function openInNewTab(
			app: AppDriver,
			tab: PersistedTab,
			label: string,
		) {
			await app.newTab();
			await app.openByName(tab.repoPath ?? "");
			await app.elapseUntil(`the tab of ${label}`, () =>
				shownTab(label) ? true : null,
			);
			await app.settled();
		}

		async function closeTab(app: AppDriver, label: string) {
			let holder: HTMLElement | null = shownTab(label) ?? null;
			while (
				holder &&
				!within(holder).queryByRole("button", { name: "Close tab" })
			)
				holder = holder.parentElement;
			if (holder === null) throw new Error(`no close button for ${label}`);
			await fireEvent.click(
				within(holder).getByRole("button", { name: "Close tab" }),
			);
			await app.settled();
		}

		it("makes the group of a machine for the first repository opened on it", async () => {
			const { app, tab, folder } = await onDelta(["First", "Second"]);
			await launch(app, { open: [tab("First")], machines: NO_MACHINES });

			await openInNewTab(app, tab("Second"), folder("Second"));

			expect(strip()).toEqual(["First", "[delta, 1 tab]", folder("Second")]);
		});

		it("puts a repository at the end of its machine's group and unfolds it", async () => {
			const { app, tab, folder } = await onDelta(["First", "Second", "Third"]);
			await launch(app, {
				open: [tab("Second"), tab("First")],
				groups: [{ ...deltaTabs, folded: true }],
				machines: remembered,
				active: "first",
			});

			await openInNewTab(app, tab("Third"), folder("Third"));

			expect(strip()).toEqual([
				"[delta, 2 tabs]",
				folder("Second"),
				folder("Third"),
				"First",
			]);
		});

		it("reopens a machine's closed group whole with the repository at its end", async () => {
			const { app, tab, folder } = await onDelta(["First", "Second", "Third"]);
			const { members: _, folded: __, ...closed } = deltaTabs;
			await launch(app, {
				open: [tab("First")],
				closed: [{ ...closed, after: "first", tabs: [tab("Second")] }],
				machines: remembered,
			});

			await openInNewTab(app, tab("Third"), folder("Third"));

			expect({ strip: strip(), selected: selectedTab() }).toEqual({
				strip: ["First", "[delta, 2 tabs]", folder("Second"), folder("Third")],
				selected: folder("Third"),
			});
		});

		it("makes a machine's group again in the color the user gave it", async () => {
			const { app, tab, folder } = await onDelta(["First", "Second", "Third"]);
			await launch(app, {
				open: [tab("First"), tab("Second")],
				groups: [deltaTabs],
				machines: remembered,
			});
			await fireEvent.contextMenu(chip("delta"));
			await fireEvent.click(screen.getByRole("button", { name: "Green" }));
			await fireEvent.click(
				screen.getByRole("button", { name: "Close Group" }),
			);
			await app.settled();
			await openContextMenu(
				screen.getByRole("button", { name: /^delta, .*, closed$/ }),
				app.contextMenu,
				"the closed delta chip",
			);
			app.contextMenu.choose("Forget Group");
			await app.settled();

			await openInNewTab(app, tab("Third"), folder("Third"));

			expect(laneOf(chip("delta"))).toBe("var(--lane-4)");
		});

		it("opens a repository moved out of its machine's group outside it again", async () => {
			const { app, tab, folder, alone } = await onDelta([
				"First",
				"Second",
				"Third",
			]);
			await launch(app, {
				open: [tab("Second"), tab("Third"), tab("First")],
				groups: [{ ...deltaTabs, members: ["second", "third"] }],
				machines: remembered,
				active: "first",
			});
			await openShownTabMenu(app, folder("Third"));
			app.contextMenu.choose("Move Right");
			await app.settled();
			await closeTab(app, alone("Third"));

			await openInNewTab(app, tab("Third"), alone("Third"));

			expect(strip()).toEqual([
				"[delta, 1 tab]",
				folder("Second"),
				"First",
				alone("Third"),
			]);
		});

		it("opens a repository moved back into its machine's group inside it again", async () => {
			const { app, tab, folder, alone } = await onDelta([
				"First",
				"Second",
				"Third",
			]);
			await launch(app, {
				open: [tab("Second"), tab("First"), tab("Third")],
				groups: [deltaTabs],
				machines: { ...remembered, placed: [tab("Third").repoPath ?? ""] },
				active: "first",
			});
			await openShownTabMenu(app, alone("Third"));
			app.contextMenu.choose('Add to Group "delta"');
			await app.settled();
			await closeTab(app, folder("Third"));

			await openInNewTab(app, tab("Third"), folder("Third"));

			expect(strip()).toEqual([
				"[delta, 2 tabs]",
				folder("Second"),
				folder("Third"),
				"First",
			]);
		});

		it("makes no group again for a machine whose group the user ungrouped", async () => {
			const { app, tab, alone } = await onDelta(["First", "Second", "Third"]);
			await launch(app, {
				open: [tab("Second"), tab("First")],
				groups: [deltaTabs],
				machines: remembered,
				active: "first",
			});
			await fireEvent.contextMenu(chip("delta"));
			await fireEvent.click(screen.getByRole("button", { name: "Ungroup" }));
			await app.settled();

			await openInNewTab(app, tab("Third"), alone("Third"));

			expect(strip()).toEqual([alone("Second"), "First", alone("Third")]);
		});

		it("gives a new group a color no machine keeps", async () => {
			const { app, tab } = await onDelta(["First"]);
			await launch(app, {
				open: [tab("First")],
				machines: {
					...NO_MACHINES,
					groups: [{ machine: "delta", group: "gone", color: 0 }],
				},
			});
			await openTabMenu(app, "First");

			app.contextMenu.choose("Add to New Group");
			await app.settled();

			expect(laneOf(chip("Unnamed group"))).toBe("var(--lane-1)");
		});

		describe("with Group each machine's tabs off", () => {
			async function turnOffGrouping(app: AppDriver) {
				await app.events.settingsChosen();
				const dialog = await screen.findByRole("dialog", { name: "Settings" });
				await fireEvent.click(
					within(dialog).getByRole("option", { name: "Tabs" }),
				);
				await fireEvent.click(
					within(dialog).getByRole("switch", {
						name: "Group each machine's tabs",
					}),
				);
				await fireEvent.click(
					within(dialog).getByRole("button", { name: "Close" }),
				);
				await app.settled();
			}

			it("makes no group and leaves the machines' groups as they are", async () => {
				const { app, tab, folder, alone } = await onDelta([
					"First",
					"Second",
					"Third",
				]);
				await launch(app, {
					open: [tab("Second"), tab("First")],
					groups: [deltaTabs],
					machines: remembered,
					active: "first",
				});
				await turnOffGrouping(app);

				await openInNewTab(app, tab("Third"), alone("Third"));

				expect(strip()).toEqual([
					"[delta, 1 tab]",
					folder("Second"),
					"First",
					alone("Third"),
				]);
			});

			it("stays off across a relaunch", async () => {
				const { app, tab } = await onDelta(["First"]);
				await launch(app, { open: [tab("First")], machines: NO_MACHINES });
				await turnOffGrouping(app);

				await relaunch(app);
				await app.events.settingsChosen();
				const dialog = await screen.findByRole("dialog", { name: "Settings" });
				await fireEvent.click(
					within(dialog).getByRole("option", { name: "Tabs" }),
				);

				expect(
					within(dialog)
						.getByRole("switch", { name: "Group each machine's tabs" })
						.getAttribute("aria-checked"),
				).toBe("false");
			});

			it("gathers nothing at the first launch", async () => {
				const { app, tab, alone } = await onDelta(["First", "Second"]);
				await app.seedPref("group_machine_tabs", false);

				await launch(app, { open: [tab("First"), tab("Second")] });

				expect(strip()).toEqual(["First", alone("Second")]);
			});
		});

		it("gathers the tabs saved before machines had groups at the first launch", async () => {
			const { app, tab, folder } = await onDelta(["First", "Second", "Third"]);

			await launch(app, { open: [tab("First"), tab("Second"), tab("Third")] });

			expect(strip()).toEqual([
				"First",
				"[delta, 2 tabs]",
				folder("Second"),
				folder("Third"),
			]);
		});

		it("leaves the tabs where they are once the machines' groups were saved", async () => {
			const { app, tab, alone } = await onDelta(["First", "Second"]);

			await launch(app, {
				open: [tab("First"), tab("Second")],
				machines: NO_MACHINES,
			});

			expect(strip()).toEqual(["First", alone("Second")]);
		});
	});
});
