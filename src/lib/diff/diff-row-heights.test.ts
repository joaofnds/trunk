import { describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
	PATH,
	removed,
} from "../../__tests__/helpers/changed-file.js";
import {
	codeSetting,
	LINE_PX,
	oneLineDiff,
} from "../../__tests__/helpers/diff/code-setting.js";
import {
	binaryFile,
	pairable,
	rowOptions,
	threadOn,
	twoHunks,
} from "../../__tests__/helpers/diff-row-fixture.js";
import { buildInlineRows, buildSplitRows } from "./build-diff-rows.js";
import { FIXED_ROW_HEIGHTS, rowHeights } from "./diff-row-heights.js";

describe(rowHeights, () => {
	it("gives a line longer than the pane one line of height when wrap is off", () => {
		const model = buildInlineRows(oneLineDiff("x".repeat(200)), rowOptions());

		expect(rowHeights(model, codeSetting({ wrap: false }))).toEqual([LINE_PX]);
	});

	it.each([
		{ name: "one that fits", content: "x".repeat(10), lines: 1 },
		{ name: "one that runs over", content: "x".repeat(25), lines: 3 },
		{ name: "an empty one", content: "", lines: 1 },
		{ name: "one whose tabs run over", content: "\t\t\t", lines: 2 },
	])("gives a wrapped line, $name, $lines of height", ({ content, lines }) => {
		const model = buildInlineRows(oneLineDiff(content), rowOptions());

		expect(rowHeights(model, codeSetting())).toEqual([lines * LINE_PX]);
	});

	it("wraps the narrower tabs that shown invisibles draw", () => {
		const model = buildInlineRows(
			oneLineDiff("\t\t\t"),
			rowOptions({ invisibles: true }),
		);

		expect(rowHeights(model, codeSetting())).toEqual([LINE_PX]);
	});

	it("gives a pair one line of height when wrap is off", () => {
		const model = buildSplitRows(pairable, rowOptions());

		expect(
			rowHeights(model, codeSetting({ wrap: false, availableColumns: 3 })),
		).toEqual([LINE_PX, LINE_PX, LINE_PX]);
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

			expect(rowHeights(model, codeSetting())).toEqual([3 * LINE_PX]);
		},
	);

	it("gives a group of comments one key for the list to measure it by", () => {
		const model = buildInlineRows(
			twoHunks,
			rowOptions({
				comments: [threadOn("t1", "New", 2), threadOn("t2", "New", 2)],
			}),
		);

		expect(rowHeights(model, codeSetting())).toEqual([
			LINE_PX,
			LINE_PX,
			expect.stringMatching(/^comment:/),
			LINE_PX,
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

		const keys = rowHeights(model, codeSetting()).filter(
			(height) => typeof height === "string",
		);

		expect(new Set(keys).size).toBe(4);
	});

	it("takes the height of every other row from what its style declares", () => {
		const model = buildInlineRows(
			oneLineDiff("x"),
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

		expect(rowHeights(model, codeSetting())).toEqual([
			FIXED_ROW_HEIGHTS.hunkHeader,
			LINE_PX,
			FIXED_ROW_HEIGHTS.composer,
		]);
	});

	it("takes the height of a binary file's row from what its style declares", () => {
		const model = buildInlineRows(binaryFile(), rowOptions());

		expect(rowHeights(model, codeSetting())).toEqual([
			FIXED_ROW_HEIGHTS.binary,
		]);
	});
});
