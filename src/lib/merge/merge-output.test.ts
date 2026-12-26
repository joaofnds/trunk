import { describe, expect, it } from "vitest";
import {
	conflictRegion as conflict,
	gitMergedRegion,
	mergedRegion as merged,
} from "../../__tests__/helpers/factories.js";
import {
	oursLine as ours,
	theirsLine as theirs,
} from "../../__tests__/helpers/source-lines.js";
import {
	lineEndingOf,
	mergedOutput,
	outputLayout,
	outputLineStarts,
} from "./merge-output.js";
import { TakenLines } from "./taken-lines.js";

describe("mergedOutput", () => {
	const oneConflict = [merged("A"), conflict(["X"], ["Y"]), merged("C")];

	it("outputs only the merged lines when no conflict lines are taken", () => {
		expect(mergedOutput(oneConflict, TakenLines.NONE)).toBe("A\nC");
	});

	it("includes ours lines when they are taken", () => {
		expect(mergedOutput(oneConflict, TakenLines.of([ours(1, 0)]))).toBe(
			"A\nX\nC",
		);
	});

	it("includes both ours and theirs lines with ours first", () => {
		const taken = TakenLines.of([ours(1, 0), theirs(1, 0)]);

		expect(mergedOutput(oneConflict, taken)).toBe("A\nX\nY\nC");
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

		const output = mergedOutput(regions, TakenLines.allOf("ours", regions));

		expect(output).toBe("a\nB-theirs\nE-ours");
	});

	it("writes nothing where git merged a deletion only one side made", () => {
		const regions = [
			merged("a"),
			gitMergedRegion({ ours: ["b"], theirs: [], merged: [] }),
			merged("c"),
		];

		expect(mergedOutput(regions, TakenLines.NONE)).toBe("a\nc");
	});
});

describe("outputLayout", () => {
	it("names the side each output line was taken from, and none for text git merged", () => {
		const regions = [merged("A"), conflict(["X"], ["Y1", "Y2"]), merged("C")];

		const layout = outputLayout(
			regions,
			TakenLines.of([ours(1, 0), theirs(1, 1)]),
		);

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

		const layout = outputLayout(regions, TakenLines.of([ours(1, 0)]));

		expect(layout.seams).toEqual([{ region: 3, line: 3 }]);
	});

	it("marks no seam for a conflict resolved to a deletion", () => {
		const regions = [merged("A"), conflict([], ["Y"]), merged("C")];
		const deleted = TakenLines.NONE.toggleSide("ours", 1, regions);

		const layout = outputLayout(regions, deleted);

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

describe("lineEndingOf", () => {
	it("reads the endings of the merged text where Git normalized both sides", () => {
		const regions = [
			gitMergedRegion({
				ours: ["a", "b", ""],
				theirs: ["a", "b", ""],
				merged: ["a\r", "b\r", ""],
			}),
		];

		expect(lineEndingOf(regions)).toBe("\r\n");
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
