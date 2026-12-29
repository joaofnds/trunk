import { describe, expect, it } from "vitest";
import {
	conflictRegion,
	gitMergedRegion,
	mergedRegion,
} from "../../__tests__/helpers/factories.js";
import { sideRowsOf } from "../../__tests__/helpers/merge/side-rows-of.js";
import { buildMergeSideRows } from "./merge-side-rows.js";

describe(buildMergeSideRows, () => {
	it("keeps a leading insertion alone and seats the edited values on the same row", () => {
		const model = sideRowsOf(
			[conflictRegion(["extra", "shortcut: O"], ["shortcut: K"])],
			{ partners: { 0: [null, 0] } },
		);
		expect(
			model.rows.slice(1).map((row) => [row.ours?.key, row.theirs?.key]),
		).toEqual([
			["ours-0-0", undefined],
			["ours-0-1", "theirs-0-0"],
		]);
	});

	it("seats the lines both sides share on one row below a line only one of them has", () => {
		const model = sideRowsOf(
			[
				gitMergedRegion({
					ours: ["export {", "  owner,", "  admin,"],
					theirs: ["export {", "  admin,"],
					merged: ["export {", "  owner,", "  admin,"],
				}),
			],
			{ partners: { 0: [0, null, 1] } },
		);

		expect(
			model.rows.map(({ ours, theirs }) => [ours?.text, theirs?.text]),
		).toEqual([
			["export {", "export {"],
			["  owner,", undefined],
			["  admin,", "  admin,"],
		]);
	});

	it("preserves each side's numbered conflict context while expanding a single gap", () => {
		const regions = [
			gitMergedRegion({
				ours: ["a", "b", "c", "d"],
				theirs: ["b", "d"],
				merged: ["a", "b", "c", "d"],
			}),
			conflictRegion(["ours"], ["theirs"]),
			mergedRegion("next", "hidden", "last"),
			conflictRegion(["again"], []),
		];
		const partners = { 0: [null, 0, null, 1] };

		const folded = sideRowsOf(regions, { partners, context: 1 });
		const expanded = sideRowsOf(regions, {
			partners,
			context: 1,
			expanded: new Set([2]),
		});
		const full = sideRowsOf(regions, { partners });

		expect(folded.rows[0]).toMatchObject({
			type: "gap",
			hidden: 3,
			hiddenBySide: { ours: 3, theirs: 1 },
		});
		expect(folded.rows[1]).toMatchObject({
			ours: { text: "d", lineNumber: 4 },
			theirs: { text: "d", lineNumber: 2 },
		});
		expect(folded.rows[3]).toMatchObject({
			ours: { key: "ours-1-0", lineNumber: 5 },
			theirs: { key: "theirs-1-0", lineNumber: 3 },
		});
		expect(
			expanded.rows
				.filter((row) => row.type === "gap")
				.map((row) => row.regionIndex),
		).toEqual([0]);
		expect(expanded.rows.some((row) => row.ours?.text === "hidden")).toBe(true);
		expect(full.rows.filter((row) => row.type === "gap")).toEqual([]);
		expect(full.rows[0].ours?.text).toBe("a");
	});

	it("shows a lone line instead of a fold as tall as the line", () => {
		const regions = [
			mergedRegion("lone", "context"),
			conflictRegion(["ours"], ["theirs"]),
		];

		const folded = sideRowsOf(regions, { context: 1 });

		expect(folded.rows[0]).toMatchObject({
			type: "context",
			ours: { text: "lone" },
		});
	});

	it("uses a visible source line's measured height for the paired row and the following region", () => {
		const regions = [mergedRegion("👩‍💻"), conflictRegion(["next"], ["other"])];
		const model = sideRowsOf(regions, {
			wrapColumns: 4,
			measured: new Map([["theirs-0-0", 54]]),
		});

		expect(model.offsets[1]).toBe(54);
		expect(model.regionTops[1]).toBe(54);
	});

	it("gives both sides the height of the taller wrapped line including its tab stop", () => {
		const regions = [
			conflictRegion(["a", "short"], ["a\t12345"]),
			mergedRegion("after"),
		];

		const wrapped = sideRowsOf(regions, { wrapColumns: 4 });
		const unwrapped = sideRowsOf(regions);

		expect(wrapped.rows[1].height).toBe(54);
		expect(wrapped.regionTops[1] - unwrapped.regionTops[1]).toBe(54);
		expect(wrapped.rows[2].theirs).toBeUndefined();
	});
});
