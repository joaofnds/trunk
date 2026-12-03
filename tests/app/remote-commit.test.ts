import { execFileSync } from "node:child_process";
import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

/** A commit, then an edit no commit holds, which is what there is to commit. */
const ONE_EDIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a\n" },
		{ step: "commit", message: "First" },
		{ step: "file", path: "a.txt", content: "b\n" },
	],
};

/** What git says of the repository where it is kept, read without the window. */
function git(repoPath: string, ...args: string[]): string {
	return execFileSync("git", args, { cwd: repoPath, encoding: "utf8" });
}

describe("a commit in a repository on another machine", () => {
	afterEach(teardown);

	it("is made there from the file staged in the tab, and shows in its graph", async () => {
		const app = await setup({ repo: ONE_EDIT, otherMachines: true });
		await app.openOnDelta("First");
		await app.staging.open();
		await app.staging.stageFile("a.txt");

		await app.staging.commit("Second");

		await expect(
			app.elapseUntil("the commit made on delta", () => {
				const rows = app.repo.commitRows();
				return rows.includes("Second") ? rows : null;
			}),
		).resolves.toEqual(["Second", "First"]);
		await expect(
			app.elapseUntil("nothing left staged", () =>
				app.staging.stagedFiles().length === 0
					? app.staging.unstagedFiles()
					: null,
			),
		).resolves.toEqual([]);
		expect(git(app.repo.path, "log", "--format=%s")).toBe("Second\nFirst\n");
		expect(git(app.repo.path, "show", "HEAD:a.txt")).toBe("b\n");
		expect(app.toasts()).toEqual([]);
	});
});
