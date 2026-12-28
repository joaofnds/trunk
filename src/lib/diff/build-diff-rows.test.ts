import { describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
	noNewlineMarker,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import {
	pairable,
	rowOptions,
	rowsOf,
	shapesOf,
	twoHunks,
} from "../../__tests__/helpers/diff-row-fixture.js";
import {
	buildInlineRows,
	buildSplitRows,
	countLines,
} from "./build-diff-rows.js";

const NEWLINE_ADDED = changedFile([
	hunkWith("@@ -1 +1 @@", [
		removed("last", 1),
		noNewlineMarker(),
		added("last\n", 1),
	]),
]);
const HUNKS = rowOptions({ content: "hunk" });
const FULL = rowOptions();

describe.each([
	{ name: "buildInlineRows", build: buildInlineRows, code: "line" },
	{ name: "buildSplitRows", build: buildSplitRows, code: "pair" },
])("$name", ({ build, code }) => {
	it("draws every hunk's lines without headers when the file is shown whole", () => {
		expect(shapesOf(build(twoHunks, FULL))).toEqual([code, code, code]);
	});

	it("precedes each hunk's lines with its header when the hunks are shown", () => {
		const model = build(twoHunks, HUNKS);

		expect(shapesOf(model)).toEqual([
			"hunk-header",
			code,
			code,
			"hunk-header",
			code,
		]);
		expect(rowsOf(model, "hunk-header").map(({ header }) => header)).toEqual([
			"@@ -1 +1,2 @@",
			"@@ -9 +9 @@",
		]);
	});

	it("points each hunk at its header", () => {
		const { hunkStarts } = build(twoHunks, HUNKS);

		expect(hunkStarts).toEqual([0, 3]);
	});

	it("points each hunk at its first line when the file is shown whole", () => {
		const { hunkStarts } = build(twoHunks, FULL);

		expect(hunkStarts).toEqual([0, 2]);
	});

	it("sizes the gutter to the largest line number's digits plus one", () => {
		const deep = changedFile([
			hunkWith("@@ -998 +1000 @@", [unchanged("x", 998, 1000)]),
		]);

		expect(build(deep, FULL).gutterChars).toBe(5);
	});

	it("sizes the gutter for a file with no lines at all", () => {
		expect(build(changedFile([]), FULL).gutterChars).toBe(2);
	});

	it("reserves the marker column with no thread in view, so the add control has room", () => {
		expect(build(twoHunks, FULL).markerChars).toBe(3);
	});
});

describe(buildInlineRows, () => {
	it("numbers a line by its hunk, its place in it and its place in the file", () => {
		const model = buildInlineRows(twoHunks, HUNKS);

		expect(
			rowsOf(model, "line").map((row) => [
				row.hunkIndex,
				row.lineIndex,
				row.flatIndex,
			]),
		).toEqual([
			[0, 0, 0],
			[0, 1, 1],
			[1, 0, 2],
		]);
	});

	it("reports the widest line's display columns", () => {
		const wide = changedFile([
			hunkWith("@@ -1,2 +1,2 @@", [
				unchanged("short", 1),
				unchanged("a much longer line", 2),
			]),
		]);

		expect(buildInlineRows(wide, FULL).columns).toEqual([18]);
	});

	it.each([
		{ invisibles: false, counted: "to its stop", expected: [5] },
		{ invisibles: true, counted: "as one cell", expected: [2] },
	])(
		"counts a tab $counted when invisibles is $invisibles",
		({ invisibles, expected }) => {
			const tabbed = changedFile([
				hunkWith("@@ -1 +1 @@", [unchanged("\tx", 1)]),
			]);

			const { columns } = buildInlineRows(tabbed, rowOptions({ invisibles }));

			expect(columns).toEqual(expected);
		},
	);

	it("notes a missing final newline on its line, which leaves git's marker no row", () => {
		const model = buildInlineRows(NEWLINE_ADDED, FULL);

		expect(
			rowsOf(model, "line").map(({ lineIndex, endingNote }) => [
				lineIndex,
				endingNote,
			]),
		).toEqual([
			[0, "No newline at end of file"],
			[2, null],
		]);
	});

	it("counts a line's ending note and the room around it among its columns", () => {
		const { columns } = buildInlineRows(NEWLINE_ADDED, FULL);

		expect(columns).toEqual(["last No newline at end of file ".length]);
	});
});

describe(buildSplitRows, () => {
	it("draws one row per pair of lines, a line facing nothing included", () => {
		const model = buildSplitRows(pairable, FULL);

		expect(
			rowsOf(model, "pair").map(({ row: { left, right } }) => [
				left?.lineIndex,
				right?.lineIndex,
			]),
		).toEqual([
			[0, 0],
			[1, 3],
			[2, undefined],
		]);
	});

	it("names the hunk each pair belongs to", () => {
		const model = buildSplitRows(twoHunks, FULL);

		expect(rowsOf(model, "pair").map(({ hunkIndex }) => hunkIndex)).toEqual([
			0, 0, 1,
		]);
	});

	it("reports the widest content on each side", () => {
		const lopsided = changedFile([
			hunkWith("@@ -1 +1 @@", [
				removed("an old line that runs long", 1),
				added("new", 1),
			]),
		]);

		expect(buildSplitRows(lopsided, FULL).columns).toEqual([26, 3]);
	});

	it("measures each pair's two sides, none for a side facing nothing", () => {
		const model = buildSplitRows(pairable, FULL);

		expect(
			rowsOf(model, "pair").map((row) => [row.leftColumns, row.rightColumns]),
		).toEqual([
			[5, 5],
			[5, 5],
			[5, 0],
		]);
	});

	it("notes a missing final newline on the side that lacks it", () => {
		const model = buildSplitRows(NEWLINE_ADDED, FULL);

		expect(
			rowsOf(model, "pair").map((row) => [
				row.leftEndingNote,
				row.rightEndingNote,
			]),
		).toEqual([["No newline at end of file", null]]);
	});
});

describe(countLines, () => {
	it("counts the lines of every hunk", () => {
		expect(countLines(twoHunks)).toBe(3);
	});
});
