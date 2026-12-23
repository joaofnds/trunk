import { describe, expect, it } from "vitest";
import { PATH } from "../../__tests__/helpers/changed-file.js";
import {
	otherFile,
	pairable,
	rowOptions,
	threadOn,
	twoHunks,
} from "../../__tests__/helpers/diff-row-fixture.js";
import { buildInlineRows, buildSplitRows } from "./build-diff-rows.js";
import {
	readingLineAt,
	rowIndexForLine,
	rowIndexForReadingLine,
	rowIndexForThread,
} from "./diff-row-lookup.js";

const HUNKS = rowOptions({ content: "hunk" });

describe("rowIndexForLine", () => {
	it("counts the comments its hunk carries before the line", () => {
		const model = buildInlineRows(
			[twoHunks],
			rowOptions({ content: "hunk", comments: [threadOn("t1", "New", 1)] }),
		);

		const index = rowIndexForLine(model, {
			path: PATH,
			hunkIndex: 0,
			lineIndex: 1,
		});

		expect(model.rows[index]).toMatchObject({ line: { content: "second" } });
	});

	it("finds a line in the file named rather than in the same hunk of an earlier one", () => {
		const model = buildInlineRows([twoHunks, otherFile], HUNKS);

		const index = rowIndexForLine(model, {
			path: otherFile.path,
			hunkIndex: 0,
			lineIndex: 0,
		});

		expect(model.rows[index]).toMatchObject({ line: { content: "only" } });
	});

	it.each([
		{ side: "left", lineIndex: 2, content: "old b" },
		{ side: "right", lineIndex: 3, content: "new a" },
	])(
		"finds the pair holding the line on its $side side",
		({ side, lineIndex, content }) => {
			const model = buildSplitRows([pairable], HUNKS);

			const index = rowIndexForLine(model, {
				path: PATH,
				hunkIndex: 0,
				lineIndex,
			});

			expect(model.rows[index]).toMatchObject({
				row: { [side]: { line: { content } } },
			});
		},
	);

	it("finds no row for a line of a collapsed file", () => {
		const model = buildInlineRows(
			[twoHunks],
			rowOptions({ collapsed: new Set([PATH]) }),
		);

		expect(
			rowIndexForLine(model, { path: PATH, hunkIndex: 0, lineIndex: 0 }),
		).toBe(-1);
	});

	it("finds no row for a line its hunk does not have", () => {
		const model = buildInlineRows([twoHunks], HUNKS);

		expect(
			rowIndexForLine(model, { path: PATH, hunkIndex: 0, lineIndex: 2 }),
		).toBe(-1);
	});
});

describe("readingLineAt", () => {
	it("names the first line at or after a row by its file and numbers", () => {
		const model = buildInlineRows([twoHunks], HUNKS);

		expect(readingLineAt(model, 0)).toEqual({
			path: PATH,
			oldLine: 1,
			newLine: 1,
		});
	});

	it("reads a pair's old number from its left side and its new one from its right", () => {
		const model = buildSplitRows([pairable], HUNKS);

		expect(readingLineAt(model, 2)).toEqual({
			path: PATH,
			oldLine: 2,
			newLine: 2,
		});
	});

	it("names no line past the last one", () => {
		const model = buildInlineRows([twoHunks], HUNKS);

		expect(readingLineAt(model, model.rows.length)).toBeNull();
	});
});

describe("rowIndexForReadingLine", () => {
	it("finds the line in another layout's rows", () => {
		const added = { path: PATH, oldLine: null, newLine: 2 };
		const model = buildSplitRows([pairable], HUNKS);

		const index = rowIndexForReadingLine(model, added);

		expect(model.rows[index]).toMatchObject({
			row: { right: { line: { content: "new a" } } },
		});
	});

	it("falls forward to the next line the rows show", () => {
		const model = buildInlineRows([twoHunks], HUNKS);

		const index = rowIndexForReadingLine(model, {
			path: PATH,
			oldLine: 5,
			newLine: 5,
		});

		expect(model.rows[index]).toMatchObject({ line: { content: "third" } });
	});

	it("finds a removed line by its old number", () => {
		const model = buildInlineRows([pairable], HUNKS);

		const index = rowIndexForReadingLine(model, {
			path: PATH,
			oldLine: 3,
			newLine: null,
		});

		expect(model.rows[index]).toMatchObject({ line: { content: "old b" } });
	});

	it.each([
		{ side: "new", newLine: 6, expected: 2 },
		{ side: "old", newLine: null, expected: 3 },
	])(
		"uses the last line on the $side side of the reading file",
		({ newLine, expected }) => {
			const twin = { ...pairable, path: "src/other.ts" };
			const model = buildSplitRows([pairable, twin], HUNKS);

			const index = rowIndexForReadingLine(model, {
				path: PATH,
				oldLine: 7,
				newLine,
			});

			expect(index).toBe(expected);
		},
	);

	it("finds no row for a file the rows do not hold", () => {
		const model = buildInlineRows([twoHunks], HUNKS);

		expect(
			rowIndexForReadingLine(model, {
				path: "src/other.ts",
				oldLine: 1,
				newLine: 1,
			}),
		).toBe(-1);
	});
});

describe("rowIndexForThread", () => {
	const inTheGap = buildInlineRows(
		[twoHunks],
		rowOptions({ content: "hunk", comments: [threadOn("t1", "New", 5, 6)] }),
	);

	it("finds the comment of a thread that starts there, on a line no hunk shows", () => {
		const start = { path: PATH, side: "New" as const, startLine: 5 };

		expect(rowIndexForThread(inTheGap, start)).toBe(3);
	});

	it.each([
		{
			differs: "file",
			start: { path: "src/other.ts", side: "New", startLine: 5 },
		},
		{ differs: "side", start: { path: PATH, side: "Old", startLine: 5 } },
		{ differs: "line", start: { path: PATH, side: "New", startLine: 6 } },
	] as const)(
		"finds no row when the thread starts on another $differs",
		({ start }) => {
			expect(rowIndexForThread(inTheGap, start)).toBe(-1);
		},
	);
});
