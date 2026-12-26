import { describe, expect, it } from "vitest";
import {
	added,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { aPairedRow } from "../../__tests__/helpers/diff/a-paired-row.js";
import { makeLineRow } from "../../__tests__/helpers/factories.js";
import type { DiffLine } from "../command-replies.js";
import { inlineShownLines, splitShownLines } from "./shown-lines.js";

const UNCHANGED: DiffLine = unchanged("const attempts = 3;", 10);
const REMOVED: DiffLine = removed("retry(1000)", 11);
const ADDED: DiffLine = added("retry(2500)", 11);

describe(inlineShownLines, () => {
	it("reads a removed line before the change and an added one after it", () => {
		const rows = [makeLineRow(REMOVED), makeLineRow(ADDED)];

		const shown = inlineShownLines(rows);

		expect(shown).toEqual([
			{ line: REMOVED, side: "old" },
			{ line: ADDED, side: "new" },
		]);
	});

	it("reads an unchanged line after the change", () => {
		const shown = inlineShownLines([makeLineRow(UNCHANGED)]);

		expect(shown).toEqual([{ line: UNCHANGED, side: "new" }]);
	});

	it("holds no line for a row that shows no line", () => {
		const header = {
			kind: "hunk-header",
			hunkIndex: 0,
			header: "@@ -10,2 +10,2 @@",
		} as const;

		const shown = inlineShownLines([header]);

		expect(shown).toEqual([null]);
	});
});

describe(splitShownLines, () => {
	it("reads an unchanged line once, after the change", () => {
		const shown = splitShownLines([aPairedRow(UNCHANGED, UNCHANGED)]);

		expect(shown).toEqual({
			unchanged: [{ line: UNCHANGED, side: "new" }],
			old: [null],
			new: [null],
		});
	});

	it("reads each half of a changed line on its own side", () => {
		const shown = splitShownLines([aPairedRow(REMOVED, ADDED)]);

		expect(shown).toEqual({
			unchanged: [null],
			old: [{ line: REMOVED, side: "old" }],
			new: [{ line: ADDED, side: "new" }],
		});
	});

	it("reads only the half a line fills where the other holds none", () => {
		const shown = splitShownLines([aPairedRow(null, ADDED)]);

		expect(shown).toEqual({
			unchanged: [null],
			old: [null],
			new: [{ line: ADDED, side: "new" }],
		});
	});
});
