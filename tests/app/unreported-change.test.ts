import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { commitElsewhere, MADE_ELSEWHERE } from "./drivers/commit-elsewhere.js";
import type { AppDriver } from "./drivers/index.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: "notes.txt", content: "one\n" },
		{ step: "file", path: "plan.txt", content: "one\n" },
		{ step: "commit", message: "Add notes" },
		{ step: "file", path: "notes.txt", content: "two\n" },
	],
};

describe("a change the file system never reported", () => {
	let app: AppDriver;

	beforeEach(async () => {
		app = await setup({ repo: EDITED });
		await app.repo.open();
		await app.staging.open();
		await waitFor(
			"the edited file",
			() => app.staging.unstagedFiles().length === 1,
		);
		await app.events.windowFocusChanged(false);
	});

	afterEach(teardown);

	it("lists another edited file once the window is back in front", async () => {
		app.repo.writeWorkingTreeFile("plan.txt", "two\n");

		await app.events.windowFocusChanged(true);
		app.elapse();

		await waitFor(
			"the other file",
			() => app.staging.unstagedFiles().length === 2,
		);
		expect(app.staging.unstagedFiles()).toEqual(["M notes.txt", "M plan.txt"]);
	});

	it("draws a new commit once the window is back in front", async () => {
		commitElsewhere(app);

		await app.events.windowFocusChanged(true);
		app.elapse();

		await waitFor("the new commit", () =>
			app.repo.commitRows().includes(MADE_ELSEWHERE),
		);
		expect(app.repo.commitRows()).toEqual([
			"// WIP M 1",
			MADE_ELSEWHERE,
			"Add notes",
		]);
	});
});
