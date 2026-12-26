import { describe, expect, it } from "vitest";
import {
	conflictRegion,
	gitMergedRegion,
	mergedRegion,
} from "../../__tests__/helpers/factories.js";
import { sideRowsOf } from "../../__tests__/helpers/merge/side-rows-of.js";
import {
	oursLine as ours,
	theirsLine as theirs,
} from "../../__tests__/helpers/merge/source-lines.js";
import { mergeScrollLayouts } from "./merge-scroll-layouts.js";
import { TakenLines } from "./taken-lines.js";

describe(mergeScrollLayouts, () => {
	it("anchors repeated picked text to its source line, including both picks on a row", () => {
		const regions = [
			conflictRegion(
				new Array<string>(100).fill("duplicate"),
				new Array<string>(100).fill("duplicate"),
			),
		];
		const model = sideRowsOf(regions);
		const layout = mergeScrollLayouts(
			model,
			regions,
			0,
		)(TakenLines.of([ours(0, 50), theirs(0, 50), theirs(0, 7)]));

		expect(layout.toOutput("ours", model.offsets[51])).toBe(0);
		expect(layout.toOutput("theirs", model.offsets[51])).toBe(36);
		expect(layout.toOutput("ours", model.offsets[8])).toBe(18);
		expect([0, 18, 36].map(layout.toSide)).toEqual([
			model.offsets[51],
			model.offsets[8],
			model.offsets[51],
		]);
	});

	it("keeps logical output lines aligned when the side wraps into more rows", () => {
		const lines = [
			"x".repeat(240),
			...Array.from({ length: 60 }, (_, i) => String(i)),
		];
		const model = sideRowsOf([mergedRegion(...lines)], { wrapColumns: 20 });

		const layout = mergeScrollLayouts(
			model,
			[mergedRegion(...lines)],
			60,
		)(TakenLines.NONE);

		expect(layout.toOutput("ours", model.offsets[1])).toBe(72);
		expect(layout.toSide(72)).toBe(216);
	});

	it("maps an automatic merge to the lines retained from each side", () => {
		const lines = [
			"long ours",
			"from incoming",
			"extra in output",
			"last ours",
		];
		const regions = [
			gitMergedRegion({
				ours: ["long ours", "was removed", "another deletion", "last ours"],
				theirs: ["old incoming", "from incoming"],
				merged: lines,
			}),
		];
		const model = sideRowsOf(regions, { wrapColumns: 5 });

		const layout = mergeScrollLayouts(model, regions, 50)(TakenLines.NONE);

		expect(layout.toOutput("ours", model.offsets[1])).toBe(18);
		expect(layout.toOutput("ours", model.offsets[3])).toBe(54);
	});

	it("maps the first visible line after a folded gap to its complete output position", () => {
		const context = ["hidden first", "hidden second", "visible", "before"];
		const regions = [
			mergedRegion(...context),
			conflictRegion(["new"], ["other"]),
		];
		const model = sideRowsOf(regions, { context: 2 });

		const layout = mergeScrollLayouts(
			model,
			regions,
			4,
		)(TakenLines.of([ours(1, 0)]));

		expect(layout.toOutput("ours", model.offsets[1])).toBe(7 * 18);
		expect(layout.toSide(7 * 18)).toBe(model.offsets[1]);
	});
});
