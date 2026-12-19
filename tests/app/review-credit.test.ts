import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

/** One committed file carrying an uncommitted edit: commenting on that edit
 *  anchors a thread to a snapshot of the working tree. */
const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "one\ntwo\nthree\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: "a.txt", content: "one\nEDITED\nthree\n" },
	],
};

/** The same edit, committed. */
const COMMITTED: RepoSpec = {
	steps: [...EDITED.steps, { step: "commit", message: "edit the second line" }],
};

async function commentOnTheEdit(
	app: Awaited<ReturnType<typeof setup>>,
): Promise<void> {
	await waitFor("the edit's diff", () => {
		const lines = app.staging.addedLines();
		return lines.length > 0 ? lines : null;
	});
	await app.review.commentOnHunk(0);
	await app.review.write("this line needs a look");
	await app.review.submit();
	await app.diffPane.close();
	await app.review.openPanel();
}

describe("the credit of a line a review shows again", () => {
	afterEach(teardown);

	it("reads a line left uncommitted as uncommitted", async () => {
		const app = await setup({ repo: EDITED });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("a.txt");
		await commentOnTheEdit(app);

		await app.review.jumpToThread();

		expect(await app.fileHistory.creditOf("EDITED")).toBe("Uncommitted");
	});

	it("names who committed a line left on a commit", async () => {
		const app = await setup({ repo: COMMITTED });
		await app.repo.open();
		await app.repo.selectCommit("edit the second line");
		await app.repo.openCommitFile("a.txt");
		await commentOnTheEdit(app);

		await app.review.jumpToThread();

		expect(await app.fileHistory.creditOf("EDITED")).toMatch(/^Test User, /);
	});
});
