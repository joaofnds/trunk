import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

const FILE = "notes.txt";

const TRAILING_SPACES_ONLY: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "first\nsecond\nthird\n" },
		{ step: "commit", message: "Add notes" },
		{ step: "file", path: FILE, content: "first\nsecond   \nthird\n" },
	],
};

const RESPACED_AND_REWRITTEN: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "1\n2\n3\n4\n5\n6\n7\n8\n9\n" },
		{ step: "commit", message: "Add notes" },
		{ step: "file", path: FILE, content: "1  \n2\n3\n4\n5\n6\n7\n8\nnine\n" },
	],
};

describe("a file whose only change is whitespace", () => {
	afterEach(teardown);

	it("shows its change again from the empty view ignoring whitespace left", async () => {
		const app = await setup({ repo: TRAILING_SPACES_ONLY });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile(FILE);
		await waitFor(
			"the file's hunk",
			() => app.staging.hunkHeaders().length === 1,
		);
		await app.diffPane.toggleIgnoreWhitespace();

		await app.diffPane.showWhitespaceChanges();

		await waitFor(
			"the whitespace hunk to come back",
			() => app.staging.hunkHeaders().length === 1,
		);
		const shown = app.staging.hunkHeaders();
		expect(shown).toEqual(["@@ -1,3 +1,3 @@"]);
	});
});

describe("a file with whitespace changes beside others", () => {
	afterEach(teardown);

	it("says how many the diff leaves out until they are shown", async () => {
		const app = await setup({ repo: RESPACED_AND_REWRITTEN });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile(FILE);
		await waitFor(
			"both of the file's hunks",
			() => app.staging.hunkHeaders().length === 2,
		);
		await app.diffPane.toggleIgnoreWhitespace();
		const said = await waitFor("the notice of what is hidden", () =>
			app.diffPane.hiddenWhitespace(),
		);

		await app.diffPane.showWhitespaceChanges();

		await waitFor(
			"both hunks to come back",
			() => app.staging.hunkHeaders().length === 2,
		);
		expect(said).toBe("1 whitespace change is hidden");
		expect(app.diffPane.hiddenWhitespace()).toBeNull();
	});

	it("is marked in the list of changed files", async () => {
		const app = await setup({ repo: RESPACED_AND_REWRITTEN });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile(FILE);

		await app.diffPane.toggleIgnoreWhitespace();

		const marked = await waitFor("the mark on the file", () =>
			app.staging.hiddenWhitespaceIn(FILE),
		);
		expect(marked).toBe("1 whitespace change is hidden");
	});
});
