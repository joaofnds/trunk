import { fireEvent } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import {
	ONE_COMMIT,
	repositoryCommands,
	restore,
	work,
} from "./drivers/saved-tabs.js";
import { chip, selectedTab, strip } from "./drivers/tab-strip.js";
import { remount, setup, teardown } from "./harness/index.js";

describe("folding a tab group", () => {
	afterEach(teardown);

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
