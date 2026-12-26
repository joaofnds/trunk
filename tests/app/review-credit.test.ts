import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { commentOnTheEdit } from "./histories/commented-edit.js";
import { EDITED_LINE } from "./histories/edited-line.js";

const COMMITTED: RepoSpec = {
	steps: [
		...EDITED_LINE.steps,
		{ step: "commit", message: "edit the second line" },
	],
};

describe("the credit of a line a review shows again", () => {
	afterEach(teardown);

	it("reads a line left uncommitted as kept by the review", async () => {
		const app = await setup({ repo: EDITED_LINE });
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
		await app.commitDetail.openFile("a.txt");
		await commentOnTheEdit(app);

		await app.threads.jumpToCode();

		expect(await app.fileHistory.creditOf("EDITED")).toMatch(/^Test User, /);
	});
});

describe("the credit of a line the review covers", () => {
	afterEach(teardown);

	it("leaves the page with its diff", async () => {
		const app = await setup({ repo: EDITED_LINE });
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
