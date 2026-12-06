import { execFileSync } from "node:child_process";
import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const ONE_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a\n" },
		{ step: "commit", message: "First" },
	],
};

function branches(repoPath: string): string[] {
	return execFileSync("git", ["branch", "--format=%(refname:short)"], {
		cwd: repoPath,
		encoding: "utf8",
	})
		.split("\n")
		.filter(Boolean);
}

describe("a repository command on another machine during update preparation", () => {
	afterEach(teardown);

	it("is refused as busy and reaches no machine", async () => {
		const app = await setup({ repo: ONE_COMMIT, otherMachines: true });
		await app.openOnDelta("First");
		await app.updatePreparationBegins();

		const answer = app.createBranchOnDelta("made-during-the-update");

		await expect(answer).rejects.toMatchObject({ code: "update_busy" });
		expect(branches(app.repo.path)).not.toContain("made-during-the-update");
	});
});
