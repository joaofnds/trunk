import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { TWO_COMMITS } from "./histories/two-commits.js";

describe("undo in a repository on another machine", () => {
	afterEach(teardown);

	it("puts back with Redo the commit Undo took away", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.toolbar.undo();
		await app.elapseUntil("the undone commit to leave the graph", () =>
			app.repo.commitRows().includes("Second") ? null : true,
		);

		await app.toolbar.redo();

		await expect(
			app.elapseUntil("the redone commit", () => {
				const rows = app.repo.commitRows();
				return rows[0] === "Second" ? rows : null;
			}),
		).resolves.toEqual(["Second", "First"]);
		expect(app.toasts()).toEqual([]);
	});
});
