import { tick } from "svelte";
import { afterEach, expect, it } from "vitest";

import { teardown } from "./harness/index.js";
import { openMarkdownDiff } from "./histories/markdown-lines.js";

afterEach(teardown);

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
	await app.composer.settleInSourceRow();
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
	await app.composer.settleInSourceRow();
	expect(app.composer.draft()).toEqual(draft);
	await app.diffPane.showRendered();
	await tick();

	expect(app.diffPane.rendersMarkdown()).toBe(true);
	expect(app.composer.draft()).toEqual(draft);
	expect(app.count("save_draft")).toBe(0);
});
