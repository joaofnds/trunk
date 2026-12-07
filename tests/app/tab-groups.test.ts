import { fireEvent, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import type { TabGroup } from "../../src/lib/tab-groups.js";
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

async function relaunch(app: AppDriver) {
	await app.settled();
	await remount();
	await app.settled();
}

/** The strip's tabs and chips as it draws them, a chip by its name. */
function strip(): string[] {
	const list = screen.getByRole("tablist", { name: "Repository tabs" });
	return [
		...list.querySelectorAll<HTMLElement>(
			'[role="tab"], button[aria-expanded]',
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

function selectedTab(): string | undefined {
	return screen.getByRole("tab", { selected: true }).textContent?.trim();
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
			chip: "2",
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

		it("opens a new tab when every tab is folded away", async () => {
			const all = { ...work, members: ["first", "second"] };
			const app = await restore(["First", "Second"], [all]);

			await fireEvent.click(chip("work"));
			await app.settled();

			expect({ strip: strip(), selected: selectedTab() }).toEqual({
				strip: ["[work, 2 tabs]", "New Tab"],
				selected: "New Tab",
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
});
