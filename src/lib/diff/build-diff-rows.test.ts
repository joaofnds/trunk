import { describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
	PATH,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import {
	binaryFile,
	otherFile,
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

const HUNKS = rowOptions({ content: "hunk" });
const FULL = rowOptions();

describe.each([
	{ name: "buildInlineRows", build: buildInlineRows, code: "line" },
	{ name: "buildSplitRows", build: buildSplitRows, code: "pair" },
])("$name", ({ build, code }) => {
	it("draws every hunk's lines without headers when the file is shown whole", () => {
		expect(shapesOf(build([twoHunks], FULL))).toEqual([code, code, code]);
	});

	it("precedes each hunk's lines with its header when the hunks are shown", () => {
		const model = build([twoHunks], HUNKS);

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

	it("draws a file header where the view shows one", () => {
		const model = build([twoHunks], rowOptions({ fileHeaders: true }));

		expect(model.rows[0]).toEqual({
			kind: "file-header",
			path: PATH,
			oldPath: null,
			collapsed: false,
		});
	});

	it("draws only the header of a collapsed file", () => {
		const model = build(
			[twoHunks],
			rowOptions({ fileHeaders: true, collapsed: new Set([PATH]) }),
		);

		expect(model.rows).toEqual([
			{ kind: "file-header", path: PATH, oldPath: null, collapsed: true },
		]);
	});

	it("draws a binary file as its size on each side", () => {
		const model = build([binaryFile()], rowOptions({ fileHeaders: true }));

		expect(shapesOf(model)).toEqual(["file-header", "binary"]);
		expect(model.rows[1]).toEqual({
			kind: "binary",
			path: "assets/logo.png",
			text: "Binary file, 6 bytes → 8 bytes",
		});
	});

	it("lists every hunk once in document order with its file", () => {
		const { hunkNav } = build([twoHunks, otherFile], HUNKS);

		expect(hunkNav).toEqual([
			{ path: PATH, hunkIndex: 0, rowIndex: 0 },
			{ path: PATH, hunkIndex: 1, rowIndex: 3 },
			{ path: "src/other.ts", hunkIndex: 0, rowIndex: 5 },
		]);
	});

	it("points each hunk at its first line when the file is shown whole", () => {
		const { hunkNav } = build([twoHunks], FULL);

		expect(hunkNav.map(({ rowIndex }) => rowIndex)).toEqual([0, 2]);
	});

	it("sizes the gutter to the largest line number's digits plus one", () => {
		const deep = changedFile([
			hunkWith("@@ -998 +1000 @@", [unchanged("x", 998, 1000)]),
		]);

		expect(build([deep], FULL).gutterChars).toBe(5);
	});

	it("leaves a collapsed file's line numbers out of the gutter's size", () => {
		const deep = changedFile([
			hunkWith("@@ -1000 +1000 @@", [unchanged("x", 1000)]),
		]);

		const { gutterChars } = build(
			[deep, otherFile],
			rowOptions({ collapsed: new Set([PATH]) }),
		);

		expect(gutterChars).toBe(2);
	});

	it("sizes the gutter for a file with no lines at all", () => {
		expect(build([binaryFile()], FULL).gutterChars).toBe(2);
	});

	it("reserves the marker column with no thread in view, so the add control has room", () => {
		expect(build([twoHunks], FULL).markerChars).toBe(3);
	});
});

describe("buildInlineRows", () => {
	it("numbers a line by its hunk, its place in it and its place in the file", () => {
		const model = buildInlineRows([twoHunks, otherFile], HUNKS);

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
			[0, 0, 0],
		]);
	});

	it("reports the widest line's display columns", () => {
		const wide = changedFile([
			hunkWith("@@ -1,2 +1,2 @@", [
				unchanged("short", 1),
				unchanged("a much longer line", 2),
			]),
		]);

		expect(buildInlineRows([wide], FULL).columns).toEqual([18]);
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

			const { columns } = buildInlineRows([tabbed], rowOptions({ invisibles }));

			expect(columns).toEqual(expected);
		},
	);
});

describe("buildSplitRows", () => {
	it("draws one row per pair of lines, a line facing nothing included", () => {
		const model = buildSplitRows([pairable], FULL);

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
		const model = buildSplitRows([twoHunks], FULL);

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

		expect(buildSplitRows([lopsided], FULL).columns).toEqual([26, 3]);
	});

	it("measures each pair's two sides, none for a side facing nothing", () => {
		const model = buildSplitRows([pairable], FULL);

		expect(
			rowsOf(model, "pair").map((row) => [row.leftColumns, row.rightColumns]),
		).toEqual([
			[5, 5],
			[5, 5],
			[5, 0],
		]);
	});
});

describe("countLines", () => {
	it("counts the lines of every hunk of every file", () => {
		expect(countLines([twoHunks, otherFile, binaryFile()])).toBe(4);
	});
});
