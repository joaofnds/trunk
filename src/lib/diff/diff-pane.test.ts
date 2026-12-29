import { describe, expect, it } from "vitest";
import { changedFile } from "../../__tests__/helpers/changed-file.js";
import {
	holding,
	paneRequest,
	source,
} from "../../__tests__/helpers/diff/pane-request.js";
import { binaryFile } from "../../__tests__/helpers/diff-row-fixture.js";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { holdsContent, paneOf } from "./diff-pane.js";

const readme = { ...source, path: "README.md" };
const renamed = changedFile([]);
const image = binaryFile();
const archive = { ...image, path: "assets/bundle.zip" };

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
			pane: "no-lines",
			when: "the file is binary and no image",
			asks: { held: holding(archive) },
		},
		{
			pane: "no-lines",
			when: "an image's path is no UTF-8 text",
			asks: { held: holding({ ...image, path_bytes: [255] }) },
		},
		{
			pane: "no-lines",
			when: "an image's name is given to a symbolic link",
			asks: { held: holding({ ...image, new_mode: "Link" }) },
		},
		{
			pane: "hunk",
			when: "a link takes the place of an image",
			asks: {
				held: holding({ ...image, new_mode: "Link", hunks: source.hunks }),
			},
		},
		{
			pane: "hunk",
			when: "an image takes the place of a link",
			asks: {
				held: holding({ ...image, old_mode: "Link", hunks: source.hunks }),
			},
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
			pane: "no-lines",
			when: "the file's diff is empty",
			asks: { held: holding(renamed) },
		},
		{
			pane: "no-lines",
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
		expect(paneOf(paneRequest(asks))).toBe(pane);
	});

	describe("while a diff loads", () => {
		it.each([
			{ pane: "hunk", held: holding(source), what: "the file's diff" },
			{ pane: "no-lines", held: holding(archive), what: "a binary file" },
			{ pane: "loading", held: named, what: "the file's name alone" },
			{ pane: "loading", held: holding(renamed), what: "no lines" },
			{ pane: "loading", held: unlisted, what: "a path without its file" },
			{ pane: "loading", held: nothing, what: "nothing" },
		])("is $pane when it holds $what", ({ pane, held }) => {
			expect(paneOf(paneRequest({ held, loading: true }))).toBe(pane);
		});
	});

	it("renders a Markdown file by its name before its diff arrives", () => {
		const held = holding(null, { named: makeFile("README.md") });

		expect(
			paneOf(paneRequest({ held, loading: true, renderMode: "rendered" })),
		).toBe("rendered");
	});

	it("is loading when what is held has the shape of another content mode", () => {
		const held = holding(source, { stale: true });

		expect(paneOf(paneRequest({ held }))).toBe("loading");
	});

	it("is loading in place of anything when the window is at another commit", () => {
		const asks = { superseded: true, emptyCommit: true, failed: true };

		expect(paneOf(paneRequest(asks))).toBe("loading");
	});
});

describe(holdsContent, () => {
	it("counts a binary file, which has no hunks", () => {
		expect(holdsContent(holding(image))).toBe(true);
	});
});
