import { afterEach, describe, expect, it } from "vitest";
import type { AppDriver } from "./drivers/index.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

/** A commit, then an edit to a text file and to a Markdown file that no commit
 *  holds. The Markdown edit deletes a paragraph at the top and adds one at the
 *  bottom, so its rendered diff is one red block and one green one. */
const EDITED_SINCE_ITS_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a\n" },
		{
			step: "file",
			path: "doc.md",
			content: "# Title\n\ndoomed paragraph\n\n## Section\n\nbody\n",
		},
		{ step: "commit", message: "First" },
		{ step: "file", path: "a.txt", content: "b\n" },
		{
			step: "file",
			path: "doc.md",
			content: "# Title\n\n## Section\n\nbody\n\nfresh paragraph\n",
		},
	],
};

/** The application with that repository on delta open in its tab. */
async function showingItOnDelta(): Promise<AppDriver> {
	const app = await setup({
		repo: EDITED_SINCE_ITS_COMMIT,
		otherMachines: true,
	});
	await app.openByName(`ssh://delta${app.repo.path}`);
	await app.elapseUntil("the commits of the repository on delta", () =>
		app.repo.commitRows().includes("First") ? true : null,
	);

	return app;
}

function nonEmpty(lines: string[]): string[] | null {
	return lines.length > 0 ? lines : null;
}

describe("the diffs of a repository on another machine", () => {
	afterEach(teardown);

	it("shows its uncommitted changes, and the diff of the one selected", async () => {
		const app = await showingItOnDelta();
		await app.staging.open();

		await app.staging.openFile("a.txt");

		await expect(
			waitFor("the diff of a.txt", () => nonEmpty(app.staging.addedLines())),
		).resolves.toEqual(["b"]);
		expect(app.staging.unstagedFiles()).toEqual(["M a.txt", "M doc.md"]);
	});

	it("shows the diff of a file a commit touched", async () => {
		const app = await showingItOnDelta();
		await app.repo.selectCommit("First");

		await app.repo.openCommitFile("a.txt");

		await expect(
			waitFor("the diff of a.txt", () => nonEmpty(app.staging.addedLines())),
		).resolves.toEqual(["a"]);
	});

	it("renders the diff of a Markdown file", async () => {
		const app = await showingItOnDelta();
		await app.staging.open();
		await app.staging.openFile("doc.md");
		await waitFor("the plain diff of doc.md", () =>
			nonEmpty(app.staging.addedLines()),
		);

		await app.diffPane.showRendered();

		await expect(
			waitFor("the green rendered block", () =>
				nonEmpty(app.diffPane.renderedAdded()),
			),
		).resolves.toEqual(["fresh paragraph"]);
		expect(app.diffPane.renderedRemoved()).toEqual(["doomed paragraph"]);
	});
});
