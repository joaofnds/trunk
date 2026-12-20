import { writeFileSync } from "node:fs";
import { join } from "node:path";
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

	it("lists the changes of a current-file comment's lines where the working tree holds them now", async () => {
		const app = await commentedCurrentNotes();
		writeFileSync(
			join(app.repo.path, "notes.txt"),
			"added a\nadded b\none\ntwo, edited\nthree, edited\n",
		);

		await app.review.historyOfThread("Line history");

		const changes = await app.fileHistory.changes();
		expect(changes.map((change) => change.summary)).toEqual([
			"edit the second line",
			"write the notes",
		]);
		expect(app.fileHistory.uncommittedChanges()).toEqual([]);
	});

	it("says a current-file comment's text changed since, in place of guessing its lines", async () => {
		const app = await commentedCurrentNotes();
		writeFileSync(join(app.repo.path, "notes.txt"), "one\nthree, edited\n");

		await app.review.historyOfThread("Line history");

		expect(await app.fileHistory.says()).toContain(
			"The text changed since the comment, so the file no longer holds its lines.",
		);
	});
});

/** The notes, edited on their second line and then their third, with a comment
 *  on their second line left from the file viewer, which pins it to the file's
 *  own text. The third line's edit tells the line's history from the file's. */
async function commentedCurrentNotes() {
	const steps = [
		...NOTES.steps.slice(0, 4),
		{
			step: "file" as const,
			path: "notes.txt",
			content: "one\ntwo, edited\nthree, edited\n",
		},
		{ step: "commit" as const, message: "edit the third line" },
	];
	const app = await setup({ repo: { steps } });
	await app.repo.open();
	await app.review.openPanel();
	await app.openTrackedFile("notes");
	await app.review.selectLine(2);
	await app.review.commentOnSelection();
	await app.review.write("Name this line.");
	await app.review.submit();
	await app.review.openPanel();
	return app;
}
