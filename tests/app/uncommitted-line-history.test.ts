import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";

import { teardown } from "./harness/index.js";
import { openStagedNotes, STAGED } from "./histories/staged-notes.js";

const UNSTAGED = ["unstaged above", ...STAGED];

describe("the history of a line the working tree shows", () => {
	afterEach(teardown);

	it("lists a staged line's changes from where HEAD holds it", async () => {
		const app = await openStagedNotes();
		await app.staging.openStagedFile("notes.txt");

		await app.fileHistory.historyOfLine("beta, revised");

		expect(await app.fileHistory.summaries()).toEqual([
			"revise the notes",
			"write the notes",
		]);
	});

	it("lists an unstaged line's changes through what the index added above it", async () => {
		const app = await openStagedNotes();
		writeFileSync(join(app.repo.path, "notes.txt"), `${UNSTAGED.join("\n")}\n`);
		await app.events.externalChange(app.repo.path);
		app.elapse();
		await app.staging.openFile("notes.txt");

		await app.fileHistory.historyOfLine("beta, revised");

		expect(await app.fileHistory.summaries()).toEqual([
			"revise the notes",
			"write the notes",
		]);
	});
});
