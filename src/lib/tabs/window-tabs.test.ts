import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { WindowTabsHarness } from "../../__tests__/helpers/window-tabs-harness.js";
import type { TabGroup } from "./tab-strip.js";
import { WindowTabs } from "./window-tabs.svelte.js";

const WORK: TabGroup = {
	id: "work",
	name: "Work",
	color: 0,
	folded: false,
	members: ["/api", "/web"],
};

describe(WindowTabs, () => {
	let harness: WindowTabsHarness;

	beforeEach(() => {
		harness = new WindowTabsHarness();
	});

	afterEach(() => harness.dispose());

	it("selects the tab to the right of the selected one it closes", async () => {
		await harness.open({
			repositories: ["/api", "/web", "/docs"],
			selected: "/web",
		});

		harness.tabs.close("/web");

		expect(harness.strip).toEqual(["/api", "/docs"]);
		expect(harness.selected).toBe("/docs");
	});

	it("leaves a blank tab when the last one closes", async () => {
		await harness.open({ repositories: ["/api"], selected: "/api" });

		harness.tabs.close("/api");

		expect(harness.strip).toEqual([null]);
		expect(harness.selected).toBeNull();
	});

	it("saves the tabs a close leaves", async () => {
		await harness.open({ repositories: ["/api", "/web"], selected: "/api" });

		harness.tabs.close("/web");
		await harness.settle();

		expect(harness.saved).toEqual(["/api"]);
	});

	it("moves the selection around the ends of the strip", async () => {
		await harness.open({ repositories: ["/api", "/web"], selected: "/web" });

		harness.tabs.activateBeside(1);

		expect(harness.selected).toBe("/api");
	});

	it("changes nothing while the window takes no input", async () => {
		await harness.open({ repositories: ["/api", "/web"], selected: "/api" });
		harness.frozen = true;

		harness.tabs.activate("/web");
		harness.tabs.close("/web");
		harness.tabs.add();

		expect(harness.strip).toEqual(["/api", "/web"]);
		expect(harness.selected).toBe("/api");
	});

	it("selects the tab already showing a repository in place of the blank one it was chosen from", async () => {
		await harness.open({ repositories: ["/api"], selected: "/api" });
		harness.tabs.add();
		const { active } = harness.tabs;

		if (active) harness.tabs.show(active.id, { path: "/api/", name: "api" });

		expect(harness.strip).toEqual(["/api"]);
		expect(harness.selected).toBe("/api");
	});

	it("carries no mark of uncommitted changes to the repository a tab shows next", async () => {
		await harness.open({ repositories: ["/api"], selected: "/api" });
		harness.tabs.states
			.of("/api")
			.counted({ staged: 1, unstaged: 0, conflicted: 0 });

		harness.tabs.show("/api", { path: "/web", name: "web" });

		expect(harness.strip).toEqual(["/web"]);
		expect(harness.tabs.states.of("/api").dirty).toBe(false);
	});

	it("keeps the groups it empties when every other tab closes", async () => {
		await harness.open({
			repositories: ["/api", "/web", "/docs"],
			selected: "/docs",
			groups: [WORK],
		});

		harness.tabs.closeOthers("/docs");

		expect(harness.strip).toEqual(["/docs"]);
		expect(harness.tabs.strip.closed).toMatchObject([
			{ name: "Work", tabs: [{ repoPath: "/api" }, { repoPath: "/web" }] },
		]);
	});

	it("closes a group with every repository of it once the last fails to open", async () => {
		await harness.open(
			{
				repositories: ["/docs", "/api", "/web"],
				selected: "/docs",
				groups: [WORK],
			},
			["/api", "/web"],
		);

		await harness.drawSelected();

		expect(harness.strip).toEqual(["/docs"]);
		expect(harness.tabs.strip.closed).toMatchObject([
			{ name: "Work", tabs: [{ repoPath: "/api" }, { repoPath: "/web" }] },
		]);
	});
});
