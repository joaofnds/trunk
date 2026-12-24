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
	await app.composer.commentOnHunk(0);
	await app.composer.write("this line needs a look");
	await app.composer.submit();
	await app.review.openPanel();
}

describe("the credit of a line a review shows again", () => {
	afterEach(teardown);

	it("reads a line left uncommitted as kept by the review", async () => {
		const app = await setup({ repo: EDITED });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("a.txt");
		await commentOnTheEdit(app);

		await app.threads.jumpToCode();

		expect(await app.fileHistory.creditOf("EDITED")).toBe("Kept by a review");
	});

	it("names who committed a line left on a commit", async () => {
		const app = await setup({ repo: COMMITTED });
		await app.repo.open();
		await app.repo.selectCommit("edit the second line");
		await app.repo.openCommitFile("a.txt");
		await commentOnTheEdit(app);

		await app.threads.jumpToCode();

		expect(await app.fileHistory.creditOf("EDITED")).toMatch(/^Test User, /);
	});
});

describe("the credit of a line the review covers", () => {
	afterEach(teardown);

	it("leaves the page with its diff", async () => {
		const app = await setup({ repo: EDITED });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("a.txt");
		await app.fileHistory.creditOf("EDITED");
		const beforeReview = app.fileHistory.drawnCredits();

		await app.review.openPanel();

		expect(beforeReview).toEqual(["Unstaged"]);
		expect(app.fileHistory.drawnCredits()).toEqual([]);
	});
});
