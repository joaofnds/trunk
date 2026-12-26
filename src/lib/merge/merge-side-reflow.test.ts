import { describe, expect, it } from "vitest";
import {
	conflictRegion,
	gitMergedRegion,
	mergedRegion,
} from "../../__tests__/helpers/factories.js";
import { sideRowsOf } from "../../__tests__/helpers/merge/side-rows-of.js";
import { reflowedSideTop } from "./merge-side-reflow.js";

describe(reflowedSideTop, () => {
	it("keeps the line in the pane being read when an uneven gap expands", () => {
		const regions = [
			gitMergedRegion({
				ours: ["a", "b", "c", "d"],
				theirs: ["1", "2", "3", "4", "5", "6", "7", "8"],
				merged: [],
			}),
			conflictRegion(["x"], ["y"]),
		];
		const before = sideRowsOf(regions, { context: 2 });
		const after = sideRowsOf(regions);
		const view = { before, after, top: before.offsets[1], viewport: 18 };

		expect(reflowedSideTop({ ...view, readingSide: "ours" })).toBe(
			after.offsets[2],
		);
		expect(reflowedSideTop({ ...view, readingSide: "theirs" })).toBe(
			after.offsets[6],
		);
	});

	it("keeps the visible conflict in place across folding", () => {
		const regions = [
			mergedRegion(...new Array<string>(20).fill("abcdefgh")),
			conflictRegion(["ours"], ["theirs"]),
		];
		const full = sideRowsOf(regions);
		const folded = sideRowsOf(regions, { context: 2 });

		expect(
			reflowedSideTop({
				before: full,
				after: folded,
				top: 350,
				viewport: 100,
				focusedRegion: 1,
				readingSide: "ours",
			}),
		).toBe(folded.regionTops[1] - 10);
	});

	it("keeps the same source row in place across wrapping", () => {
		const regions = [mergedRegion(...new Array<string>(20).fill("abcdefgh"))];
		const before = sideRowsOf(regions);
		const after = sideRowsOf(regions, { wrapColumns: 4 });

		const top = reflowedSideTop({
			before,
			after,
			top: 93,
			viewport: 100,
			readingSide: "ours",
		});

		expect(top).toBe(183);
	});
});
