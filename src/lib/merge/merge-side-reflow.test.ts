import { describe, expect, it } from "vitest";
import {
	conflictRegion,
	mergedRegion,
} from "../../__tests__/helpers/factories.js";
import { sideRowsOf } from "../../__tests__/helpers/merge/side-rows-of.js";
import { reflowedSideTop } from "./merge-side-reflow.js";

describe(reflowedSideTop, () => {
	it("keeps the row at the top in place when the gap above it expands", () => {
		const regions = [
			mergedRegion("a", "b", "c", "d", "e"),
			conflictRegion(["x"], ["y"]),
		];
		const before = sideRowsOf(regions, { context: 2 });
		const after = sideRowsOf(regions);

		const top = reflowedSideTop({
			before,
			after,
			top: before.offsets[1],
			viewport: 18,
		});

		expect(top).toBe(after.offsets[3]);
	});

	it("shows the gap that took the row at the top", () => {
		const regions = [
			mergedRegion("a", "b", "c", "d", "e"),
			conflictRegion(["x"], ["y"]),
			mergedRegion("f", "g", "h"),
		];
		const before = sideRowsOf(regions);
		const after = sideRowsOf(regions, { context: 1 });

		const top = reflowedSideTop({
			before,
			after,
			top: before.offsets[2],
			viewport: 18,
		});

		expect(top).toBe(0);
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
		});

		expect(top).toBe(183);
	});
});
