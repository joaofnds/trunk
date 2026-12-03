import { afterEach, describe, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const TWO_COMMITS: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a\\n" },
		{ step: "commit", message: "First" },
		{ step: "file", path: "b.txt", content: "b\\n" },
		{ step: "commit", message: "Second" },
	],
};

/** The longest the window waits between two tries at a machine. */
const LONGEST_WAIT_MS = 30_000;

describe("a machine that answers again", () => {
	afterEach(teardown);

	it("is connected with no gesture, and its tab shows what was written there meanwhile", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.loseDelta();
		app.repo.writeWorkingTreeFile("meanwhile.txt", "written while away\n");

		app.deltaAnswersAgain();
		app.advanceBy(LONGEST_WAIT_MS);

		await app.elapseUntil("the file written meanwhile", () =>
			app.repo.showsWorkingTreeRow() ? true : null,
		);
		await app.elapseUntil("the tab to say nothing of delta", () =>
			app.notConnected() === null ? true : null,
		);
	});
});
