import { describe, expect, it } from "vitest";
import { aCodeRow } from "../../__tests__/helpers/diff/a-code-row.js";
import { pairLines } from "../files/line-pairs.js";
import { findDiffMatches } from "./diff-find.js";
import type { DiffRow } from "./diff-rows.js";

describe(findDiffMatches, () => {
	it("locates literal occurrences ignoring case in original UTF-16 offsets", () => {
		const rows = [aCodeRow("İx 🙂[Ö.] [ö.]")];

		const matches = findDiffMatches(rows, "[ö.]");

		expect(matches.length).toBe(2);
		expect(matches.at(0)).toEqual({ row: 0, side: "inline", start: 5, end: 9 });
		expect(matches.at(1)).toEqual({
			row: 0,
			side: "inline",
			start: 10,
			end: 14,
		});
	});

	it("orders split hits by row then side and visits shared context once", () => {
		const lines = [
			aCodeRow("hit").line,
			aCodeRow("hit hit", "Delete").line,
			aCodeRow("hit hit", "Add").line,
			aCodeRow("xhit", "Add").line,
			aCodeRow("hit").line,
			aCodeRow("hit", "Delete").line,
		];
		const rows: DiffRow[] = pairLines(lines).map((row) => ({
			kind: "pair",
			hunkIndex: 0,
			row,
			leftColumns: 0,
			rightColumns: 0,
			markerLeft: null,
			markerRight: null,
		}));

		const matches = findDiffMatches(rows, "HIT");

		expect(
			Array.from({ length: matches.length }, (_, i) => matches.at(i)),
		).toEqual([
			{ row: 0, side: "old", start: 0, end: 3 },
			{ row: 1, side: "old", start: 0, end: 3 },
			{ row: 1, side: "old", start: 4, end: 7 },
			{ row: 1, side: "new", start: 0, end: 3 },
			{ row: 1, side: "new", start: 4, end: 7 },
			{ row: 2, side: "new", start: 1, end: 4 },
			{ row: 3, side: "old", start: 0, end: 3 },
			{ row: 4, side: "old", start: 0, end: 3 },
		]);
	});

	it("skips headers, binary descriptions, and Git's missing-newline annotation", () => {
		const rows: DiffRow[] = [
			{ kind: "hunk-header", hunkIndex: 0, header: "needle" },
			{ kind: "binary", text: "needle" },
			aCodeRow("needle", "NoNewline"),
			aCodeRow("needle", "Delete"),
		];

		const matches = findDiffMatches(rows, "needle");

		expect(matches.length).toBe(1);
		expect(matches.at(0)).toEqual({ row: 3, side: "inline", start: 0, end: 6 });
	});

	it.each(["", "absent"])("returns no occurrences for query %j", (query) => {
		const matches = findDiffMatches([aCodeRow("source")], query);

		expect(matches.length).toBe(0);
		expect(matches.at(0)).toBeUndefined();
	});

	it("keeps a hit after a character that expands when lowercased at its source offset", () => {
		const matches = findDiffMatches([aCodeRow("İx")], "x");

		expect(matches.at(0)).toEqual({ row: 0, side: "inline", start: 1, end: 2 });
	});

	it("seeks in either direction across dense lines", () => {
		const rows = [aCodeRow("🙂x".repeat(512)), aCodeRow("x")];

		const matches = findDiffMatches(rows, "x");

		expect(matches.length).toBe(513);
		expect(matches.at(512)).toEqual({
			row: 1,
			side: "inline",
			start: 0,
			end: 1,
		});
		expect(matches.at(511)).toEqual({
			row: 0,
			side: "inline",
			start: 1535,
			end: 1536,
		});
		expect(matches.at(256)).toEqual({
			row: 0,
			side: "inline",
			start: 770,
			end: 771,
		});
		expect(matches.at(255)).toEqual({
			row: 0,
			side: "inline",
			start: 767,
			end: 768,
		});
	});
});
