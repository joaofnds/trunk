import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const WRITTEN = ["alpha", "beta"];
const REVISED = ["alpha", "beta, revised"];

/** A file written, then revised by the commit a rebase will replay, with a
 *  later commit above it, so the plan holds two commits. */
const REVISED_NOTES: RepoSpec = {
	steps: [
		{ step: "file", path: "notes.txt", content: `${WRITTEN.join("\n")}\n` },
		{ step: "commit", message: "write the notes" },
		{ step: "file", path: "notes.txt", content: `${REVISED.join("\n")}\n` },
		{ step: "commit", message: "revise the notes" },
		{ step: "file", path: "other.txt", content: "other\n" },
		{ step: "commit", message: "add another file" },
	],
};

describe("a file's history and the interactive rebase preview", () => {
	afterEach(teardown);

	it("closes a history open over the graph when the preview opens", async () => {
		const app = await setup({ repo: REVISED_NOTES });
		await app.repo.open();
		await app.repo.selectCommit("revise the notes");
		await app.repo.openCommitFile("notes.txt");
		await app.fileHistory.pressFromDiff();
		await app.repo.contextMenu("revise the notes");

		app.contextMenu.choose("Interactive Rebase...");
		await app.rebaseEditor.focus("revise the notes");

		expect(app.fileHistory.listed()).toBe(false);
	});
});
