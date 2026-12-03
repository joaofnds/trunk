import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const TWO_COMMITS: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a" },
		{ step: "commit", message: "First" },
		{ step: "file", path: "b.txt", content: "b" },
		{ step: "commit", message: "Second" },
	],
};

describe("undo in a repository on another machine", () => {
	afterEach(teardown);

	it("puts back with Redo the commit Undo took away", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openByName(`ssh://delta${app.repo.path}`);
		await app.toolbar.undo();
		await app.elapseUntil("the undone commit to leave the graph", () =>
			app.repo.commitRows().includes("Second") ? null : true,
		);

		await app.toolbar.redo();

		await expect(
			app.elapseUntil("the redone commit", () => {
				const rows = app.repo.commitRows();
				return rows.includes("Second") ? rows : null;
			}),
		).resolves.toEqual(["Second", "First"]);
		expect(app.toasts()).toEqual([]);
	});
});
