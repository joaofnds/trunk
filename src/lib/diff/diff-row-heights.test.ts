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
	pairable,
	rowOptions,
	threadOn,
	twoHunks,
} from "../../__tests__/helpers/diff-row-fixture.js";
import { buildInlineRows, buildSplitRows } from "./build-diff-rows.js";
import {
	type CodeSetting,
	FIXED_ROW_HEIGHTS,
	rowHeights,
} from "./diff-row-heights.js";

const LINE = 18;

function setting(overrides: Partial<CodeSetting> = {}): CodeSetting {
	return {
		metrics: { charWidthPx: 8, lineHeightPx: LINE, monospace: true },
		availableColumns: 10,
		wrap: true,
		...overrides,
	};
}

function oneLine(content: string) {
	return changedFile([hunkWith("@@ -1 +1 @@", [unchanged(content, 1)])]);
}

describe("rowHeights", () => {
	it("gives a line longer than the pane one line of height when wrap is off", () => {
		const model = buildInlineRows(oneLine("x".repeat(200)), rowOptions());

		expect(rowHeights(model, setting({ wrap: false }))).toEqual([LINE]);
	});

	it.each([
		{ name: "one that fits", content: "x".repeat(10), lines: 1 },
		{ name: "one that runs over", content: "x".repeat(25), lines: 3 },
		{ name: "an empty one", content: "", lines: 1 },
		{ name: "one whose tabs run over", content: "\t\t\t", lines: 2 },
	])("gives a wrapped line, $name, $lines of height", ({ content, lines }) => {
		const model = buildInlineRows(oneLine(content), rowOptions());

		expect(rowHeights(model, setting())).toEqual([lines * LINE]);
	});

	it("wraps the narrower tabs that shown invisibles draw", () => {
		const model = buildInlineRows(
			oneLine("\t\t\t"),
			rowOptions({ invisibles: true }),
		);

		expect(rowHeights(model, setting())).toEqual([LINE]);
	});

	it("gives a pair one line of height when wrap is off", () => {
		const model = buildSplitRows(pairable, rowOptions());

		expect(
			rowHeights(model, setting({ wrap: false, availableColumns: 3 })),
		).toEqual([LINE, LINE, LINE]);
	});

	it.each([
		{ taller: "left", left: 25, right: 5 },
		{ taller: "right", left: 5, right: 25 },
	])(
		"gives a wrapped pair the height of its $taller side when that is the taller",
		({ left, right }) => {
			const lopsided = changedFile([
				hunkWith("@@ -1 +1 @@", [
					removed("x".repeat(left), 1),
					added("y".repeat(right), 1),
				]),
			]);
			const model = buildSplitRows(lopsided, rowOptions());

			expect(rowHeights(model, setting())).toEqual([3 * LINE]);
		},
	);

	it("gives a group of comments one key for the list to measure it by", () => {
		const model = buildInlineRows(
			twoHunks,
			rowOptions({
				comments: [threadOn("t1", "New", 2), threadOn("t2", "New", 2)],
			}),
		);

		expect(rowHeights(model, setting())).toEqual([
			LINE,
			LINE,
			expect.stringMatching(/^comment:/),
			LINE,
		]);
	});

	it("gives comments in different places different keys", () => {
		const model = buildInlineRows(
			twoHunks,
			rowOptions({
				content: "hunk",
				comments: [
					{ ...threadOn("whole", "New", 1), whole_file: true },
					threadOn("first line", "New", 1),
					threadOn("first gap", "Old", 5),
					threadOn("after the last hunk", "Old", 20),
				],
			}),
		);

		const keys = rowHeights(model, setting()).filter(
			(height) => typeof height === "string",
		);

		expect(new Set(keys).size).toBe(4);
	});

	it("takes the height of every other row from what its style declares", () => {
		const model = buildInlineRows(
			oneLine("x"),
			rowOptions({
				content: "hunk",
				composer: {
					path: PATH,
					side: "New",
					startLine: 1,
					endLine: 1,
					wholeFile: false,
				},
			}),
		);

		expect(rowHeights(model, setting())).toEqual([
			FIXED_ROW_HEIGHTS.hunkHeader,
			LINE,
			FIXED_ROW_HEIGHTS.composer,
		]);
	});

	it("takes the height of a binary file's row from what its style declares", () => {
		const model = buildInlineRows(binaryFile(), rowOptions());

		expect(rowHeights(model, setting())).toEqual([FIXED_ROW_HEIGHTS.binary]);
	});
});
