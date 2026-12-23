import { afterEach, describe, expect, it } from "vitest";
import type { AppDriver } from "./drivers/index.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const ONE_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a" },
		{ step: "commit", message: "First" },
	],
};

/** The commits of the repository a tab named `tab` shows, once it shows
 *  them. */
function commitsShownIn(app: AppDriver, tab: string): Promise<string[]> {
	return app.elapseUntil(`the commits of ${tab}`, () => {
		const rows = app.repo.commitRows();
		return app.tabNames().includes(tab) && rows.length > 0 ? rows : null;
	});
}

describe("the recent picker with the user's other Macs", () => {
	afterEach(teardown);

	it("opens a repository delta lists as recent in a tab, once delta is chosen", async () => {
		const app = await setup({ repo: ONE_COMMIT, otherMachines: true });
		const folder = app.repo.path.split("/").at(-1) ?? "";
		app.machines.listRecent([app.repo.path]);
		await app.recentPicker.open();

		await app.recentPicker.enterMachine("delta");
		await app.recentPicker.choose(folder);

		await expect(commitsShownIn(app, `${folder} on delta`)).resolves.toEqual([
			"First",
		]);
	});

	it("opens an agent's worktree in a hidden folder on delta that Trunk there never opened, found by browsing delta's folders", async () => {
		const app = await setup({ repo: ONE_COMMIT, otherMachines: true });
		app.machines.listRecent([]);
		app.machines.addWorktree(".t3/worktrees/trunk/agent-1");
		await app.recentPicker.open();
		await app.recentPicker.enterMachine("delta");

		await app.recentPicker.choose("Browse folders on delta");
		await app.recentPicker.showHiddenFolders();
		await app.recentPicker.choose(".t3");
		await app.recentPicker.choose("worktrees");
		await app.recentPicker.choose("trunk");
		await app.recentPicker.choose("agent-1 Repository");

		await expect(commitsShownIn(app, "agent-1 on delta")).resolves.toEqual([
			"First",
		]);
	});
});
