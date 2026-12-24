import { describe, expect, it } from "vitest";
import {
	added,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { makeLineRow } from "../../__tests__/helpers/factories.js";
import type { DiffLine } from "../command-replies.js";
import type { DiffRow } from "./diff-rows.js";
import { inlineShownLines, splitShownLines } from "./shown-lines.js";

const FILE = "src/backoff.ts";
const UNCHANGED: DiffLine = unchanged("const attempts = 3;", 10);
const REMOVED: DiffLine = removed("retry(1000)", 11);
const ADDED: DiffLine = added("retry(2500)", 11);

describe("inlineShownLines", () => {
	it("reads a removed line before the change and an added one after it", () => {
		const rows = [makeLineRow(FILE, REMOVED), makeLineRow(FILE, ADDED)];

		const shown = inlineShownLines(rows, FILE);

		expect(shown).toEqual([
			{ line: REMOVED, side: "old" },
			{ line: ADDED, side: "new" },
		]);
	});

	it("reads an unchanged line after the change", () => {
		const shown = inlineShownLines([makeLineRow(FILE, UNCHANGED)], FILE);

		expect(shown).toEqual([{ line: UNCHANGED, side: "new" }]);
	});

	it("holds no line for a row of another file", () => {
		const shown = inlineShownLines([makeLineRow("src/other.ts", ADDED)], FILE);

		expect(shown).toEqual([null]);
	});

	it("holds no line for a row that shows no line", () => {
		const header = {
			kind: "hunk-header",
			path: FILE,
			hunkIndex: 0,
			header: "@@ -10,2 +10,2 @@",
		} as const;

		const shown = inlineShownLines([header], FILE);

		expect(shown).toEqual([null]);
	});
});

describe("splitShownLines", () => {
	const pair = (left: DiffLine | null, right: DiffLine | null): DiffRow => ({
		kind: "pair",
		path: FILE,
		hunkIndex: 0,
		row: {
			left: left && { line: left, lineIndex: 0 },
			right: right && { line: right, lineIndex: 0 },
		},
		leftColumns: 0,
		rightColumns: 0,
		markerLeft: null,
		markerRight: null,
	});

	it("reads an unchanged line once, after the change", () => {
		const shown = splitShownLines([pair(UNCHANGED, UNCHANGED)], FILE);

		expect(shown).toEqual({
			unchanged: [{ line: UNCHANGED, side: "new" }],
			old: [null],
			new: [null],
		});
	});

	it("reads each half of a changed line on its own side", () => {
		const shown = splitShownLines([pair(REMOVED, ADDED)], FILE);

		expect(shown).toEqual({
			unchanged: [null],
			old: [{ line: REMOVED, side: "old" }],
			new: [{ line: ADDED, side: "new" }],
		});
	});

	it("reads only the half a line fills where the other holds none", () => {
		const shown = splitShownLines([pair(null, ADDED)], FILE);

		expect(shown).toEqual({
			unchanged: [null],
			old: [null],
			new: [{ line: ADDED, side: "new" }],
		});
	});

	it("holds no line for a row of another file", () => {
		const shown = splitShownLines([pair(REMOVED, ADDED)], "src/other.ts");

		expect(shown).toEqual({ unchanged: [null], old: [null], new: [null] });
	});
});
