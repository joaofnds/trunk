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
	await app.review.selectNewLine(3);
	await app.review.commentOnSelection();
	await app.review.write("Explain the new wording.");
	await tick();
	const draft = app.review.composerDraft();
	expect(draft?.text).toBe("Explain the new wording.");
	expect(app.review.showsRangeExtensionHint()).toBe(true);

	await app.diffPane.showRendered();
	await tick();
	expect(app.diffPane.rendersMarkdown()).toBe(true);
	expect(app.review.composerDraft()).toEqual(draft);
	expect(app.review.showsRangeExtensionHint()).toBe(false);
	await app.diffPane.showSource();
	await tick();

	expect(app.diffPane.rendersMarkdown()).toBe(false);
	expect(app.review.composerInSourceRow()).toBe(true);
	expect(app.review.composerDraft()).toEqual(draft);
	expect(app.invokes().filter(({ cmd }) => cmd === "save_draft")).toEqual([]);
});

it("keeps an unsaved whole-file draft when switching from Rendered to Source and back", async () => {
	const app = await openMarkdownDiff();
	await app.diffPane.showRendered();
	await app.review.commentOnFile();
	await app.review.write("Explain the edits in this file.");
	await tick();
	const draft = app.review.composerDraft();
	expect(draft).toEqual({
		text: "Explain the edits in this file.",
		range: "Lines 1-3",
	});

	await app.diffPane.showSource();
	await tick();
	expect(app.review.composerInSourceRow()).toBe(true);
	expect(app.review.composerDraft()).toEqual(draft);
	await app.diffPane.showRendered();
	await tick();

	expect(app.diffPane.rendersMarkdown()).toBe(true);
	expect(app.review.composerDraft()).toEqual(draft);
	expect(app.invokes().filter(({ cmd }) => cmd === "save_draft")).toEqual([]);
});
