import { afterEach, describe, expect, it } from "vitest";
import { git } from "./harness/git.js";
import { setup, teardown } from "./harness/index.js";
import { ONE_EDIT } from "./histories/one-edit.js";

describe("a commit in a repository on another machine", () => {
	afterEach(teardown);

	it("is made there from the file staged in the tab, and shows in its graph", async () => {
		const app = await setup({ repo: ONE_EDIT, otherMachines: true });
		await app.openOnDelta("First");
		await app.staging.open();
		await app.staging.stageFile("a.txt");

		await app.staging.commit("Second");

		await app.elapseUntil(
			"the commit made on delta",
			() => app.repo.commitRows()[0] === "Second",
		);
		expect(app.repo.commitRows()).toEqual(["Second", "First"]);
		await app.elapseUntil(
			"nothing left staged",
			() => app.staging.stagedFiles().length === 0,
		);
		expect(app.staging.unstagedFiles()).toEqual([]);
		expect(git(app.repo.path, ["log", "--format=%s"])).toBe("Second\nFirst\n");
		expect(git(app.repo.path, ["show", "HEAD:a.txt"])).toBe("b\n");
		expect(app.toasts()).toEqual([]);
	});
});
