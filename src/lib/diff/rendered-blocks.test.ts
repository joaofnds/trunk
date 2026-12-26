import { describe, expect, it } from "vitest";
import {
	aChange,
	anAddition,
	aParagraph,
	aRemoval,
} from "../../__tests__/helpers/diff/markdown-rows.js";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import type { MarkdownRow } from "../command-replies.js";
import type { ContentMode } from "../files/diff-modes.js";
import { inlineRow, splitSegments } from "./rendered-blocks.js";

const list = {
	...aChange("whole after", 1, 3),
	beforeHtml: aMarkup("whole before"),
	mergedHtml: aMarkup("whole merged"),
	hunkMergedHtml: aMarkup("folded merged"),
	hunkBeforeHtml: aMarkup("folded before"),
	hunkAfterHtml: aMarkup("folded after"),
};

describe(inlineRow, () => {
	function copies(row: MarkdownRow, contentMode: ContentMode) {
		return inlineRow(row, contentMode).blocks.map(({ html }) => html.markup);
	}

	it("draws the merged copy of a changed block", () => {
		expect(copies(list, "full")).toEqual(["whole merged"]);
	});

	it("draws the folded merged copy among hunks", () => {
		expect(copies(list, "hunk")).toEqual(["folded merged"]);
	});

	it("draws the whole merged copy when the folded one is empty", () => {
		const row = { ...list, hunkMergedHtml: aMarkup("") };

		expect(copies(row, "hunk")).toEqual(["whole merged"]);
	});

	it("draws the block as it was over the block as it is when nothing merged", () => {
		const row = { ...list, mergedHtml: aMarkup("") };

		expect(copies(row, "full")).toEqual(["whole before", "whole after"]);
	});

	it("notes under a block that only its lines moved", () => {
		const row = { ...list, rendersIdentically: true };

		expect(inlineRow(row, "full").note).toBe(
			"Reflowed but renders identically",
		);
	});
});

describe(splitSegments, () => {
	function columns(row: MarkdownRow, contentMode: ContentMode) {
		const segments = splitSegments(
			[{ kind: "row", row, change: 0 }],
			contentMode,
			undefined,
		);

		return segments.flatMap((segment) =>
			segment.kind === "rows"
				? segment.rows.map(({ before, after }) => [
						before?.html.markup,
						after?.html.markup,
					])
				: [],
		);
	}

	it("draws both copies of a changed block", () => {
		expect(columns(list, "full")).toEqual([["whole before", "whole after"]]);
	});

	it("draws both folded copies among hunks", () => {
		expect(columns(list, "hunk")).toEqual([["folded before", "folded after"]]);
	});

	it.each(["hunkBeforeHtml", "hunkAfterHtml"])(
		"draws both whole copies when %s is empty",
		(copy) => {
			const row = { ...list, [copy]: aMarkup("") };

			expect(columns(row, "hunk")).toEqual([["whole before", "whole after"]]);
		},
	);

	it("leaves the side an added block is missing from empty", () => {
		expect(columns(anAddition("new", 1), "full")).toEqual([[undefined, "new"]]);
	});

	it("leaves the side a removed block is missing from empty", () => {
		const row = aRemoval("old", { first: 1, anchor: 0 });

		expect(columns(row, "full")).toEqual([["old", undefined]]);
	});

	it("cuts the columns at hidden lines and under the commented row", () => {
		const commented = aParagraph("commented", 1);
		const next = aParagraph("next", 2);
		const last = aParagraph("last", 9);

		const segments = splitSegments(
			[
				{ kind: "row", row: commented, change: null },
				{ kind: "row", row: next, change: null },
				{ kind: "hidden", lines: 6 },
				{ kind: "row", row: last, change: null },
			],
			"hunk",
			commented,
		);

		expect(segments).toMatchObject([
			{ kind: "rows", rows: [{ after: { html: commented.html } }] },
			{ kind: "comment" },
			{ kind: "rows", rows: [{ after: { html: next.html } }] },
			{ kind: "hidden", lines: 6 },
			{ kind: "rows", rows: [{ after: { html: last.html } }] },
		]);
	});
});
