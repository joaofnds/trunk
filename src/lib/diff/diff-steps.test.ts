import { describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import {
	rowOptions,
	threadOn,
	twoHunks,
} from "../../__tests__/helpers/diff-row-fixture.js";
import { buildInlineRows, buildSplitRows } from "./build-diff-rows.js";
import { changeRunEnd, stepRows } from "./diff-steps.js";

/** A whole file with two runs of changes: line 2, and its last line. */
const twoRuns = changedFile([
	hunkWith("@@ -1,4 +1,5 @@", [
		unchanged("one", 1),
		removed("two", 2),
		added("two!", 2),
		unchanged("three", 3),
		unchanged("four", 4),
		added("five", 5),
	]),
]);

describe("stepRows", () => {
	it("steps between hunks when the rows show hunks", () => {
		const model = buildInlineRows([twoHunks], rowOptions({ content: "hunk" }));

		expect(stepRows(model, "hunk")).toEqual([0, 3]);
	});

	it("steps between runs of changed lines when the rows show the file whole", () => {
		const model = buildInlineRows([twoRuns], rowOptions());

		expect(stepRows(model, "full")).toEqual([1, 5]);
	});

	it("counts a pair with a change on either side as changed", () => {
		const model = buildSplitRows([twoRuns], rowOptions());

		expect(stepRows(model, "full")).toEqual([1, 4]);
	});

	it("keeps a run whole across a comment inside it", () => {
		const model = buildInlineRows(
			[twoRuns],
			rowOptions({ comments: [threadOn("t1", "Old", 2)] }),
		);

		expect(stepRows(model, "full")).toEqual([1, 6]);
	});
});

describe("changeRunEnd", () => {
	it.each([
		{ where: "at the first unchanged row", start: 1, expected: 3 },
		{ where: "with the rows", start: 5, expected: 6 },
	])("ends the run $where", ({ start, expected }) => {
		const model = buildInlineRows([twoRuns], rowOptions());

		expect(changeRunEnd(model, start)).toBe(expected);
	});

	it("takes in a comment inside the run", () => {
		const model = buildInlineRows(
			[twoRuns],
			rowOptions({ comments: [threadOn("t1", "Old", 2)] }),
		);

		expect(changeRunEnd(model, 1)).toBe(4);
	});
});
