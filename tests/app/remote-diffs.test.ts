import { afterEach, describe, expect, it } from "vitest";

import { teardown } from "./harness/index.js";
import { waitForSome } from "./harness/wait.js";
import { showingItOnDelta } from "./histories/edited-on-delta.js";

describe("the diffs of a repository on another machine", () => {
	afterEach(teardown);

	it("shows its uncommitted changes, and the diff of the one selected", async () => {
		const app = await showingItOnDelta();
		await app.staging.open();

		await app.staging.openFile("a.txt");

		await expect(
			waitForSome("the diff of a.txt", () => app.staging.addedLines()),
		).resolves.toEqual(["b"]);
		expect(app.staging.unstagedFiles()).toEqual(["M a.txt", "M doc.md"]);
	});

	it("shows the diff of a file a commit touched", async () => {
		const app = await showingItOnDelta();
		await app.repo.selectCommit("First");

		await app.commitDetail.openFile("a.txt");

		await expect(
			waitForSome("the diff of a.txt", () => app.staging.addedLines()),
		).resolves.toEqual(["a"]);
	});

	it("renders the diff of a Markdown file", async () => {
		const app = await showingItOnDelta();
		await app.staging.open();
		await app.staging.openFile("doc.md");
		await waitForSome("the plain diff of doc.md", () =>
			app.staging.addedLines(),
		);

		await app.diffPane.showRendered();

		await expect(
			waitForSome("the green rendered block", () =>
				app.diffPane.renderedAdded(),
			),
		).resolves.toEqual(["fresh paragraph"]);
		expect(app.diffPane.renderedRemoved()).toEqual(["doomed paragraph"]);
	});
});
