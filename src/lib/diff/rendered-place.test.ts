import { describe, expect, it } from "vitest";
import {
	aChange,
	anAddition,
	aParagraph,
	aRemoval,
	rowText,
} from "../../__tests__/helpers/diff/markdown-rows.js";
import type { MarkdownDiff } from "../command-replies.js";
import type { ComposerPlace } from "../review/composer-place.js";
import { rowUnderComment } from "./rendered-place.js";

type Place = Pick<ComposerPlace, "side" | "startLine" | "endLine"> &
	Partial<ComposerPlace>;

function rowUnder(place: Place, rewrites: Partial<MarkdownDiff> = {}) {
	const row = rowUnderComment(
		{
			rows: [
				aRemoval("removed", { first: 2, last: 3, anchor: 1 }),
				aChange("changed", 5, 8),
				aParagraph("kept", 10),
				anAddition("added", 12),
				aParagraph("last", 14),
			],
			whitespaceOnly: false,
			changedLines: [6, 12],
			...rewrites,
		},
		{ path: "README.md", wholeFile: false, ...place },
	);

	return row && rowText(row);
}

describe(rowUnderComment, () => {
	it.each([
		["a removed block", { startLine: 3, endLine: 3 }, "removed"],
		["a changed block", { startLine: 8, endLine: 8 }, "changed"],
		["the last of several blocks", { startLine: 2, endLine: 6 }, "changed"],
	])("finds %s by its old lines", (_, lines, found) => {
		expect(rowUnder({ side: "Old", ...lines })).toBe(found);
	});

	it.each([
		["a changed block", { startLine: 5, endLine: 5 }, "changed"],
		["an added block", { startLine: 12, endLine: 12 }, "added"],
		["an unchanged block", { startLine: 14, endLine: 14 }, "last"],
		["the change before kept lines", { startLine: 8, endLine: 10 }, "changed"],
	])("finds %s by its new lines", (_, lines, found) => {
		expect(rowUnder({ side: "New", ...lines })).toBe(found);
	});

	it("finds no block for old lines nothing removed", () => {
		expect(
			rowUnder({ side: "Old", startLine: 10, endLine: 10 }),
		).toBeUndefined();
	});

	it("finds no block for a blank line between two", () => {
		expect(
			rowUnder({ side: "New", startLine: 11, endLine: 11 }),
		).toBeUndefined();
	});

	it("finds no block for a comment on the whole file", () => {
		expect(
			rowUnder({ side: "New", startLine: 12, endLine: 12, wholeFile: true }),
		).toBeUndefined();
	});

	describe("when the front matter was rewritten", () => {
		const afterLineRewrite = {
			kind: "frontMatter",
			sourceLines: 4,
			renderedLines: 7,
		} as const;

		it("moves a line under it by what the rewrite added", () => {
			const place = { side: "New", startLine: 9, endLine: 9 } as const;

			expect(rowUnder(place, { afterLineRewrite })).toBe("added");
		});

		it("takes a line inside it for the whole rewrite", () => {
			const place = { side: "New", startLine: 2, endLine: 2 } as const;

			expect(rowUnder(place, { afterLineRewrite })).toBe("changed");
		});

		it("finds no block when the lines cannot be matched", () => {
			const place = { side: "New", startLine: 12, endLine: 12 } as const;

			expect(
				rowUnder(place, { afterLineRewrite: { kind: "unsupported" } }),
			).toBeUndefined();
		});
	});
});
