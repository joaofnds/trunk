import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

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

async function previewNotes() {
	const app = await setup({ repo: REVISED_NOTES });
	await app.repo.open();
	await app.repo.contextMenu("revise the notes");
	app.contextMenu.choose("Interactive Rebase...");
	await app.rebaseEditor.focus("revise the notes");
	await app.rebaseEditor.openFile("notes.txt");
	return app;
}

describe("a file's history in the interactive rebase preview", () => {
	afterEach(teardown);

	it("shows the file before a line's change and keeps the plan", async () => {
		const app = await previewNotes();

		await app.fileHistory.showBeforeChangeOf("beta, revised", "notes.txt");

		expect(await app.fileHistory.version()).toEqual({
			path: "notes.txt",
			lines: WRITTEN,
		});
		expect(app.rebaseEditor.isOpen()).toBe(true);
	});

	it("reads the version once, over the preview alone", async () => {
		const app = await previewNotes();

		await app.fileHistory.showBeforeChangeOf("beta, revised", "notes.txt");
		await app.fileHistory.version();

		expect(app.fileHistory.mountedVersions()).toBe(1);
	});

	it("finds text in the version rather than the diff it covers", async () => {
		const app = await previewNotes();
		await app.fileHistory.showBeforeChangeOf("beta, revised", "notes.txt");
		await app.fileHistory.version();

		await app.events.searchToggle();
		await app.search.query("beta");

		await expect(
			waitFor("the version's matches", () => app.search.matchCount()),
		).resolves.toBe("1 of 1");
	});

	it("offers no way to the graph from a version, which the plan covers", async () => {
		const app = await previewNotes();
		await app.fileHistory.showBeforeChangeOf("beta, revised", "notes.txt");
		await app.fileHistory.version();

		expect(app.fileHistory.offersGraph()).toBe(false);
	});

	it("returns from a version to the rebase diff on Escape", async () => {
		const app = await previewNotes();
		await app.fileHistory.showBeforeChangeOf("beta, revised", "notes.txt");

		await app.fileHistory.escapeToDiff();

		expect(app.fileHistory.shownPath()).toBe("notes.txt");
		expect(app.rebaseEditor.isOpen()).toBe(true);
	});

	it("offers only the SHA from a listed change's menu", async () => {
		const app = await previewNotes();
		await app.fileHistory.pressFromDiff();

		await app.fileHistory.contextMenu("write the notes");

		expect(app.contextMenu.items()).toEqual([
			{ label: "Copy SHA", enabled: true },
		]);
	});

	it("closes the history with the preview", async () => {
		const app = await previewNotes();
		await app.fileHistory.pressFromDiff();

		await app.rebaseEditor.cancel();

		expect(app.fileHistory.listed()).toBe(false);
	});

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
