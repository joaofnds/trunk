import { afterEach, describe, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

const TWO_COMMITS: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a\n" },
		{ step: "commit", message: "First" },
		{ step: "file", path: "b.txt", content: "b\n" },
		{ step: "commit", message: "Second" },
	],
};

describe("a try at connecting again that the machine answers while it is under way", () => {
	afterEach(teardown);

	it("opens a commit pressed meanwhile before the try's time is up", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.machines.deltaFallsBehind();
		await app.repo.pressCommit("First");
		await app.elapseUntil("the details pane to wait for delta", () =>
			app.repo.pendingCommitSays()?.includes("delta") ? true : null,
		);

		app.machines.deltaAnswersAgain();
		app.elapse();

		await waitFor("the details of First", () =>
			app.repo.selectedCommitSummary() === "First" ? true : null,
		);
	});
});
