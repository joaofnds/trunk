import { describe, expect, it } from "vitest";
import {
	conflictRegion as conflict,
	gitMergedRegion,
	mergedRegion as merged,
} from "../__tests__/helpers/factories.js";
import {
	computeOutput,
	createMergeEditHistory,
	editedOutput,
	getConflictIndices,
	lineEndingOf,
	outputLayout,
	outputLineStarts,
	outputRegions,
	sideProgress,
	takeAll,
	takeBoth,
	toggleHunk,
	toggleLine,
} from "./merge-parser.js";

describe("computeOutput", () => {
	const oneConflict = [merged("A"), conflict(["X"], ["Y"]), merged("C")];

	it("outputs only the merged lines when no conflict lines are taken", () => {
		expect(computeOutput(oneConflict, new Set())).toBe("A\nC");
	});

	it("includes ours lines when they are taken", () => {
		expect(computeOutput(oneConflict, new Set(["ours-1-0"]))).toBe("A\nX\nC");
	});

	it("includes both ours and theirs lines with ours first", () => {
		const taken = new Set(["ours-1-0", "theirs-1-0"]);

		expect(computeOutput(oneConflict, taken)).toBe("A\nX\nY\nC");
	});

	it("writes the text git merged where only the incoming side changed it", () => {
		const regions = [
			gitMergedRegion({
				ours: ["a", "b"],
				theirs: ["a", "B-theirs"],
				merged: ["a", "B-theirs"],
			}),
			conflict(["E-ours"], ["E-theirs"]),
		];

		const output = computeOutput(regions, takeAll("ours", regions));

		expect(output).toBe("a\nB-theirs\nE-ours");
	});

	it("writes nothing where git merged a deletion only one side made", () => {
		const regions = [
			merged("a"),
			gitMergedRegion({ ours: ["b"], theirs: [], merged: [] }),
			merged("c"),
		];

		expect(computeOutput(regions, new Set())).toBe("a\nc");
	});
});

describe("outputRegions", () => {
	it("keeps each region's output lines apart, with none for a conflict nothing was taken from", () => {
		const regions = [merged("A"), conflict(["X"], ["Y"]), merged("C")];

		expect(outputRegions(regions, new Set())).toEqual([["A"], [], ["C"]]);
	});
});

describe("takeAll", () => {
	it("holds every current line of every conflict", () => {
		const regions = [
			merged("A"),
			conflict(["X1", "X2"], ["Y1"]),
			merged("C"),
			conflict(["Z1"], ["W1"]),
		];

		const result = takeAll("ours", regions);

		expect(result).toEqual(new Set(["ours-1-0", "ours-1-1", "ours-3-0"]));
	});

	it("holds every incoming line of every conflict", () => {
		const regions = [
			merged("A"),
			conflict(["X1"], ["Y1", "Y2"]),
			merged("C"),
			conflict(["Z1"], ["W1"]),
		];

		const result = takeAll("theirs", regions);

		expect(result).toEqual(new Set(["theirs-1-0", "theirs-1-1", "theirs-3-0"]));
	});
});

describe("toggleHunk", () => {
	it("adds all ours lines from region 0 when starting from empty, and removes them on second call", () => {
		const regions = [conflict(["X1", "X2"], ["Y1"]), merged("C")];

		const afterAdd = toggleHunk("ours", 0, regions, new Set());
		const afterRemove = toggleHunk("ours", 0, regions, afterAdd);

		expect(afterAdd).toEqual(new Set(["ours-0-0", "ours-0-1"]));
		expect(afterRemove).toEqual(new Set());
	});
});

describe("takeBoth", () => {
	it("takes every line of both sides, the current side's first in the output", () => {
		const regions = [merged("A"), conflict(["X1", "X2"], ["Y1"]), merged("C")];

		const taken = takeBoth(1, regions, new Set(["theirs-1-0"]));

		expect(computeOutput(regions, taken)).toBe("A\nX1\nX2\nY1\nC");
	});

	it("keeps what is taken from the other conflicts", () => {
		const regions = [
			conflict(["X"], ["Y"]),
			merged("A"),
			conflict(["Z"], ["W"]),
		];

		const taken = takeBoth(2, regions, new Set(["theirs-0-0"]));

		expect(computeOutput(regions, taken)).toBe("Y\nA\nZ\nW");
	});
});

describe("sideProgress", () => {
	it("counts the lines of one side that are taken", () => {
		const regions = [conflict(["X1", "X2", "X3"], ["Y1"])];

		const progress = sideProgress("ours", 0, regions, new Set(["ours-0-1"]));

		expect(progress).toEqual({ taken: 1, total: 3 });
	});

	it("counts a side that deleted the lines as one choice", () => {
		const regions = [conflict([], ["Y1"])];

		const progress = sideProgress("ours", 0, regions, new Set(["ours-0-none"]));

		expect(progress).toEqual({ taken: 1, total: 1 });
	});
});

describe("outputLayout", () => {
	it("names the side each output line was taken from, and none for text git merged", () => {
		const regions = [merged("A"), conflict(["X"], ["Y1", "Y2"]), merged("C")];

		const layout = outputLayout(regions, new Set(["ours-1-0", "theirs-1-1"]));

		expect(layout.sources).toEqual([null, "ours", "theirs", null]);
		expect(layout.seams).toEqual([]);
	});

	it("marks where a conflict with nothing taken sits, before the next output line", () => {
		const regions = [
			merged("A"),
			conflict(["X"], ["Y"]),
			merged("C"),
			conflict(["Z"], ["W"]),
		];

		const layout = outputLayout(regions, new Set(["ours-1-0"]));

		expect(layout.seams).toEqual([{ region: 3, line: 3 }]);
	});

	it("marks no seam for a conflict resolved to a deletion", () => {
		const regions = [merged("A"), conflict([], ["Y"]), merged("C")];

		const layout = outputLayout(regions, new Set(["ours-1-none"]));

		expect(layout).toEqual({ sources: [null, null], seams: [] });
	});
});

describe("outputLineStarts", () => {
	it("is absent while every line break is a newline", () => {
		expect(outputLineStarts("a\r\nb\nc\r")).toBeNull();
	});

	it("counts the lines a lone carriage return breaks off as the text shows them", () => {
		expect(outputLineStarts("a\rb\r\nc\nd\r")).toEqual([0, 2, 3, 5]);
	});
});

describe("toggleLine", () => {
	it("adds a key when absent and removes it when present", () => {
		const afterAdd = toggleLine("ours-1-2", new Set());
		const afterRemove = toggleLine("ours-1-2", afterAdd);

		expect(afterAdd.has("ours-1-2")).toBe(true);
		expect(afterRemove.has("ours-1-2")).toBe(false);
	});

	it("takes the lines between it and the one it runs from", () => {
		const taken = toggleLine("ours-1-1", new Set(["ours-1-3"]), "ours-1-3");

		expect(taken).toEqual(new Set(["ours-1-1", "ours-1-2", "ours-1-3"]));
	});

	it("puts the run back when it was taken", () => {
		const all = new Set(["ours-1-1", "ours-1-2", "ours-1-3"]);

		expect(toggleLine("ours-1-3", all, "ours-1-2")).toEqual(
			new Set(["ours-1-1"]),
		);
	});

	it.each([
		{ place: "the other side", from: "theirs-1-3" },
		{ place: "another conflict", from: "ours-3-3" },
	])("takes one line when the run would start on $place", ({ from }) => {
		expect(toggleLine("ours-1-1", new Set(), from)).toEqual(
			new Set(["ours-1-1"]),
		);
	});
});

describe("getConflictIndices", () => {
	it("returns indices of conflict regions only", () => {
		const regions = [
			merged("A"),
			conflict(["X"], ["Y"]),
			merged("C"),
			conflict(["Z"], ["W"]),
			merged("E"),
		];

		expect(getConflictIndices(regions)).toEqual([1, 3]);
	});
});

describe("lineEndingOf", () => {
	it("types a CRLF when Git normalized the indexed context but the working file uses CRLF", () => {
		const regions = [
			gitMergedRegion({
				ours: ["a", "b", ""],
				theirs: ["a", "b", ""],
				merged: ["a\r", "b\r", ""],
			}),
		];
		const raw = computeOutput(regions, new Set());
		expect(editedOutput(raw, "a\nb\nnext\n", lineEndingOf(regions))).toBe(
			"a\r\nb\r\nnext\r\n",
		);
	});

	it.each([
		["\r\n", [conflict(["a\r"], ["b\r"]), merged("")]],
		["\r\n", [merged("a\r", "b\r"), conflict(["c\r"], ["d\r"])]],
		["\n", [merged("a", "b"), conflict(["c"], ["d"])]],
		["\n", [merged("a\r", "b", "c"), conflict(["d"], ["e\r"])]],
	])(
		"reads %j as the ending most of the file's lines carry",
		(ending, regions) => {
			expect(lineEndingOf(regions)).toBe(ending);
		},
	);
});

describe("editedOutput", () => {
	it("restores the exact mixed separators when native undo groups edits and redo repeats them", () => {
		const apply = createMergeEditHistory();
		const original = "a\r\nb\nc\r\nd";
		const joined = apply(
			original,
			"a\nbc\nd",
			"\r\n",
			{ start: 3, end: 3 },
			"deleteContentForward",
		);
		const edited = apply(
			joined,
			"a\nb!c\nd",
			"\r\n",
			{ start: 3, end: 4 },
			"insertText",
		);
		const undone = apply(
			edited,
			"a\nb\nc\nd",
			"\r\n",
			{ start: 3, end: 4 },
			"historyUndo",
		);
		expect(undone).toBe(original);
		expect(apply(undone, "a\nb!c\nd", "\r\n", undefined, "historyRedo")).toBe(
			edited,
		);
	});
	it("deletes the chosen separator between visually identical blank lines", () => {
		expect(editedOutput("a\r\n\nb", "a\nb", "\r\n", { start: 1, end: 1 })).toBe(
			"a\nb",
		);
	});
	it("preserves mixed endings on both sides of an edit", () => {
		expect(editedOutput("a\r\nb\nc\r\n", "a\nnew\nb\nc\n", "\r\n")).toBe(
			"a\r\nnew\r\nb\nc\r\n",
		);
	});
	it("keeps an unchanged terminating newline when replacing the last line", () => {
		expect(editedOutput("a\nb\r\n", "a\nc\n", "\n")).toBe("a\nc\r\n");
	});
});
