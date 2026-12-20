import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";

/** A file written, then edited on its second line, then without that line. */
const NOTES = {
	steps: [
		{ step: "file" as const, path: "notes.txt", content: "one\ntwo\nthree\n" },
		{ step: "commit" as const, message: "write the notes" },
		{
			step: "file" as const,
			path: "notes.txt",
			content: "one\ntwo, edited\nthree\n",
		},
		{ step: "commit" as const, message: "edit the second line" },
		{ step: "file" as const, path: "notes.txt", content: "one\nthree\n" },
		{ step: "commit" as const, message: "drop the second line" },
	],
};

describe("the history a review thread opens", () => {
	afterEach(teardown);

	it("lists a removed line's changes from the commit before the one commented on", async () => {
		const app = await setup({ repo: NOTES });
		await app.repo.open();
		await app.repo.selectCommit("drop the second line");
		await app.repo.openCommitFile("notes.txt");
		await app.review.selectLine(2);
		await app.review.commentOnSelection();
		await app.review.write("Why drop it?");
		await app.review.submit();
		await app.review.openPanel();

		await app.review.historyOfThread("Line history");

		const changes = await app.fileHistory.changes();
		expect(changes.map((change) => change.summary)).toEqual([
			"edit the second line",
			"write the notes",
		]);
	});
});
