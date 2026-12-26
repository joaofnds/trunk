import { afterEach, describe, expect, it } from "vitest";
import { ONE_COMMIT } from "./drivers/one-commit.js";
import { branchesOf } from "./harness/branches-of.js";
import { setup, teardown } from "./harness/index.js";

describe("a repository command on another machine during update preparation", () => {
	afterEach(teardown);

	it("is refused as busy and reaches no machine", async () => {
		const app = await setup({ repo: ONE_COMMIT, otherMachines: true });
		await app.openOnDelta("First");
		await app.updatePreparationBegins();

		const answer = app.createBranchOnDelta("made-during-the-update");

		await expect(answer).rejects.toMatchObject({ code: "update_busy" });
		expect(branchesOf(app.repo.path)).not.toContain("made-during-the-update");
	});
});
