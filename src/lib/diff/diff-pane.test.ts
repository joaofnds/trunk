import { describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
} from "../../__tests__/helpers/changed-file.js";
import { binaryFile } from "../../__tests__/helpers/diff-row-fixture.js";
import { makeFile } from "../../__tests__/helpers/factories.js";
import type { FileDiff } from "../command-replies.js";
import { changedFileOf } from "../files/shown-file.js";
import {
	type HeldDiff,
	holdsContent,
	type PaneRequest,
	paneOf,
} from "./diff-pane.js";

const source = changedFile([hunkWith("@@ -1,0 +1 @@", [added("one", 1)])]);
const readme = { ...source, path: "README.md" };
const renamed = changedFile([]);
const image = binaryFile();

function holding(
	file: FileDiff | null,
	overrides: Partial<HeldDiff> = {},
): HeldDiff {
	return {
		file,
		named: file && changedFileOf(file),
		ofCommit: true,
		selectedPath: file?.path ?? null,
		stale: false,
		...overrides,
	};
}

/** A request for the hunks of a commit's file, save what a test names. */
function request(overrides: Partial<PaneRequest> = {}): PaneRequest {
	return {
		held: holding(source),
		kind: "commit",
		superseded: false,
		loading: false,
		failed: false,
		emptyCommit: false,
		contentMode: "hunk",
		layoutMode: "inline",
		renderMode: "source",
		...overrides,
	};
}

const nothing = holding(null, { ofCommit: false });
const unlisted = holding(null, { selectedPath: "dropped.ts" });
const named = holding(null, {
	named: makeFile("a.ts"),
	selectedPath: "a.ts",
});

describe(paneOf, () => {
	it.each([
		{ pane: "hunk", when: "hunks are asked for", asks: {} },
		{
			pane: "full",
			when: "the whole file is asked for",
			asks: { contentMode: "full" },
		},
		{
			pane: "split",
			when: "the sides are asked for beside each other",
			asks: { layoutMode: "split", contentMode: "full" },
		},
		{
			pane: "rendered",
			when: "a Markdown file is to be rendered",
			asks: { held: holding(readme), renderMode: "rendered" },
		},
		{
			pane: "hunk",
			when: "a file that is not Markdown is to be rendered",
			asks: { renderMode: "rendered" },
		},
		{
			pane: "image",
			when: "the file is an image",
			asks: { held: holding(image) },
		},
		{
			pane: "hunk",
			when: "an image's path is no UTF-8 text",
			asks: { held: holding({ ...image, path_bytes: [255] }) },
		},
		{
			pane: "placeholder",
			when: "nothing is selected",
			asks: { held: nothing },
		},
		{
			pane: "empty-commit",
			when: "the commit changes nothing",
			asks: { held: holding(null), emptyCommit: true },
		},
		{
			pane: "error",
			when: "the diff failed to load",
			asks: { failed: true },
		},
		{
			pane: "rendered",
			when: "a rendered file's diff failed to load",
			asks: { held: holding(readme), renderMode: "rendered", failed: true },
		},
		{
			pane: "no-changes",
			when: "the file's diff is empty",
			asks: { held: holding(renamed) },
		},
		{
			pane: "no-changes",
			when: "the commit does not hold the file",
			asks: { held: unlisted },
		},
		{
			pane: "blank",
			when: "a file has just left the working tree's list",
			asks: { held: unlisted, kind: "unstaged" },
		},
		{
			pane: "blank",
			when: "a commit's file is still to be chosen",
			asks: { held: holding(null) },
		},
	] as const)("is $pane when $when", ({ pane, asks }) => {
		expect(paneOf(request(asks))).toBe(pane);
	});

	describe("while a diff loads", () => {
		it.each([
			{ pane: "hunk", held: holding(source), what: "the file's diff" },
			{ pane: "loading", held: named, what: "the file's name alone" },
			{ pane: "loading", held: holding(renamed), what: "no lines" },
			{ pane: "loading", held: unlisted, what: "a path without its file" },
			{ pane: "loading", held: nothing, what: "nothing" },
		])("is $pane when it holds $what", ({ pane, held }) => {
			expect(paneOf(request({ held, loading: true }))).toBe(pane);
		});
	});

	it("renders a Markdown file by its name before its diff arrives", () => {
		const held = holding(null, { named: makeFile("README.md") });

		expect(
			paneOf(request({ held, loading: true, renderMode: "rendered" })),
		).toBe("rendered");
	});

	it("is loading when what is held has the shape of another content mode", () => {
		const held = holding(source, { stale: true });

		expect(paneOf(request({ held }))).toBe("loading");
	});

	it("is loading in place of anything when the window is at another commit", () => {
		const asks = { superseded: true, emptyCommit: true, failed: true };

		expect(paneOf(request(asks))).toBe("loading");
	});
});

describe(holdsContent, () => {
	it("counts a binary file, which has no hunks", () => {
		expect(holdsContent(holding(image))).toBe(true);
	});
});
