import { tick } from "svelte";
import { afterEach, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const FILE = "README.md";
const REPO: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "# Project\n\nBefore.\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: FILE, content: "# Project\n\nAfter.\n" },
	],
};

afterEach(teardown);

async function openMarkdownDiff() {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile(FILE);

	return app;
}

it("keeps an unsaved line draft when switching between Source and Rendered", async () => {
	const app = await openMarkdownDiff();
	await app.diffPane.showFullFile();
	await app.composer.selectNewLine(3);
	await app.composer.commentOnSelection();
	await app.composer.write("Explain the new wording.");
	await tick();
	const draft = app.composer.draft();
	expect(draft?.text).toBe("Explain the new wording.");
	expect(app.composer.showsRangeExtensionHint()).toBe(true);

	await app.diffPane.showRendered();
	await tick();
	expect(app.diffPane.rendersMarkdown()).toBe(true);
	expect(app.composer.draft()).toEqual(draft);
	expect(app.composer.showsRangeExtensionHint()).toBe(false);
	await app.diffPane.showSource();
	await tick();

	expect(app.diffPane.rendersMarkdown()).toBe(false);
	expect(app.composer.inSourceRow()).toBe(true);
	expect(app.composer.draft()).toEqual(draft);
	expect(app.count("save_draft")).toBe(0);
});

it("keeps an unsaved whole-file draft when switching from Rendered to Source and back", async () => {
	const app = await openMarkdownDiff();
	await app.diffPane.showRendered();
	await app.composer.commentOnFile();
	await app.composer.write("Explain the edits in this file.");
	await tick();
	const draft = app.composer.draft();
	expect(draft).toEqual({
		text: "Explain the edits in this file.",
		range: "Lines 1-3",
	});

	await app.diffPane.showSource();
	await tick();
	expect(app.composer.inSourceRow()).toBe(true);
	expect(app.composer.draft()).toEqual(draft);
	await app.diffPane.showRendered();
	await tick();

	expect(app.diffPane.rendersMarkdown()).toBe(true);
	expect(app.composer.draft()).toEqual(draft);
	expect(app.count("save_draft")).toBe(0);
});
