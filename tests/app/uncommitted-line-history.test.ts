import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const WRITTEN = ["alpha", "beta", "gamma"];
const REVISED = ["alpha", "beta, revised", "gamma"];
const STAGED = ["staged above", ...REVISED];
const UNSTAGED = ["unstaged above", ...STAGED];

/** A file written, then revised on its second line, with a line added above
 *  it in the working tree for the test to stage. */
const REVISED_NOTES: RepoSpec = {
	steps: [
		{ step: "file", path: "notes.txt", content: `${WRITTEN.join("\n")}\n` },
		{ step: "commit", message: "write the notes" },
		{ step: "file", path: "notes.txt", content: `${REVISED.join("\n")}\n` },
		{ step: "commit", message: "revise the notes" },
		{ step: "file", path: "notes.txt", content: `${STAGED.join("\n")}\n` },
	],
};

async function stagedNotes() {
	const app = await setup({ repo: REVISED_NOTES });
	await app.repo.open();
	await app.staging.open();
	await app.staging.stageFile("notes.txt");
	return app;
}

describe("the history of a line the working tree shows", () => {
	afterEach(teardown);

	it("lists a staged line's changes from where HEAD holds it", async () => {
		const app = await stagedNotes();
		await app.staging.openStagedFile("notes.txt");

		await app.fileHistory.historyOfLine("beta, revised");

		expect(
			(await app.fileHistory.changes()).map((change) => change.summary),
		).toEqual(["revise the notes", "write the notes"]);
	});

	it("lists an unstaged line's changes through what the index added above it", async () => {
		const app = await stagedNotes();
		writeFileSync(join(app.repo.path, "notes.txt"), `${UNSTAGED.join("\n")}\n`);
		await app.events.externalChange(app.repo.path);
		app.elapse();
		await app.staging.openFile("notes.txt");

		await app.fileHistory.historyOfLine("beta, revised");

		expect(
			(await app.fileHistory.changes()).map((change) => change.summary),
		).toEqual(["revise the notes", "write the notes"]);
	});
});
